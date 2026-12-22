mod capture;
mod devices;
mod download;
mod listen;
mod live;
mod shared;
mod wait;

use aquilum_core::speech::{self, Tier};
use shared::Order;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

pub use capture::{Chosen, Source};
pub use devices::{AudioDevice, AudioDevices};
pub use download::Progress;
pub use shared::{Heard, Phase};
pub use live::{Level, Notice};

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
        Dictation { root: speech::root(data_dir), wake, downloads: download::Downloads::default(), watch: devices::Watch::default(), shared: Arc::default(), worker: None }
    }

    pub fn watch(&self, on: bool) {
        self.watch.set(on, &self.wake);
    }

    pub fn audio_devices(&self) -> AudioDevices {
        self.watch.list()
    }

    pub fn ready(&self) -> bool {
        !matches!(self.progress(), Progress::Running { .. }) && self.installed().is_some()
    }

    pub fn installed(&self) -> Option<Tier> {
        speech::installed(&self.root)
    }

    pub fn progress(&self) -> Progress {
        self.downloads.progress()
    }

    pub fn download(&mut self, tier: Tier) -> Option<JoinHandle<()>> {
        self.close();
        self.downloads.start(self.root.clone(), tier, Arc::clone(&self.wake))
    }

    pub fn resume(&mut self, tier: Tier) -> Option<JoinHandle<()>> {
        if speech::unfinished(&self.root, tier) {
            return self.download(tier);
        }
        speech::tidy(&self.root);
        None
    }

    pub fn leave(&self) {
        self.downloads.stop();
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

    pub fn missing(&self, tier: Tier) -> u64 {
        speech::missing_bytes(&self.root, tier)
    }

    pub fn start(&mut self, sources: Vec<Source>, chosen: Chosen, terms: Vec<String>) {
        let round = self.turn(Phase::Loading);
        if !self.worker.as_ref().is_some_and(Worker::alive) {
            self.close();
            self.worker = Worker::spawn(self.root.clone(), Arc::clone(&self.shared), Arc::clone(&self.wake));
        }
        if !self.worker.as_ref().is_some_and(|worker| worker.send(Order::Start(sources, chosen, terms, english(), round))) {
            self.shared.lock().unwrap_or_else(|e| e.into_inner()).phase = Phase::Off;
        }
    }

    pub fn choose(&self, chosen: Chosen) {
        if let Some(worker) = &self.worker { worker.send(Order::Choose(chosen)); }
    }

    pub fn pause(&self) {
        self.hold(Phase::Paused, Order::Pause);
    }

    pub fn stop(&self) {
        self.hold(Phase::Off, Order::Stop);
    }

    fn hold(&self, phase: Phase, order: Order) {
        self.turn(phase);
        if let Some(worker) = &self.worker { worker.send(order); }
    }

    fn turn(&self, phase: Phase) -> u64 {
        let mut shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        shared.round += 1;
        (shared.phase, shared.updates, shared.levels) = (phase, Vec::new(), Vec::new());
        shared.round
    }

    pub fn take(&self) -> Heard {
        let mut shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let (phase, levels, round) = (shared.phase, shared.levels.clone(), shared.round);
        std::mem::replace(&mut *shared, Heard { phase, levels, round, ..Heard::default() })
    }

    #[cfg(test)]
    pub(crate) fn hear(&self, phase: Phase, updates: Vec<(Option<Source>, aquilum_core::speech::Update)>) {
        shared::Out { shared: &self.shared, wake: &self.wake, round: 0 }.publish(|heard| {
            heard.phase = phase;
            heard.updates.extend(updates);
        });
    }

    #[cfg(test)]
    pub(crate) fn level(&self, levels: Vec<Level>) {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).levels = levels;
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

struct Worker {
    orders: std::sync::mpsc::Sender<Order>,
    thread: JoinHandle<()>,
}

impl Worker {
    fn spawn(root: PathBuf, shared: Arc<Mutex<Heard>>, wake: Wake) -> Option<Worker> {
        let (orders, inbox) = std::sync::mpsc::channel();
        let thread = aquilum_core::threads::spawn("диктовка", move || listen::run(&root, &inbox, &shared, &wake)).map_err(|error| report!("диктовка не запущена: {error}")).ok()?;
        Some(Worker { orders, thread })
    }

    fn alive(&self) -> bool {
        !self.thread.is_finished()
    }

    fn send(&self, order: Order) -> bool {
        self.orders.send(order).is_ok()
    }

    fn close(self) {
        drop(self.orders);
        let _ = self.thread.join();
    }
}

impl Drop for Dictation {
    fn drop(&mut self) {
        self.close();
    }
}
