mod split;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use aquilum_core::history::AQUILUM_FOLDER;
use serde::{Deserialize, Serialize};

use crate::paths::{absolute, relative};
use crate::ui::file_tree::{Decor, Sort};

use split::split;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct State {
    pub expanded: Vec<String>,
    pub sort: Sort,
    pub decor: BTreeMap<Decor, BTreeMap<String, String>>,
    pub bookmarks: bool,
    pub offsets: [f64; 2],
    pub visited: Vec<String>,
    pub visit: Option<usize>,
}

struct Kept {
    root: Option<PathBuf>,
    device: String,
    state: Mutex<State>,
    queued: AtomicBool,
}

#[derive(Clone)]
pub struct Memory(Arc<Kept>);

fn folder(root: &Path) -> PathBuf {
    root.join(AQUILUM_FOLDER).join("state")
}

fn file(root: &Path, device: &str) -> PathBuf {
    folder(root).join(format!("{device}.json"))
}

fn write(root: &Path, device: &str, state: &State) {
    for folder in [root.join(AQUILUM_FOLDER), folder(root)] {
        let _ = std::fs::create_dir(folder);
    }
    crate::state_file::save(&file(root, device), state, "память базы");
}

impl State {
    fn load(root: &Path, device: &str) -> Self {
        let mut state: State = crate::state_file::load(&file(root, device)).unwrap_or_default();
        state.expanded.retain(|path| absolute(root, path).exists());
        if let Some(open) = state.decor.get_mut(&Decor::Properties) {
            open.retain(|path, _| absolute(root, path).exists());
        }
        state
    }
}

impl Memory {
    pub fn open(root: Option<&Path>, data_dir: &Path, device: &str) -> Self {
        crate::disk::wait();
        split(data_dir, device);
        let state = root.map(|root| State::load(root, device)).unwrap_or_default();
        Memory(Arc::new(Kept { root: root.map(Path::to_path_buf), device: device.to_owned(), state: Mutex::new(state), queued: AtomicBool::new(false) }))
    }

    pub fn root(&self) -> Option<&Path> {
        self.0.root.as_deref()
    }

    pub fn absolute(&self, path: &str) -> PathBuf {
        absolute(self.root().unwrap_or(Path::new("")), path)
    }

    pub fn relative(&self, path: &Path) -> Option<String> {
        relative(self.root()?, path)
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn edit(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.state();
        let before = state.clone();
        change(&mut state);
        if *state != before && !self.0.queued.swap(true, Ordering::AcqRel) {
            let memory = self.clone();
            crate::disk::run(move || memory.write());
        }
    }

    fn write(&self) {
        self.0.queued.store(false, Ordering::Release);
        let state = self.state().clone();
        if let Some(root) = self.root() {
            write(root, &self.0.device, &state);
        }
    }
}
