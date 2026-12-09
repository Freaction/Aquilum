use super::super::scan::key;
use crate::sync::{Delta, Remote, RemoteError, RemoteFile, RemoteResult};
use crate::text::content::{read_bytes, Content};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{self, Write};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Default)]
struct State {
    files: BTreeMap<String, RemoteFile>,
    revisions: HashMap<String, Vec<u8>>,
    log: Vec<String>,
    uploads: usize,
    refuse_uploads: bool,
    uploads_offline: bool,
    expired: bool,
    short_downloads: bool,
    latest_only: bool,
    offline: bool,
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
        state.expired = true;
    }

    pub fn refuse_uploads(&self, refuse: bool) {
        self.state.lock().unwrap().refuse_uploads = refuse;
    }

    pub fn uploads_offline(&self, offline: bool) {
        self.state.lock().unwrap().uploads_offline = offline;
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

    pub fn go_offline(&self) {
        self.state.lock().unwrap().offline = true;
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

    fn transfer<T>(&self, work: impl FnOnce() -> RemoteResult<T>) -> RemoteResult<T> {
        let slow = {
            let mut state = self.online()?;
            state.active += 1;
            state.peak = state.peak.max(state.active);
            state.slow
        };
        std::thread::sleep(slow);
        let result = work();
        self.state.lock().unwrap().active -= 1;
        result
    }

    fn online(&self) -> RemoteResult<std::sync::MutexGuard<'_, State>> {
        let state = self.state.lock().unwrap();
        if state.offline { Err(RemoteError::Offline("нет сети".into())) } else { Ok(state) }
    }
}

fn store(state: &mut State, path: &str, bytes: Vec<u8>, modified: u64) -> RemoteFile {
    let rev = format!("r{}", state.log.len() + 1);
    let file = RemoteFile {
        path: path.to_owned(),
        id: format!("id:{path}"),
        rev: rev.clone(),
        checksum: blake3::hash(&bytes).to_hex().to_string(),
        size: bytes.len() as u64,
        modified,
    };
    state.revisions.insert(rev, bytes);
    state.files.insert(key(path), file.clone());
    state.log.push(path.to_owned());
    file
}

impl Remote for FakeRemote {
    fn snapshot(&self) -> RemoteResult<(String, Vec<RemoteFile>)> {
        let state = self.online()?;
        Ok((state.log.len().to_string(), state.files.values().cloned().collect()))
    }

    fn find(&self, path: &str) -> RemoteResult<Option<RemoteFile>> {
        Ok(self.online()?.files.get(&key(path)).cloned())
    }

    fn delta(&self, cursor: &str) -> RemoteResult<Option<Delta>> {
        let mut state = self.online()?;
        if std::mem::take(&mut state.expired) {
            return Ok(None);
        }
        let from: usize = cursor.parse().map_err(|_| RemoteError::Failed("курсор".into()))?;
        let touched: BTreeSet<&String> = state.log[from..].iter().collect();
        let changed = touched.iter().filter_map(|path| state.files.get(&key(path)).cloned()).collect();
        let removed = touched.iter().filter(|path| !state.files.contains_key(&key(path))).map(|path| (*path).clone()).collect();
        Ok(Some(Delta { changed, removed, cursor: state.log.len().to_string() }))
    }

    fn changed(&self, cursor: &str) -> RemoteResult<bool> {
        std::thread::sleep(std::time::Duration::from_millis(20));
        self.fire("changed");
        Ok(self.online()?.log.len().to_string() != cursor)
    }

    fn download(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()> {
        self.transfer(|| {
            let mut state = self.state.lock().unwrap();
            state.downloads.push(file.path.clone());
            let rev = match state.files.get(&key(&file.path)) {
                Some(current) if state.latest_only => current.rev.clone(),
                _ => file.rev.clone(),
            };
            let bytes = state.revisions.get(&rev).ok_or(RemoteError::Missing)?.clone();
            let length = if state.short_downloads { bytes.len() / 2 } else { bytes.len() };
            drop(state);
            out.write_all(&bytes[..length])?;
            self.fire(&format!("download {}", file.path));
            Ok(())
        })
    }

    fn upload(&self, path: &str, content: &dyn Content, modified: u64, replaces: Option<&RemoteFile>) -> RemoteResult<RemoteFile> {
        self.transfer(|| {
            let bytes = read_bytes(content, 0..content.byte_len())?;
            let mut state = self.state.lock().unwrap();
            if state.refuse_uploads {
                return Err(RemoteError::Failed("облако недоступно".into()));
            }
            if state.uploads_offline {
                return Err(RemoteError::Offline("нет сети".into()));
            }
            let current = state.files.get(&key(path)).map(|file| file.rev.clone());
            if current.as_deref() != replaces.map(|file| file.rev.as_str()) {
                return Err(RemoteError::Stale);
            }
            state.uploads += 1;
            Ok(store(&mut state, path, bytes, modified))
        })
    }

    fn delete(&self, file: &RemoteFile) -> RemoteResult<()> {
        let mut state = self.state.lock().unwrap();
        if state.files.get(&key(&file.path)).map(|current| current.rev.as_str()) != Some(file.rev.as_str()) {
            return Err(RemoteError::Stale);
        }
        state.files.remove(&key(&file.path));
        state.log.push(file.path.clone());
        Ok(())
    }

    fn checksum(&self, content: &dyn Content) -> io::Result<String> {
        let bytes = read_bytes(content, 0..content.byte_len())?;
        self.fire("checksum");
        Ok(blake3::hash(&bytes).to_hex().to_string())
    }
}
