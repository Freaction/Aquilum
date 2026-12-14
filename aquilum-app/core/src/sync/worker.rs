use super::cycle::Watch;
use super::records::{Large, Size};
use super::role;
use super::shared::Shared;
use super::state::{State, SyncStatus};
use super::{run, Outcome, Progress, Remote, RemoteError, SyncError, Vault};
use crate::app_core::{Core, CoreEvent};
use crate::settings::models::SyncSettings;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

pub type Open = Box<dyn Fn(&Path, &str) -> Result<Arc<dyn Remote>, SyncError> + Send + Sync>;

const SHOW_EVERY: Duration = Duration::from_millis(100);
const RECHECK: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_secs(60);
const SAFETY: Duration = Duration::from_secs(60 * 60);

static TURN: Mutex<()> = Mutex::new(());

struct Job {
    root: PathBuf,
    scope: SyncSettings,
    offset_seconds: i64,
    allowed: Vec<String>,
    allow_deletions: bool,
    epoch: u64,
}

struct Pass<'a> {
    shared: &'a Shared,
    core: &'a Core,
    epoch: u64,
    shown: Mutex<Instant>,
}

impl Watch for Pass<'_> {
    fn measured(&self, large: Vec<Large>, size: Size) {
        self.shared.change(|state| {
            if state.epoch == self.epoch {
                (state.memory.large, state.memory.size) = (large, size);
            }
        });
        self.core.emit(CoreEvent::SyncChanged);
    }

    fn progress(&self, progress: Progress) {
        let mut state = self.shared.lock();
        if state.epoch == self.epoch {
            state.running = Some(progress);
        }
        drop(state);
        let mut shown = self.shown.lock().expect("время показа хода");
        if progress.done == progress.total || shown.elapsed() >= SHOW_EVERY {
            *shown = Instant::now();
            self.core.emit(CoreEvent::SyncChanged);
        }
    }

    fn stopped(&self) -> bool {
        let state = self.shared.lock();
        state.closed || state.epoch != self.epoch
    }
}

pub fn work(shared: &Shared, core: &Weak<Core>, peers: &[Arc<Shared>]) {
    while let Some(job) = wait(shared) {
        let Some(core) = core.upgrade() else { return };
        core.emit(CoreEvent::SyncChanged);
        let watch = Pass { shared, core: &core, epoch: job.epoch, shown: Mutex::new(Instant::now()) };
        let backup = shared.backup();
        let turn = (!backup).then(|| TURN.lock().unwrap_or_else(PoisonError::into_inner));
        let alone = !peers.iter().any(|peer| !std::ptr::eq(&**peer, shared) && peer.syncing());
        let passed = pass(shared, &core, &job, &watch, backup, alone);
        let role = passed.as_ref().ok().map(|(_, role)| *role);
        let passed = passed.map(|(outcome, _)| outcome);
        let done = turn.is_some() && passed.as_ref().is_ok_and(|outcome| outcome.progress.down.total > 0);
        drop(turn);
        let mut changed = None;
        shared.change(|state| {
            if state.epoch == job.epoch {
                let before = state.problem.clone();
                state.settle(passed);
                if state.problem != before {
                    changed = Some(state.problem.clone());
                }
                if matches!(state.problem, Some(SyncStatus::Offline | SyncStatus::Unsynced { .. } | SyncStatus::Full(_) | SyncStatus::Failed(_))) {
                    state.failures = state.failures.saturating_add(1);
                    let retry = Instant::now() + retry_after(state.failures);
                    state.due = Some(state.due.map_or(retry, |due| due.min(retry)));
                } else {
                    state.failures = 0;
                }
                let _ = role.map(|role| shared.remember(role));
            }
        });
        match changed {
            Some(Some(problem)) => shared.report(&format!("проход не завершён: {}", problem.describe())),
            Some(None) => shared.report("проход снова завершается без ошибок"),
            None => {}
        }
        core.emit(CoreEvent::SyncChanged);
        if done {
            peers.iter().filter(|peer| peer.backup()).for_each(|peer| peer.request(Duration::ZERO));
        }
    }
}

