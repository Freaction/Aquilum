use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::ui::editor::resolve::Fetch;

pub(super) struct Entry<T> {
    pub(super) value: Fetch<T>,
    pub(super) epoch: u64,
    pub(super) running: bool,
    pub(super) stamp: u64,
    pub(super) used: bool,
    pub(super) next: Option<Fetch<T>>,
}

pub(super) struct Cache<T> {
    pub(super) entries: Mutex<HashMap<String, Entry<T>>>,
    pub(super) epoch: AtomicU64,
}

impl<T> Cache<T> {
    pub(super) fn sweep(&self, mut dropped: impl FnMut(&str)) {
        self.entries.lock().unwrap_or_else(|e| e.into_inner()).retain(|key, entry| {
            let used = std::mem::replace(&mut entry.used, false);
            if !used {
                dropped(key);
            }
            used
        });
    }
}

impl<T> Default for Cache<T> {
    fn default() -> Self {
        Cache { entries: Mutex::new(HashMap::new()), epoch: AtomicU64::new(0) }
    }
}

#[derive(Default)]
pub(super) struct Batch(Mutex<(Vec<String>, bool)>);

impl Batch {
    pub(super) fn add(&self, key: &str) -> bool {
        let mut batch = self.0.lock().unwrap_or_else(|e| e.into_inner());
        batch.0.push(key.to_owned());
        !std::mem::replace(&mut batch.1, true)
    }

    pub(super) fn take(&self) -> Option<Vec<String>> {
        let mut batch = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let taken = std::mem::take(&mut batch.0);
        batch.1 = !taken.is_empty();
        batch.1.then_some(taken)
    }
}

pub(super) fn claim<T: Clone>(store: &Cache<T>, key: &str) -> (Fetch<T>, u64, bool) {
    let epoch = store.epoch.load(Ordering::Acquire);
    let mut entries = store.entries.lock().unwrap_or_else(|e| e.into_inner());
    match entries.get_mut(key) {
        Some(entry) if entry.epoch == epoch || entry.running => {
            entry.used = true;
            (entry.value.clone(), entry.stamp, false)
        }
        Some(entry) => {
            entry.used = true;
            (entry.epoch, entry.running) = (epoch, true);
            (entry.value.clone(), entry.stamp, true)
        }
        None => {
            entries.insert(key.to_owned(), Entry { value: Fetch::Pending, epoch, running: true, stamp: 0, used: true, next: None });
            (Fetch::Pending, 0, true)
        }
    }
}

pub(super) fn wanted<T>(store: &Cache<T>, key: &str) -> bool {
    store.entries.lock().unwrap_or_else(|e| e.into_inner()).get(key).is_some_and(|entry| entry.running)
}

pub(super) fn settle<T: PartialEq>(store: &Cache<T>, key: &str, result: Fetch<T>) -> bool {
    let mut entries = store.entries.lock().unwrap_or_else(|e| e.into_inner());
    let Some(entry) = entries.get_mut(key) else { return false };
    if entry.value == result {
        entry.running = false;
        return entry.epoch != store.epoch.load(Ordering::Acquire);
    }
    entry.next = Some(result);
    true
}

pub(super) fn commit<T>(cache: &Cache<T>, stamps: &AtomicU64) {
    for entry in cache.entries.lock().unwrap_or_else(|e| e.into_inner()).values_mut() {
        if let Some(next) = entry.next.take() {
            entry.value = next;
            entry.stamp = stamps.fetch_add(1, Ordering::AcqRel) + 1;
            entry.running = false;
        }
    }
}
