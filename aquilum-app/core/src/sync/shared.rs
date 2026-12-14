use super::records::Records;
use super::Cloud;
use super::state::State;
use super::worker::Open;
use crate::search::paths::{cache_key, canonical_path};
use crate::files::missing_ok;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::sync::{Condvar, Mutex, MutexGuard};

pub(super) const BACKUP_MARK: &str = "backup";
pub(super) const PAUSED_MARK: &str = "paused";
pub(super) const FRESH: &[u8] = b"new";
const PATIENCE: Duration = Duration::from_secs(30);

pub(super) struct Shared {
    pub(super) cloud: Cloud,
    pub(super) folder: PathBuf,
    pub(super) log: PathBuf,
    pub(super) open: Open,
    state: Mutex<State>,
    pub(super) signal: Condvar,
}

impl Shared {
    pub(super) fn new(cloud: Cloud, folder: PathBuf, log: PathBuf, open: Open) -> Self {
        Shared { cloud, folder, log, open, state: Mutex::new(State::default()), signal: Condvar::new() }
    }

    pub(super) fn report(&self, message: &str) {
        let offset = self.lock().vault.as_ref().map_or(0, |(_, _, offset)| *offset);
        crate::log::write(&self.log, offset, &format!("синхронизация с {}: {message}", self.cloud.key()));
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("состояние синхронизации")
    }

    pub(super) fn backup(&self) -> bool {
        self.folder.join(BACKUP_MARK).is_file()
    }

    pub(super) fn syncing(&self) -> bool {
        !self.backup() && self.connected()
    }

    pub(super) fn request(&self, delay: Duration) {
        self.ask(self.lock(), delay);
    }

    pub(super) fn ask(&self, mut state: MutexGuard<'_, State>, delay: Duration) {
        let now = Instant::now();
        let first = *state.asked.get_or_insert(now);
        state.due = Some((now + delay).min(first + PATIENCE));
        drop(state);
        self.signal.notify_all();
    }

    pub(super) fn fresh(&self) -> bool {
        fs::read(self.folder.join(BACKUP_MARK)).is_ok_and(|bytes| bytes == FRESH)
    }

    pub(super) fn remember(&self, backup: bool) -> io::Result<()> {
        mark(&self.folder, backup.then_some(&b""[..]))
    }

    pub(super) fn hold(&self, backup: bool) {
        let _ = self.remember(backup);
        self.change(|state| {
            state.epoch += 1;
            (state.running, state.due) = (None, None);
        });
    }

    pub(super) fn assign(&self, backup: bool) -> Result<(), super::SyncError> {
        super::role::assign(&*(self.open)(&self.folder, "")?, backup)
    }

    pub(super) fn paused(&self) -> bool {
        self.folder.join(PAUSED_MARK).is_file()
    }

    pub(super) fn connected(&self) -> bool {
        self.folder.join(self.cloud.account_file()).is_file()
    }

    pub(super) fn records(&self, root: &Path) -> Option<Records> {
        if !self.connected() {
            return None;
        }
        Records::open(&self.folder.join(format!("{}.sqlite3", vault_key(root)))).ok()
    }

    pub(super) fn change(&self, edit: impl FnOnce(&mut State)) {
        let mut state = self.lock();
        edit(&mut state);
        if let Some(records) = state.vault.as_ref().and_then(|(root, ..)| self.records(root)) {
            let _ = records.remember(&state.memory);
        }
        drop(state);
        self.signal.notify_all();
    }
}

pub(super) fn mark(folder: &Path, content: Option<&[u8]>) -> io::Result<()> {
    let path = folder.join(BACKUP_MARK);
    match content {
        Some(content) => {
            fs::create_dir_all(folder)?;
            fs::write(path, content)
        }
        None => missing_ok(fs::remove_file(path)),
    }
}

fn vault_key(root: &Path) -> String {
    cache_key(&canonical_path(root))
}
