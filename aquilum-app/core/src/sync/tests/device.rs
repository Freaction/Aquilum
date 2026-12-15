use crate::app_core::{Core, CoreEvent, EventSink};
use crate::files::gate;
use crate::history::Source;
use crate::search::paths::{canonical_path, is_visible_entry};
use crate::settings::models::{SyncSettings, LIMIT_MB};
use crate::sync::scan::{relative, stamp, stat};
use crate::sync::{run, Deletions, Large, Outcome, Progress, Records, Remote, Size, SyncError, Vault, Watch};
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use walkdir::WalkDir;

pub const NOTES_ONLY: SyncSettings = SyncSettings { enabled: true, trash: false, history: false, limit: false, limit_mb: LIMIT_MB };
pub const EVERYTHING: SyncSettings = SyncSettings { trash: true, history: true, ..NOTES_ONLY };
pub const LIMITED: SyncSettings = SyncSettings { limit: true, limit_mb: 1, ..NOTES_ONLY };
pub const LIMIT: u64 = 1024 * 1024;

pub struct Device {
    pub core: Arc<Core>,
    pub root: PathBuf,
    pub records: Records,
    pub scope: Cell<SyncSettings>,
    pub deletions: Cell<Deletions>,
    pub backup: Cell<bool>,
    pub alone: Cell<bool>,
    pub allowed: RefCell<Vec<String>>,
    pub probe: Probe,
    pub announced: Arc<Mutex<Vec<String>>>,
    directory: tempfile::TempDir,
}

#[derive(Default)]
pub struct Probe {
    pub measured: Mutex<(Vec<Large>, Size)>,
    pub moves: Mutex<Vec<Progress>>,
    until: Mutex<Option<usize>>,
}

impl Watch for Probe {
    fn measured(&self, large: Vec<Large>, size: Size) {
        *self.measured.lock().unwrap() = (large, size);
    }

    fn progress(&self, progress: Progress) {
        self.moves.lock().unwrap().push(progress);
    }

    fn stopped(&self) -> bool {
        let done = self.moves.lock().unwrap().last().map_or(0, |progress| progress.done);
        self.until.lock().unwrap().is_some_and(|until| done >= until)
    }
}

impl Device {
    pub fn new() -> Self {
        Self::with(NOTES_ONLY)
    }

    pub fn with(scope: SyncSettings) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let (root, data) = (directory.path().join("vault"), directory.path().join("data"));
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&data).unwrap();
        let root = canonical_path(&root);
        let announced = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&announced);
        let events: Arc<dyn EventSink> = Arc::new(move |event: CoreEvent| {
            if let CoreEvent::WorkspaceChanged(paths) = event {
                heard.lock().unwrap().extend(paths);
            }
        });
        let core = Core::open(&data, events);
        Self { records: Records::memory().unwrap(), core, root, directory, scope: Cell::new(scope), deletions: Cell::new(Deletions::Guard), backup: Cell::new(false), alone: Cell::new(false), allowed: RefCell::new(Vec::new()), probe: Probe::default(), announced }
    }

    pub fn sync(&self, remote: &dyn Remote) -> Outcome {
        self.try_sync(remote).unwrap()
    }

    pub fn sync_until(&self, remote: &dyn Remote, done: usize) -> Outcome {
        *self.probe.until.lock().unwrap() = Some(done);
        let outcome = self.sync(remote);
        *self.probe.until.lock().unwrap() = None;
        outcome
    }

    pub fn try_sync(&self, remote: &dyn Remote) -> Result<Outcome, SyncError> {
        self.try_sync_on(remote, &self.records)
    }

    pub fn sync_on(&self, remote: &dyn Remote, records: &Records) -> Outcome {
        self.try_sync_on(remote, records).unwrap()
    }

    pub fn try_sync_on(&self, remote: &dyn Remote, records: &Records) -> Result<Outcome, SyncError> {
        self.probe.moves.lock().unwrap().clear();
        let staging = self.staging();
        let vault = Vault {
            core: &self.core,
            root: &self.root,
            remote,
            records,
            staging: &staging,
            offset_seconds: 0,
            scope: self.scope.get(),
            watch: &self.probe,
            deletions: self.deletions.get(),
            allowed: &self.allowed.borrow(),
            backup: self.backup.get(),
            alone: self.alone.get(),
            log: &self.log(),
        };
        run(&vault)
    }

    pub fn staging(&self) -> PathBuf {
        self.directory.path().join("staging")
    }

    pub fn log(&self) -> PathBuf {
        self.directory.path().join("data").join(crate::log::FILE)
    }

    pub fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn keep_history(&self) {
        self.core.ui_state.resolve_workspace(&self.root.to_string_lossy(), 0).unwrap();
    }

    pub fn save(&self, path: &str, text: &str) {
        gate::write(&self.core, &self.root.join(path), text, None, Source::Me, None).unwrap();
    }

    pub fn versions(&self, note: &str) -> usize {
        let dir = self.root.join(".aquilum").join("history").join(note);
        fs::read_dir(dir).map_or(0, |entries| entries.filter_map(Result::ok).filter(|entry| !entry.path().extension().is_some_and(|ext| ext == "name")).count())
    }

    pub fn write_bytes(&self, path: &str, bytes: &[u8]) {
        fs::write(self.root.join(path), bytes).unwrap();
    }

    pub fn trash(&self, path: &str) {
        gate::trash(&self.core, &self.root, &self.root.join(path)).unwrap();
    }

    pub fn kept_text(&self) -> String {
        let keep = |entry: &walkdir::DirEntry| !entry.path().starts_with(self.root.join(".aquilum"));
        let files = WalkDir::new(&self.root).into_iter().filter_entry(keep).filter_map(Result::ok).filter(|entry| entry.file_type().is_file());
        files.filter_map(|entry| fs::read_to_string(entry.path()).ok()).collect::<Vec<_>>().join("\n")
    }

    pub fn copies(&self) -> Vec<String> {
        self.files().into_iter().filter(|path| path.contains("(конфликт")).collect()
    }

    pub fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.root.join(path)).ok()
    }

    pub fn delete(&self, path: &str) {
        fs::remove_file(self.root.join(path)).unwrap();
    }

    pub fn set_modified(&self, path: &str, millis: u64) {
        stamp(&self.root.join(path), millis).unwrap();
    }

    pub fn modified(&self, path: &str) -> u64 {
        stat(&fs::metadata(self.root.join(path)).unwrap()).unwrap().modified
    }

    pub fn files(&self) -> Vec<String> {
        let mut files: Vec<String> = WalkDir::new(&self.root)
            .into_iter()
            .filter_entry(is_visible_entry)
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_file())
            .map(|entry| relative(&self.root, entry.path()))
            .collect();
        files.sort();
        files
    }

    pub fn files_under(&self, folder: &str) -> Vec<String> {
        WalkDir::new(self.root.join(folder)).into_iter().filter_map(Result::ok).filter(|entry| entry.file_type().is_file()).map(|entry| relative(&self.root, entry.path())).collect()
    }

    pub fn trashed(&self) -> bool {
        WalkDir::new(self.root.join(".trash")).into_iter().filter_map(Result::ok).any(|entry| entry.file_type().is_file())
    }
}
