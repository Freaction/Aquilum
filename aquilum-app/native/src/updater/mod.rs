mod apply;
pub mod attempts;
mod release;
#[cfg(target_os = "macos")]
mod tar;
#[cfg(test)]
mod tests;

use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub use attempts::Attempt;
use release::{PUBLIC_KEY, Release, find, verify};

pub use apply::{UPDATE_DIR, apply};

const CHUNK: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Idle,
    Checking,
    Latest,
    Available(Release),
    Downloading { version: String, done: u64, total: Option<u64> },
    Ready(String),
    Installing(String),
    Failed(String),
    ManualRequired { version: String, url: String },
}

#[derive(Clone)]
pub struct Updater {
    data_dir: PathBuf,
    status: Arc<Mutex<Status>>,
    payload: Arc<Mutex<Option<(String, String, Vec<u8>)>>>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

pub const ASKS: bool = cfg!(target_os = "android");

pub fn available() -> bool {
    (cfg!(feature = "installed") || ASKS) && apply::supported()
}

impl Updater {
    pub fn new(data_dir: PathBuf, wake: Arc<dyn Fn() + Send + Sync>) -> Updater {
        let status = match Attempt::check_on_start(&data_dir, env!("CARGO_PKG_VERSION")) {
            Some(attempt) => Status::ManualRequired { version: attempt.version, url: attempt.url },
            None => Status::Idle,
        };
        Updater { data_dir, status: Arc::new(Mutex::new(status)), payload: Arc::new(Mutex::new(None)), wake }
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set(&self, status: Status) {
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = status;
        (self.wake)();
    }

    fn busy(&self) -> bool {
        matches!(self.status(), Status::Checking | Status::Downloading { .. } | Status::Ready(_) | Status::Installing(_))
    }

    pub fn check(&self) {
        if !available() || self.busy() {
            return;
        }
        Attempt::clear(&self.data_dir);
        self.run(|_| match find() {
            Ok(Some(release)) => Status::Available(release),
            Ok(None) => Status::Latest,
            Err(error) => Status::Failed(error),
        });
    }

    fn run(&self, job: impl FnOnce(&Updater) -> Status + Send + 'static) {
        self.set(Status::Checking);
        let this = self.clone();
        if let Err(error) = aquilum_core::threads::background("обновление", move || this.set(job(&this))) {
            self.set(Status::Failed(error.to_string()));
        }
    }

    pub fn install(&self) {
        if !available() || self.busy() || matches!(self.status(), Status::ManualRequired { .. }) {
            return;
        }
        let found = match self.status() {
            Status::Available(release) => Some(release),
            _ => None,
        };
        self.run(move |this| {
            let result = found.map_or_else(find, |release| Ok(Some(release))).and_then(|release| match release {
                Some(release) => this.download(&release).map(|()| Some(release.version)),
                None => Ok(None),
            });
            match result {
                Ok(Some(version)) => Status::Ready(version),
                Ok(None) => Status::Latest,
                Err(error) => Status::Failed(error),
            }
        });
    }

    fn download(&self, release: &Release) -> Result<(), String> {
        self.set(Status::Downloading { version: release.version.clone(), done: 0, total: None });
        let agent = aquilum_core::web_agent::agent("updates", aquilum_core::web_agent::TRANSFER_TIMEOUT);
        let response = agent.get(&release.url).call().map_err(|e| e.to_string())?;
        let total = response.header("Content-Length").and_then(|v| v.parse().ok());
        let mut reader = response.into_reader();
        let mut data = Vec::with_capacity(total.unwrap_or(0) as usize);
        let mut buffer = vec![0u8; CHUNK];
        let step = |done: u64| total.filter(|total| *total > 0).map_or(done >> 20, |total| done * 100 / total);
        let mut shown = step(0);
        loop {
            let read = reader.read(&mut buffer).map_err(|e| e.to_string())?;
            if read == 0 {
                break;
            }
            data.extend_from_slice(&buffer[..read]);
            let done = data.len() as u64;
            if step(done) != shown {
                shown = step(done);
                self.set(Status::Downloading { version: release.version.clone(), done, total });
            }
        }
        verify(&data, &release.signature, PUBLIC_KEY)?;
        *self.payload.lock().unwrap_or_else(|e| e.into_inner()) = Some((release.version.clone(), release.url.clone(), data));
        Ok(())
    }

    pub fn record_attempt(&self, version: &str, url: &str) {
        Attempt::record(&self.data_dir, version, url);
    }

    pub fn fail(&self, error: String) {
        self.set(Status::Failed(error));
    }

    #[cfg(test)]
    pub fn downloaded(&self, version: &str) {
        self.set(Status::Ready(version.to_owned()));
    }

    #[cfg(test)]
    pub fn offer(&self, version: &str) {
        self.set(Status::Available(Release { version: version.to_owned(), url: String::new(), signature: String::new() }));
    }

    pub fn handed_off(&self) {
        Attempt::clear(&self.data_dir);
        self.set(Status::Idle);
    }

    pub fn take_ready(&self) -> Option<(String, String, Vec<u8>)> {
        let Status::Ready(version) = self.status() else { return None };
        let payload = self.payload.lock().unwrap_or_else(|e| e.into_inner()).take()?;
        self.set(Status::Installing(version));
        Some(payload)
    }
}