pub fn listen(shared: &Shared) {
    while let Some((name, cursor, passes)) = subject(shared) {
        match (shared.open)(&shared.folder, &name).and_then(|remote| Ok(remote.changed(&cursor)?)) {
            Ok(changed) => {
                let state = shared.lock();
                if state.running.is_none() && state.passes == passes && (changed || state.problem == Some(SyncStatus::Offline)) {
                    shared.ask(state, Duration::ZERO);
                    rest(shared, None, |state| state.passes != passes || state.vault.is_none());
                }
            }
            Err(_) => rest(shared, Some(RETRY), |_| false),
        }
    }
}

fn subject(shared: &Shared) -> Option<(String, String, u64)> {
    let mut state = shared.lock();
    loop {
        if state.closed {
            return None;
        }
        let root = state.vault.as_ref().map(|(root, ..)| root.clone()).filter(|_| state.running.is_none() && !shared.backup());
        let cursor = root.as_ref().and_then(|root| shared.records(root)).and_then(|records| records.state("cursor").ok().flatten());
        if let (Some(root), Some(cursor)) = (root, cursor) {
            return Some((root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(), cursor, state.passes));
        }
        state = shared.signal.wait_timeout(state, RECHECK).expect("ожидание синхронизации").0;
    }
}

fn rest(shared: &Shared, limit: Option<Duration>, until: impl Fn(&State) -> bool) {
    let end = limit.map(|limit| Instant::now() + limit);
    let mut state = shared.lock();
    while !state.closed && !until(&state) {
        let left = end.map_or(RECHECK, |end| end.saturating_duration_since(Instant::now()).min(RECHECK));
        if left.is_zero() {
            return;
        }
        state = shared.signal.wait_timeout(state, left).expect("ожидание синхронизации").0;
    }
}

fn wait(shared: &Shared) -> Option<Job> {
    let mut state = shared.lock();
    loop {
        if state.closed {
            return None;
        }
        let now = Instant::now();
        match (state.vault.clone(), state.due) {
            (Some((root, scope, offset_seconds)), Some(due)) if due <= now && shared.connected() && !shared.paused() => {
                (state.due, state.asked) = (Some(now + SAFETY), None);
                state.running = Some(Progress::default());
                let (allowed, allow_deletions) = (state.memory.allowed.clone(), std::mem::take(&mut state.allow_deletions));
                return Some(Job { root, scope, offset_seconds, allowed, allow_deletions, epoch: state.epoch });
            }
            (Some(_), Some(due)) if due > now => state = shared.signal.wait_timeout(state, (due - now).min(RECHECK)).expect("ожидание синхронизации").0,
            _ => state = shared.signal.wait(state).expect("ожидание синхронизации"),
        }
    }
}

pub(super) fn retry_after(failures: u32) -> Duration {
    RETRY.saturating_mul(1 << failures.saturating_sub(1).min(6)).min(SAFETY)
}

fn pass(shared: &Shared, core: &Core, job: &Job, watch: &dyn Watch, cached: bool, alone: bool) -> Result<(Outcome, bool), SyncError> {
    let records = shared.records(&job.root).ok_or(RemoteError::Auth)?;
    let name = job.root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let top = (shared.open)(&shared.folder, "")?;
    let backup = match role::settle(&*top, cached, shared.fresh(), || Ok(!shared.cloud.vaults(&shared.folder)?.is_empty())) {
        Err(SyncError::Remote(RemoteError::Offline(_))) => cached,
        role => role?,
    };
    let remote = (shared.open)(&shared.folder, &name)?;
    let staging = shared.folder.join("staging");
    let vault = Vault {
        core,
        root: &job.root,
        remote: &*remote,
        records: &records,
        staging: &staging,
        offset_seconds: job.offset_seconds,
        scope: job.scope,
        watch,
        allow_deletions: job.allow_deletions,
        allowed: &job.allowed,
        backup,
        alone,
        log: &shared.log,
    };
    Ok((run(&vault)?, backup))
}
