use crate::files::gate::{NoteHistoryChanged, Relocation};
use crate::files::watcher::{WatchBatch, WatchScope, WatchSink, WorkspaceWatcher};
use crate::history::HistoryService;
use crate::mcp::active::ActiveNote;
use crate::mcp::bridge::Navigation;
use crate::mcp::{McpServer, McpStatus};
use crate::search::paths::{cache_key, canonical_path, root_of};
use crate::search::{IndexNotifier, SearchService};
use crate::settings::SettingsManager;
use crate::sync::Clouds;
use crate::ui_state::UiStateService;
use crate::wikixiv::WikixivService;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

pub(crate) const SYNC_AFTER_EDIT: Duration = Duration::from_secs(3);
const SEARCH_CACHE_KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// What the core tells its host.
#[derive(Clone)]
pub enum CoreEvent {
    NotesRelocated(Relocation),
    NoteHistoryChanged(NoteHistoryChanged),
    WorkspaceChanged(Vec<String>),
    ContentChanged(Vec<String>),
    WorkspaceRescanned,
    LinksChanged,
    Navigate(Navigation),
    SyncChanged,
    Settle(std::sync::mpsc::SyncSender<()>),
}

/// Receives core events. Implementations must not block and must not call back into the core
/// synchronously: events are sent from the core's own threads, sometimes while it holds locks.
pub trait EventSink: Send + Sync {
    fn emit(&self, event: CoreEvent);
}

impl<F: Fn(CoreEvent) + Send + Sync> EventSink for F {
    fn emit(&self, event: CoreEvent) {
        self(event)
    }
}

/// A background task of the host died before finishing (panic or shutdown).
#[derive(Debug)]
pub struct TaskFailed(pub String);

impl std::fmt::Display for TaskFailed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Every service of the app, wired together, with no knowledge of the UI that hosts it.
pub struct Core {
    pub settings: SettingsManager,
    pub ui_state: UiStateService,
    pub search: SearchService,
    pub history: HistoryService,
    pub wikixiv: WikixivService,
    pub watcher: WorkspaceWatcher,
    /// The note open in the UI, reported by the host; MCP tools use it for «эта заметка».
    pub active_note: ActiveNote,
    pub mcp: McpServer,
    pub sync: Clouds,
    events: Arc<dyn EventSink>,
}

impl Core {
    /// Opens all stores under `app_data_dir`, which the host picks.
    pub fn open(app_data_dir: &Path, events: Arc<dyn EventSink>) -> Arc<Self> {
        let core = Arc::new_cyclic(|this: &Weak<Core>| {
            let indexed = Arc::clone(&events);
            let index_notifier: IndexNotifier = Arc::new(move |_| indexed.emit(CoreEvent::LinksChanged));
            let watched = Weak::clone(this);
            let watch_sink: WatchSink = Arc::new(move |batch| {
                if let Some(core) = watched.upgrade() {
                    core.ingest_watch(batch);
                }
            });
            Core {
                settings: SettingsManager::new(app_data_dir),
                ui_state: UiStateService::open(&app_data_dir.join("ui-state.sqlite3")),
                search: SearchService::new(app_data_dir.join("search-v2"), index_notifier),
                history: HistoryService::new(app_data_dir),
                wikixiv: WikixivService::new(),
                watcher: WorkspaceWatcher::new(watch_sink),
                active_note: ActiveNote::default(),
                mcp: McpServer::new(),
                sync: Clouds::new(app_data_dir),
                events,
            }
        });
        core.sync.start(&Arc::downgrade(&core));
        core
    }

    pub fn emit(&self, event: CoreEvent) {
        self.events.emit(event);
    }

    pub(crate) fn synced(&self, paths: Vec<std::path::PathBuf>) {
        if !paths.is_empty() {
            self.ingest_watch(WatchBatch::new(paths, WatchScope::Structure));
        }
    }

    pub fn settle(&self) {
        let (done, settled) = std::sync::mpsc::sync_channel(1);
        self.emit(CoreEvent::Settle(done));
        let _ = settled.recv_timeout(std::time::Duration::from_secs(2));
        self.search.catch_up();
    }

    /// Starts, restarts or stops the MCP server to match the saved settings.
    pub fn apply_mcp_settings(self: &Arc<Self>) -> McpStatus {
        self.mcp.apply(self, &self.settings.get_config().mcp)
    }

    pub fn shutdown(&self) {
        self.mcp.shutdown();
        self.watcher.close();
        self.sync.close();
        self.search.close();
        self.ui_state.close();
    }

    pub fn known_roots(&self) -> Vec<PathBuf> {
        self.ui_state.workspace_roots().unwrap_or_default()
    }

    pub fn root_of(&self, path: &Path) -> Option<PathBuf> {
        root_of(&self.known_roots(), path).cloned()
    }

    pub fn prune_caches(&self, now_ms: i64) {
        let Ok(workspaces) = self.ui_state.list_workspaces() else { return };
        let since = now_ms - SEARCH_CACHE_KEPT.as_millis() as i64;
        let roots = workspaces.iter().map(|workspace| (canonical_path(Path::new(&workspace.path)), workspace.last_seen_ms >= since)).collect::<Vec<_>>();
        self.search.prune(&roots.iter().filter(|(root, recent)| *recent && root.is_dir()).map(|(root, _)| cache_key(root)).collect());
        self.sync.prune(&roots.iter().map(|(root, _)| cache_key(root)).collect());
    }

    fn ingest_watch(&self, batch: WatchBatch) {
        let rescan = batch.scope == WatchScope::Rescan;
        if self.sync.touched(&batch.paths, rescan, SYNC_AFTER_EDIT) {
            self.emit(CoreEvent::SyncChanged);
        }
        match batch.scope {
            WatchScope::Content => self.emit(CoreEvent::ContentChanged(path_names(&batch.paths))),
            WatchScope::Rescan => self.emit(CoreEvent::WorkspaceRescanned),
            WatchScope::Listing | WatchScope::Structure => self.emit(CoreEvent::WorkspaceChanged(path_names(&batch.paths))),
        }
        self.search.queue(&batch.paths, rescan);
    }
}

pub(crate) fn path_names(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| path.to_string_lossy().into_owned()).collect()
}

#[cfg(test)]
#[path = "app_core_tests.rs"]
mod tests;
