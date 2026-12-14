mod remote;

use super::super::scan::key;
use super::lab::{Fault, Op};
use crate::sync::{RemoteFile, RemoteResult};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Default)]
struct State {
    files: BTreeMap<String, RemoteFile>,
    revisions: HashMap<String, Vec<u8>>,
    log: Vec<String>,
    uploads: usize,
    attempts: usize,
    capacity: Option<(u64, bool)>,
    faults: Vec<(Op, String, Fault)>,
    vanished: bool,
    listed: bool,
    short_downloads: bool,
    latest_only: bool,
    blind: bool,
    after: Option<(String, Box<dyn FnOnce() + Send>)>,
    slow: Duration,
    downloads: Vec<String>,
    active: usize,
    peak: usize,
}

#[derive(Default)]
pub struct FakeRemote {
    state: Mutex<State>,
}

impl FakeRemote {
    pub fn listed() -> Self {
        let remote = Self::default();
        let mut state = remote.state.lock().unwrap();
        (state.listed, state.latest_only) = (true, true);
        drop(state);
        remote
    }

    pub fn blind() -> Self {
        let remote = Self::listed();
        remote.state.lock().unwrap().blind = true;
        remote
    }

    pub fn put(&self, path: &str, text: &str) {
        let mut state = self.state.lock().unwrap();
        store(&mut state, path, text.as_bytes().to_vec(), 0);
    }

    pub fn put_quietly(&self, path: &str, text: &str) {
        let mut state = self.state.lock().unwrap();
        store(&mut state, path, text.as_bytes().to_vec(), 0);
        state.log.pop();
    }

    pub fn short_downloads(&self, short: bool) {
        self.state.lock().unwrap().short_downloads = short;
    }

    pub fn latest_only(&self) {
        self.state.lock().unwrap().latest_only = true;
    }

    pub fn text(&self, path: &str) -> Option<String> {
        let state = self.state.lock().unwrap();
        let file = state.files.get(&key(path))?;
        Some(String::from_utf8(state.revisions[&file.rev].clone()).unwrap())
    }

    pub fn paths(&self) -> Vec<String> {
        self.state.lock().unwrap().files.values().map(|file| file.path.clone()).collect()
    }

    pub fn uploads(&self) -> usize {
        self.state.lock().unwrap().uploads
    }

    pub fn forget_history(&self) {
        let mut state = self.state.lock().unwrap();
        let current: BTreeSet<String> = state.files.values().map(|file| file.rev.clone()).collect();
        state.revisions.retain(|rev, _| current.contains(rev));
    }

    pub fn remove_folder(&self, folder: &str) {
        let mut state = self.state.lock().unwrap();
        let prefix = format!("{}/", key(folder));
        state.files.retain(|path, _| !path.starts_with(&prefix));
        state.log.push(folder.to_owned());
    }

    pub fn wipe_and_expire(&self) {
        let mut state = self.state.lock().unwrap();
        state.files.clear();
        state.vanished = true;
    }

    pub fn once_after(&self, call: &str, action: impl FnOnce() + Send + 'static) {
        self.state.lock().unwrap().after = Some((call.to_owned(), Box::new(action)));
    }

    fn fire(&self, call: &str) {
        let mut state = self.state.lock().unwrap();
        let Some((name, action)) = state.after.take() else { return };
        if name != call {
            state.after = Some((name, action));
            return;
        }
        drop(state);
        action();
    }

    pub fn slow_transfers(&self, slow: Duration) {
        self.state.lock().unwrap().slow = slow;
    }

    pub fn downloads(&self) -> Vec<String> {
        self.state.lock().unwrap().downloads.clone()
    }

    pub fn peak(&self) -> usize {
        self.state.lock().unwrap().peak
    }

    fn transfer<T>(&self, op: Op, path: &str, work: impl FnOnce() -> RemoteResult<T>) -> RemoteResult<T> {
        let slow = {
            let mut state = self.check(op, path)?;
            state.active += 1;
            state.peak = state.peak.max(state.active);
            state.slow
        };
        std::thread::sleep(slow);
        let result = work();
        self.state.lock().unwrap().active -= 1;
        result
    }

    fn check(&self, op: Op, path: &str) -> RemoteResult<std::sync::MutexGuard<'_, State>> {
        let state = self.state.lock().unwrap();
        match state.faults.iter().find(|(at, end, _)| (*at == Op::Any || *at == op) && path.ends_with(end.as_str())) {
            Some((_, _, fault)) => Err(fault.error()),
            None => Ok(state),
        }
    }
}

impl State {
    fn used(&self) -> u64 {
        self.files.values().map(|file| file.size).sum()
    }
}

fn store(state: &mut State, path: &str, bytes: Vec<u8>, modified: u64) -> RemoteFile {
    let rev = format!("r{}", state.log.len() + 1);
    let file = RemoteFile {
        path: path.to_owned(),
        id: format!("id:{path}"),
        rev: rev.clone(),
        checksum: checksum(state.blind, &bytes),
        size: bytes.len() as u64,
        modified,
    };
    state.revisions.insert(rev, bytes);
    state.files.insert(key(path), file.clone());
    state.log.push(path.to_owned());
    file
}

fn checksum(blind: bool, bytes: &[u8]) -> String {
    if blind { String::new() } else { blake3::hash(bytes).to_hex().to_string() }
}
