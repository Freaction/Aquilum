use super::decide::{settle, undelete, Action};
use super::halt::Halt;
use super::progress::Progress;
use super::measure::survey;
use super::records::{Large, Record, Records, Size};
use super::remote::{Remote, RemoteError, RemoteFile};
use super::scan::{absolute, service, LocalFile};
use super::transfer::{execute, fail, Net};
use super::view::observe;
use super::SyncError;
use crate::app_core::Core;
use crate::settings::models::SyncSettings;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

pub trait Watch: Sync {
    fn measured(&self, large: Vec<Large>, size: Size);
    fn progress(&self, progress: Progress);
    fn stopped(&self) -> bool;
}

pub struct Vault<'a> {
    pub core: &'a Core,
    pub root: &'a Path,
    pub remote: &'a dyn Remote,
    pub records: &'a Records,
    pub staging: &'a Path,
    pub offset_seconds: i64,
    pub scope: SyncSettings,
    pub watch: &'a dyn Watch,
    pub deletions: Deletions,
    pub allowed: &'a [String],
    pub backup: bool,
    pub alone: bool,
    pub log: &'a Path,
}

impl Vault<'_> {
    pub fn net(&self) -> Net<'_> {
        Net { root: self.root, remote: self.remote, staging: self.staging, watch: self.watch }
    }

    pub fn report(&self, message: &str) {
        crate::log::write(self.log, self.offset_seconds, &format!("синхронизация: {message}"));
    }
}

pub struct Facts<'a> {
    pub path: &'a str,
    pub local: Option<&'a LocalFile>,
    pub hash: Option<String>,
    pub remote: Option<&'a RemoteFile>,
    pub record: Option<&'a Record>,
}

