use aquilum_core::speech::{self, Failure, Tier};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::i18n::{t, t_with};

use super::Wake;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Progress {
    #[default]
    Idle,
    Running { done: u64, total: u64 },
    Failed(String),
}

#[derive(Default)]
pub(super) struct Downloads {
    progress: Arc<Mutex<Progress>>,
    cancel: Arc<AtomicBool>,
    discard: Arc<AtomicBool>,
}

impl Downloads {
    pub(super) fn progress(&self) -> Progress {
        self.progress.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(super) fn start(&self, root: PathBuf, tier: Tier, wake: Wake) -> Option<JoinHandle<()>> {
        if matches!(self.progress(), Progress::Running { .. }) {
            return None;
        }
        self.cancel.store(false, Ordering::Relaxed);
        self.discard.store(false, Ordering::Relaxed);
        let (progress, cancel, discard) = (Arc::clone(&self.progress), Arc::clone(&self.cancel), Arc::clone(&self.discard));
        let set = move |value: Progress| {
            *progress.lock().unwrap_or_else(|e| e.into_inner()) = value;
            wake();
        };
        set(Progress::Running { done: 0, total: speech::missing_bytes(&root, tier) });
        let job = move || {
            let mut shown = 0;
            let mut step = |done: u64, total: u64| {
                let percent = done * 100 / total.max(1);
                if percent != shown {
                    shown = percent;
                    set(Progress::Running { done, total });
                }
            };
            let result = speech::install(&root, tier, &mut step, &cancel);
            if discard.load(Ordering::Relaxed) {
                speech::tidy(&root);
            }
            set(match result {
                Ok(()) | Err(Failure::Cancelled) => Progress::Idle,
                Err(failure) => Progress::Failed(describe(failure)),
            });
        };
        match aquilum_core::threads::background("загрузка моделей диктовки", job) {
            Ok(handle) => Some(handle),
            Err(error) => {
                *self.progress.lock().unwrap_or_else(|e| e.into_inner()) = Progress::Failed(error.to_string());
                None
            }
        }
    }

    pub(super) fn cancel(&self) {
        self.discard.store(true, Ordering::Relaxed);
        self.stop();
    }

    pub(super) fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Drop for Downloads {
    fn drop(&mut self) {
        self.stop();
    }
}

fn describe(failure: Failure) -> String {
    match failure {
        Failure::Unsupported => t("settings.dictation.unsupported"),
        Failure::Network(message) => t_with("settings.dictation.network", &[("message", &message)]),
        Failure::Corrupt(url) => t_with("settings.dictation.corrupt", &[("url", &url)]),
        Failure::Disk(error) => t_with("settings.dictation.disk", &[("message", &error.to_string())]),
        Failure::Cancelled => String::new(),
    }
}
