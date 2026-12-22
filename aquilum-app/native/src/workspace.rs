use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use aquilum_core::{Core, CoreEvent, EventSink};

use crate::memory::Memory;

pub const APP_ID: &str = "com.dmitriy.aquilum-app";

pub struct Workspace {
    pub core: Arc<Core>,
    pub data_dir: PathBuf,
    pub root: Option<PathBuf>,
    pub wake: Arc<dyn Fn() + Send + Sync>,
    events: Receiver<CoreEvent>,
}

impl Workspace {
    pub fn memory(&self) -> Memory {
        Memory::open(self.root.as_deref(), &self.data_dir, self.core.history.device())
    }

    pub fn open(data_dir: &Path, vault: Option<&Path>, wake: Arc<dyn Fn() + Send + Sync>) -> Result<Self, String> {
        std::fs::create_dir_all(data_dir).map_err(|e| format!("{}: {e}", data_dir.display()))?;
        let (sender, events) = channel();
        let waker = Arc::clone(&wake);
        let sink: Arc<dyn EventSink> = Arc::new(move |event: CoreEvent| {
            if sender.send(event).is_ok() {
                waker();
            }
        });
        #[cfg(target_os = "android")]
        crate::external_api::prepare_for_ui();
        let core = Core::open(data_dir, sink);
        #[cfg(target_os = "android")]
        crate::external_api::register(&core);

        let root = match vault {
            Some(vault) => Some(aquilum_core::search::paths::canonical_path(vault)),
            None => core.ui_state.list_workspaces().ok().and_then(|known| known.into_iter().map(|w| PathBuf::from(w.path)).find(|path| crate::system::readable(path))),
        };
        if let Some(root) = &root {
            if let Err(e) = core.ui_state.resolve_workspace(&root.to_string_lossy(), crate::dates::now_ms()) {
                report!("база {} не запомнена: {e:?}", root.display());
            }
        }
        Ok(Workspace { core, data_dir: data_dir.to_path_buf(), root, wake, events })
    }

    pub fn drain_events(&self) -> Vec<CoreEvent> {
        self.events.try_iter().collect()
    }
}
