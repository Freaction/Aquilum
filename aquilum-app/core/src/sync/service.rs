use super::decide::edited;
use super::records::{Large, Size};
use super::scan::relative;
use super::shared::{mark, Shared, FRESH, PAUSED_MARK};
use super::state::SyncStatus;
use super::worker::{listen, work, Open};
use super::{account, Cloud, Deletions, SyncError};
use crate::app_core::Core;
use crate::files::remove_matching;
use crate::search::paths::canonical_path;
use crate::settings::models::SyncSettings;
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

const ACCOUNT_ID: &str = "account-id";

pub struct SyncService {
    pub(super) shared: Arc<Shared>,
}

impl SyncService {
    pub fn new(app_data: &Path, cloud: Cloud) -> Self {
        Self::with(cloud, cloud.folder(app_data), app_data.join(crate::log::FILE), Box::new(move |folder, name| cloud.open(folder, name)))
    }

    pub(super) fn with(cloud: Cloud, folder: PathBuf, log: PathBuf, open: Open) -> Self {
        Self { shared: Arc::new(Shared::new(cloud, folder, log, open)) }
    }

    pub(super) fn start(&self, core: Weak<Core>, peers: Vec<Arc<Shared>>) {
        let shared = Arc::clone(&self.shared);
        crate::threads::background("aquilum-sync", move || work(&shared, &core, &peers)).expect("поток синхронизации");
        let listening = Arc::clone(&self.shared);
        crate::threads::background("aquilum-sync-listen", move || listen(&listening)).expect("поток ожидания изменений в облаке");
    }

    pub fn backup(&self) -> bool {
        self.shared.backup() && self.status().connected()
    }

    pub fn status(&self) -> SyncStatus {
        let status = self.shared.lock().status(self.shared.connected());
        if status.connected() && self.shared.paused() { SyncStatus::Paused } else { status }
    }

    pub fn pause(&self, paused: bool) -> io::Result<()> {
        let path = self.shared.folder.join(PAUSED_MARK);
        if paused {
            fs::write(path, b"")?;
            self.shared.change(|state| (state.epoch, state.running) = (state.epoch + 1, None));
        } else {
            crate::files::missing_ok(fs::remove_file(path))?;
            self.shared.request(Duration::ZERO);
        }
        Ok(())
    }

    pub fn vault_root(&self) -> Option<PathBuf> {
        self.shared.lock().vault.as_ref().map(|(root, _, _)| root.clone())
    }

    pub fn vault_enabled(&self) -> bool {
        self.shared.lock().vault.is_some()
    }

    pub fn large(&self) -> Vec<Large> {
        self.shared.lock().memory.large.clone()
    }

    pub fn size(&self) -> Size {
        self.shared.lock().memory.size
    }

    pub fn passes(&self) -> u64 {
        self.shared.lock().passes
    }

    pub fn last(&self) -> Option<u64> {
        self.shared.lock().memory.done
    }

    pub fn due(&self) -> Option<Instant> {
        let state = self.shared.lock();
        let waiting = state.vault.is_some() && matches!(state.status(self.shared.connected()), SyncStatus::Ready | SyncStatus::Offline | SyncStatus::Unsynced { .. } | SyncStatus::Failed(_));
        state.due.filter(|_| waiting)
    }

    pub fn set_vault(&self, vault: Option<(PathBuf, SyncSettings)>, offset_seconds: i64) {
        let vault = vault.filter(|(_, sync)| sync.enabled);
        if matches!((&vault, &self.shared.lock().vault), (Some((root, sync)), Some((current, scope, _))) if root == current && sync == scope) {
            return;
        }
        let memory = vault.as_ref().and_then(|(root, _)| self.shared.records(root)).map(|records| records.recall()).unwrap_or_default();
        self.shared.change(|state| {
            state.restart();
            state.memory = memory;
            state.vault = vault.map(|(root, sync)| (root, sync, offset_seconds));
        });
    }

    pub fn touched(&self, paths: &[PathBuf], rescan: bool) -> bool {
        let Some((root, scope, _)) = self.shared.lock().vault.clone() else { return false };
        let Some(records) = self.shared.records(&root) else { return false };
        if rescan {
            return true;
        }
        let watched = canonical_path(&root);
        paths.iter().any(|path| path.starts_with(&watched) && edited(&root, scope, &records, &relative(&watched, path)))
    }

    pub fn request(&self, delay: Duration) {
        self.shared.request(delay);
    }

    pub fn resolve(&self, deletions: Deletions) {
        self.shared.change(|state| {
            state.deletions = deletions;
            state.due = Some(Instant::now());
        });
    }

    pub fn allow(&self, paths: Vec<String>) {
        self.shared.change(|state| {
            state.memory.large.iter_mut().filter(|large| paths.contains(&large.path)).for_each(|large| large.kept = false);
            state.memory.allowed.extend(paths);
            state.due = Some(Instant::now());
        });
    }

    pub fn close(&self) {
        self.stop_login();
        self.shared.lock().closed = true;
        self.shared.signal.notify_all();
    }

    pub fn prune(&self, keep: &HashSet<String>) {
        remove_matching(&self.shared.folder, |name| name.split_once(".sqlite3").is_some_and(|(key, _)| !keep.contains(key)));
    }

    pub fn vaults(&self) -> Result<Vec<String>, SyncError> {
        self.shared.cloud.vaults(&self.shared.folder)
    }
}

impl Drop for SyncService {
    fn drop(&mut self) {
        self.close();
    }
}

pub(super) fn start_over(cloud: Cloud, folder: &Path, secret: impl Serialize, backup: bool, owner: impl FnOnce(&Path) -> Option<String>) -> io::Result<bool> {
    fs::create_dir_all(folder)?;
    let known = fs::read_to_string(folder.join(ACCOUNT_ID)).ok();
    account::save(&folder.join(cloud.account_file()), &secret)?;
    let account = owner(folder);
    let kept = account.is_some() && account == known;
    if !kept {
        let tokens = cloud.account_file();
        for entry in fs::read_dir(folder)?.flatten().filter(|entry| entry.file_name() != tokens.as_str()) {
            if entry.file_type()?.is_dir() { fs::remove_dir_all(entry.path())? } else { fs::remove_file(entry.path())? }
        }
        if let Some(account) = account {
            fs::write(folder.join(ACCOUNT_ID), account)?;
        }
    }
    mark(folder, backup.then_some(FRESH))?;
    Ok(kept)
}