const GUARDED_FROM: usize = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Deletions {
    #[default]
    Guard,
    Allow,
    Restore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Space {
    pub files: usize,
    pub needed: u64,
    pub free: Option<u64>,
}

#[derive(Default)]
pub struct Outcome {
    pub progress: Progress,
    pub failed: Vec<(String, SyncError)>,
    pub stopped: bool,
    pub full: Option<Space>,
}

pub fn run(vault: &Vault<'_>) -> Result<Outcome, SyncError> {
    let _ = fs::remove_dir_all(vault.staging);
    let remote = Halt { inner: vault.remote, watch: vault.watch };
    let vault = &Vault { remote: &remote, ..*vault };
    let records = vault.records.all()?;
    let mut outcome = Outcome::default();
    let local = survey(vault, &records, &mut outcome)?;
    if stopped(vault, &mut outcome) {
        return Ok(outcome);
    }
    let (view, cursor, gone) = observe(vault)?;
    let restore = vault.backup && vault.alone && records.is_empty() && local.files.is_empty();
    let vault = &Vault { backup: vault.backup && !restore, ..*vault };
    let records = if gone && !records.is_empty() && !vault.backup {
        vault.report("папка в облаке пропала, хотя файлы уже синхронизировались; записи сверки сброшены, файлы отправятся заново");
        vault.records.clear()?;
        HashMap::new()
    } else {
        records
    };
    let paths: BTreeSet<&String> = local.files.keys().chain(view.paths()).chain(records.keys()).filter(|path| !local.kept.contains(*path)).collect();
    let mut plan = Vec::new();
    for path in paths {
        if stopped(vault, &mut outcome) {
            return Ok(outcome);
        }
        let record = records.get(path);
        let local_file = local.files.get(path);
        let remote = view.get(path, record);
        let disk = local_file.map(|file| file.path.as_str()).or_else(|| remote.map(|file| file.path.as_str())).or_else(|| record.map(|record| record.remote.path.as_str())).unwrap_or(path);
        let facts = Facts { path: disk, local: local_file, hash: None, remote, record };
        match settle(vault, facts) {
            Ok(step) => plan.extend(step),
            Err(error) => fail(vault, &mut outcome, disk, error)?,
        }
    }
    if vault.deletions == Deletions::Restore && !vault.backup {
        undelete(vault, &mut plan)?;
    }
    let removed: Vec<bool> = plan.iter().filter(|(facts, action)| !service(facts.path) && matches!(action, Action::DeleteLocal | Action::DeleteRemote)).map(|(_, action)| matches!(action, Action::DeleteRemote)).collect();
    let (deletions, here) = (removed.len(), removed.iter().filter(|here| **here).count());
    let synced = records.keys().filter(|path| !service(path)).count();
    if vault.deletions != Deletions::Allow && synced >= GUARDED_FROM && deletions * 2 > synced {
        return Err(SyncError::Deletions { planned: deletions, here, synced });
    }
    let space = fit(vault, &mut plan, &mut outcome)?;
    plan.sort_by_key(phase);
    outcome.progress = Progress::plan(plan.iter().map(|(_, action)| *action));
    vault.watch.progress(outcome.progress);
    make_folders(vault, &plan);
    for steps in plan.chunk_by(|left, right| phase(left) == phase(right)) {
        match execute(vault, steps, &mut outcome) {
            Err(SyncError::Remote(RemoteError::Full)) => {
                outcome.full = Some(Space { free: None, ..space });
                return Ok(outcome);
            }
            executed => executed?,
        }
        if outcome.stopped {
            return Ok(outcome);
        }
    }
    if outcome.failed.is_empty() {
        vault.records.commit(&cursor, &vault.scope.fingerprint())?;
    } else if outcome.failed.iter().any(|(_, error)| matches!(error, SyncError::Remote(RemoteError::Stale))) {
        vault.records.forget_cursor()?;
    }
    Ok(outcome)
}

fn fit(vault: &Vault<'_>, plan: &mut Vec<(Facts<'_>, Action)>, outcome: &mut Outcome) -> Result<Space, SyncError> {
    let growth = |facts: &Facts<'_>| facts.local.map_or(0, |file| file.size).saturating_sub(facts.remote.map_or(0, |file| file.size));
    let pushes: Vec<u64> = plan.iter().filter(|(_, action)| matches!(action, Action::Push)).map(|(facts, _)| growth(facts)).collect();
    let mut space = Space { files: pushes.len(), needed: pushes.iter().sum(), free: None };
    if space.needed > 0 {
        space.free = vault.remote.free()?;
    }
    if let Some(mut left) = space.free.filter(|free| *free < space.needed) {
        let before = plan.len();
        plan.retain(|(facts, action)| !matches!(action, Action::Push) || growth(facts) <= left && {
            left -= growth(facts);
            true
        });
        outcome.full = Some(Space { files: before - plan.len(), ..space });
    }
    Ok(space)
}

fn phase((facts, action): &(Facts<'_>, Action)) -> u8 {
    match (service(facts.path), action) {
        (false, Action::DeleteLocal | Action::Conflict) => 2,
        (service, _) => u8::from(service),
    }
}

fn make_folders(vault: &Vault<'_>, plan: &[(Facts<'_>, Action)]) {
    let arriving = plan.iter().filter(|(facts, action)| matches!(action, Action::Pull) && facts.local.is_none() && !service(facts.path));
    let folders: BTreeSet<&str> = arriving.filter_map(|(facts, _)| facts.path.rsplit_once('/')).map(|(folder, _)| folder).collect();
    let mut created = BTreeSet::new();
    for folder in folders {
        let path = absolute(vault.root, folder);
        if !path.is_dir() && fs::create_dir_all(&path).is_ok() {
            created.extend(folder.match_indices('/').map(|(at, _)| &folder[..at]).chain([folder]).map(|part| absolute(vault.root, part)));
        }
    }
    vault.core.synced(created.into_iter().collect());
}

pub fn stopped(vault: &Vault<'_>, outcome: &mut Outcome) -> bool {
    outcome.stopped = vault.watch.stopped();
    outcome.stopped
}
