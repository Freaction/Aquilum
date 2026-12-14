use super::{checksum, store, FakeRemote};
use crate::sync::scan::key;
use crate::sync::tests::lab::{Fault, Lab, Op};
use crate::sync::{Delta, Remote, RemoteError, RemoteFile, RemoteResult};
use crate::text::content::{read_bytes, Content};
use std::collections::BTreeSet;
use std::io::{self, Write};

impl Remote for FakeRemote {
    fn snapshot(&self) -> RemoteResult<(String, Vec<RemoteFile>)> {
        let mut state = self.check(Op::List, "")?;
        if std::mem::take(&mut state.vanished) {
            return Err(RemoteError::Missing);
        }
        Ok((state.log.len().to_string(), state.files.values().cloned().collect()))
    }

    fn find(&self, path: &str) -> RemoteResult<Option<RemoteFile>> {
        Ok(self.check(Op::List, path)?.files.get(&key(path)).cloned())
    }

    fn delta(&self, cursor: &str) -> RemoteResult<Option<Delta>> {
        let state = self.check(Op::List, "")?;
        if state.vanished || state.listed {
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
        Ok(self.check(Op::List, "")?.log.len().to_string() != cursor)
    }

    fn download(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()> {
        self.transfer(Op::Download, &file.path, || {
            let mut state = self.state.lock().unwrap();
            state.downloads.push(file.path.clone());
            let rev = match state.files.get(&key(&file.path)) {
                Some(current) if state.latest_only => current.rev.clone(),
                None if state.latest_only => return Err(RemoteError::Missing),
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
        self.state.lock().unwrap().attempts += 1;
        self.transfer(Op::Upload, path, || {
            let bytes = read_bytes(content, 0..content.byte_len())?;
            self.fire(&format!("upload {path}"));
            let mut state = self.state.lock().unwrap();
            let replaced = state.files.get(&key(path)).map_or(0, |file| file.size);
            if state.capacity.is_some_and(|(capacity, _)| state.used() - replaced + bytes.len() as u64 > capacity) {
                return Err(RemoteError::Full);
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
        let mut state = self.check(Op::Delete, &file.path)?;
        match state.files.get(&key(&file.path)) {
            None => return Ok(()),
            Some(current) if current.rev != file.rev => return Err(RemoteError::Stale),
            Some(_) => {}
        }
        state.files.remove(&key(&file.path));
        state.log.push(file.path.clone());
        Ok(())
    }

    fn free(&self) -> RemoteResult<Option<u64>> {
        let state = self.check(Op::Space, "")?;
        Ok(state.capacity.filter(|(_, reported)| *reported).map(|(capacity, _)| capacity.saturating_sub(state.used())))
    }

    fn checksum(&self, content: &dyn Content) -> io::Result<String> {
        let bytes = read_bytes(content, 0..content.byte_len())?;
        self.fire("checksum");
        Ok(checksum(self.state.lock().unwrap().blind, &bytes))
    }
}

impl Lab for FakeRemote {
    fn put(&self, path: &str, text: &str) {
        FakeRemote::put(self, path, text);
    }

    fn text(&self, path: &str) -> Option<String> {
        FakeRemote::text(self, path)
    }

    fn paths(&self) -> Vec<String> {
        FakeRemote::paths(self)
    }

    fn fail(&self, op: Op, path: &str, fault: Fault) {
        self.state.lock().unwrap().faults.push((op, path.to_owned(), fault));
    }

    fn heal(&self) {
        self.state.lock().unwrap().faults.clear();
    }

    fn leave(&self, free: u64, reported: bool) {
        let mut state = self.state.lock().unwrap();
        state.capacity = Some((state.used() + free, reported));
    }

    fn attempts(&self) -> usize {
        self.state.lock().unwrap().attempts
    }
}
