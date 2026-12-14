use super::dropbox::hash::hex;
use super::{Delta, Remote, RemoteError, RemoteFile, RemoteResult};
use crate::text::content::Content;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{self, Write};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

const LISTS: usize = 8;
pub const CHECK: Duration = Duration::from_secs(60);

pub type Entry = (String, Option<RemoteFile>);

pub trait Store: Sync {
    fn children(&self, folder: &str) -> RemoteResult<Vec<Entry>>;
    fn meta(&self, path: &str) -> RemoteResult<RemoteFile>;
    fn make_folder(&self, path: &str) -> RemoteResult<()>;
    fn put(&self, path: &str, content: &dyn Content, modified: u64, replaces: Option<&RemoteFile>) -> RemoteResult<RemoteFile>;
    fn remove(&self, file: &RemoteFile) -> RemoteResult<()>;
    fn fetch(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()>;
    fn free(&self) -> RemoteResult<Option<u64>>;
    fn checksum(&self, content: &dyn Content) -> io::Result<String>;
}

pub struct Polled<S> {
    pub store: S,
    check: Duration,
    folders: Mutex<HashSet<String>>,
}

impl<S: Store> Polled<S> {
    pub fn new(store: S, check: Duration) -> Self {
        Self { store, check, folders: Mutex::default() }
    }

    pub fn list(&self) -> RemoteResult<Vec<RemoteFile>> {
        let (mut files, mut level, mut seen) = (Vec::new(), vec![String::new()], HashSet::new());
        while !level.is_empty() {
            let listed = thread::scope(|scope| {
                let walk = |part: &[String]| -> RemoteResult<Vec<Entry>> {
                    let mut found = Vec::new();
                    for folder in part {
                        let children = match self.store.children(folder) {
                            Err(RemoteError::Missing) if !folder.is_empty() => continue,
                            children => children?,
                        };
                        found.extend(children.into_iter().map(|(name, file)| (if folder.is_empty() { name } else { format!("{folder}/{name}") }, file)));
                    }
                    Ok(found)
                };
                let parts: Vec<_> = level.chunks(level.len().div_ceil(LISTS)).map(|part| scope.spawn(move || walk(part))).collect();
                parts.into_iter().map(|part| part.join().expect("обход папок облака")).collect::<RemoteResult<Vec<_>>>()
            })?;
            seen.extend(level.drain(..));
            for (path, file) in listed.into_iter().flatten() {
                match file {
                    Some(file) => files.push(RemoteFile { path, ..file }),
                    None => level.push(path),
                }
            }
        }
        *self.folders.lock().expect("папки облака") = seen;
        Ok(files)
    }

    fn unchanged(&self, file: &RemoteFile) -> RemoteResult<bool> {
        match self.store.meta(&file.path) {
            Ok(now) if now.rev == file.rev => Ok(true),
            Ok(_) => Err(RemoteError::Stale),
            Err(RemoteError::Missing) => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn parents(&self, path: &str) -> RemoteResult<()> {
        let mut known = self.folders.lock().expect("папки облака");
        for folder in path.match_indices('/').map(|(end, _)| &path[..end]) {
            if known.insert(folder.to_owned()) {
                self.store.make_folder(folder).inspect_err(|_| {
                    known.remove(folder);
                })?;
            }
        }
        Ok(())
    }
}

impl<S: Store> Remote for Polled<S> {
    fn snapshot(&self) -> RemoteResult<(String, Vec<RemoteFile>)> {
        let files = match self.list() {
            Err(RemoteError::Missing) => return self.store.make_folder("").and(Err(RemoteError::Missing)),
            files => files?,
        };
        Ok((fingerprint(&files), files))
    }

    fn delta(&self, _: &str) -> RemoteResult<Option<Delta>> {
        Ok(None)
    }

    fn changed(&self, cursor: &str) -> RemoteResult<bool> {
        thread::sleep(self.check);
        Ok(fingerprint(&self.list()?) != cursor)
    }

    fn download(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()> {
        self.store.fetch(file, out)
    }

    fn upload(&self, path: &str, content: &dyn Content, modified: u64, replaces: Option<&RemoteFile>) -> RemoteResult<RemoteFile> {
        if replaces.map(|file| self.unchanged(file)).transpose()? == Some(false) {
            return Err(RemoteError::Stale);
        }
        self.parents(path)?;
        self.store.put(path, content, modified, replaces)
    }

    fn delete(&self, file: &RemoteFile) -> RemoteResult<()> {
        if !self.unchanged(file)? {
            return Ok(());
        }
        match self.store.remove(file) {
            Err(RemoteError::Missing) => Ok(()),
            removed => removed,
        }
    }

    fn find(&self, path: &str) -> RemoteResult<Option<RemoteFile>> {
        match self.store.meta(path) {
            Ok(file) => Ok(Some(file)),
            Err(RemoteError::Missing) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn free(&self) -> RemoteResult<Option<u64>> {
        self.store.free()
    }

    fn checksum(&self, content: &dyn Content) -> io::Result<String> {
        self.store.checksum(content)
    }
}

pub fn folders(store: &impl Store) -> RemoteResult<Vec<String>> {
    match store.children("") {
        Err(RemoteError::Missing) => Ok(Vec::new()),
        listed => Ok(listed?.into_iter().filter(|(_, file)| file.is_none()).map(|(name, _)| name).collect()),
    }
}

fn fingerprint(files: &[RemoteFile]) -> String {
    let mut sorted: Vec<&RemoteFile> = files.iter().collect();
    sorted.sort_unstable_by(|left, right| left.path.cmp(&right.path));
    let mut hasher = Sha256::new();
    for file in sorted {
        hasher.update(format!("{}\0{}\0{}\n", file.path, file.rev, file.checksum));
    }
    hex(&hasher.finalize())
}
