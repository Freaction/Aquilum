mod capture;
mod devices;
mod download;
mod listen;
mod live;

use aquilum_core::speech::{self, Tier};
use listen::{Order, Worker};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

pub use capture::Source;
pub use devices::Microphone;
pub use download::Progress;
pub use listen::{Heard, Phase};
pub use live::Level;

type Wake = Arc<dyn Fn() + Send + Sync>;

pub struct Dictation {
    root: PathBuf,
    wake: Wake,
    downloads: download::Downloads,
    watch: devices::Watch,
    shared: Arc<Mutex<Heard>>,
    worker: Option<Worker>,
}

impl Dictation {
    pub fn new(data_dir: &Path, wake: Wake) -> Dictation {
        let root = speech::root(data_dir);
        speech::tidy(&root);
        Dictation { root, wake, downloads: download::Downloads::default(), watch: devices::Watch::default(), shared: Arc::default(), worker: None }
    }

    pub fn watch(&self, on: bool) {
        self.watch.set(on, &self.wake);
    }

    pub fn microphones(&self) -> Vec<Microphone> {
        self.watch.list()
    }

    pub fn ready(&self) -> bool {
        !matches!(self.progress(), Progress::Running { .. }) && self.installed().is_some()
    }

    pub fn installed(&self) -> Option<Tier> {
        speech::installed(&self.root, english())
    }

    pub fn progress(&self) -> Progress {
        self.downloads.progress()
    }

    pub fn download(&mut self, tier: Tier) -> Option<JoinHandle<()>> {
        self.close();
        self.downloads.start(self.root.clone(), tier, english(), Arc::clone(&self.wake))
    }

    pub fn cancel(&self) {
        self.downloads.cancel();
    }

    pub fn remove(&mut self) -> io::Result<()> {
        self.downloads.cancel();
        self.close();
        speech::remove(&self.root)
    }

    pub fn disk(&self) -> u64 {
        speech::disk_bytes(&self.root)
    }

    pub fn start(&mut self, sources: Vec<Source>, microphone: String, terms: Vec<String>) {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).phase = Phase::Loading;
        if !self.worker.as_ref().is_some_and(Worker::alive) {
            self.close();
            self.worker = Worker::spawn(self.root.clone(), Arc::clone(&self.shared), Arc::clone(&self.wake));
        }
        if !self.worker.as_ref().is_some_and(|worker| worker.send(Order::Start(sources, microphone, terms, english()))) {
            self.shared.lock().unwrap_or_else(|e| e.into_inner()).phase = Phase::Off;
        }
    }

    pub fn pause(&self) {
        if let Some(worker) = &self.worker { worker.send(Order::Pause); }
    }

    pub fn stop(&self) {
        if let Some(worker) = &self.worker {
            worker.send(Order::Stop);
        }
    }

    pub fn take(&self) -> Heard {
        let mut shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let (phase, levels) = (shared.phase, shared.levels.clone());
        std::mem::replace(&mut *shared, Heard { phase, levels, ..Heard::default() })
    }

    pub(crate) fn close(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.close();
        }
    }
}

fn english() -> bool {
    !crate::i18n::is_russian()
}

impl Drop for Dictation {
    fn drop(&mut self) {
        self.close();
    }
}
