use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use atomic_write_file::AtomicWriteFile;
use serde::{Deserialize, Serialize};

use crate::app_core::{Core, SYNC_AFTER_EDIT};
use crate::history::store::millis;
use crate::history::AQUILUM_FOLDER;
use crate::search::paths::same_path;

pub const PROGRESS_FOLDER: &str = "progress";
const EXTENSION: &str = "json";
const EDGE: u64 = 4096;
const KEY_LEN: usize = 32;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Mark {
    at: f64,
    saved: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    place: Option<String>,
}

type Marks = BTreeMap<String, Mark>;

pub fn key(file: &Path) -> io::Result<String> {
    let mut source = fs::File::open(file)?;
    let size = source.metadata()?.len();
    let mut hasher = blake3::Hasher::new();
    hasher.update(&size.to_le_bytes());
    let mut edge = Vec::new();
    (&mut source).take(EDGE).read_to_end(&mut edge)?;
    source.seek(SeekFrom::Start(size.saturating_sub(EDGE)))?;
    source.take(EDGE).read_to_end(&mut edge)?;
    hasher.update(&edge);
    Ok(hasher.finalize().to_hex()[..KEY_LEN].to_owned())
}

impl Core {
    pub fn last_position(&self, root: &Path, key: &str) -> Option<(f64, Option<String>)> {
        newest(&devices(&self.progress_roots(root)), key).map(|mark| (mark.at, mark.place))
    }

    pub fn remember_position(&self, root: &Path, key: &str, at: f64, place: Option<String>, settled: bool) -> io::Result<()> {
        remember(&self.progress_roots(root), self.history.device(), key, at, place, millis(SystemTime::now()))?;
        if settled {
            self.sync.request(SYNC_AFTER_EDIT);
        }
        Ok(())
    }

    pub fn carry_position(&self, root: &Path, file: &Path) -> io::Result<()> {
        let key = key(file)?;
        match self.last_position(root, &key) {
            Some((at, place)) => self.remember_position(root, &key, at, place, false),
            None => Ok(()),
        }
    }

    fn progress_roots(&self, root: &Path) -> Vec<PathBuf> {
        std::iter::once(root.to_path_buf()).chain(self.known_roots().into_iter().filter(|known| !same_path(known, root))).collect()
    }
}

fn folder(root: &Path) -> PathBuf {
    root.join(AQUILUM_FOLDER).join(PROGRESS_FOLDER)
}

fn own(root: &Path, device: &str) -> PathBuf {
    folder(root).join(format!("{device}.{EXTENSION}"))
}

fn read(file: &Path) -> io::Result<Marks> {
    match fs::read(file) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Marks::default()),
        Err(error) => Err(error),
    }
}

fn write(root: &Path, device: &str, marks: &Marks) -> io::Result<()> {
    fs::create_dir_all(folder(root))?;
    let mut out = AtomicWriteFile::open(own(root, device))?;
    out.write_all(&serde_json::to_vec_pretty(marks)?)?;
    out.commit()
}

fn devices(roots: &[PathBuf]) -> Vec<Marks> {
    roots
        .iter()
        .filter_map(|root| fs::read_dir(folder(root)).ok())
        .flat_map(|files| files.flatten().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == EXTENSION))
        .filter_map(|path| read(&path).ok())
        .collect()
}

fn newest(devices: &[Marks], key: &str) -> Option<Mark> {
    devices
        .iter()
        .filter_map(|marks| marks.get(key))
        .filter(|mark| mark.at.is_finite() && mark.at >= 0.0)
        .max_by(|left, right| left.saved.cmp(&right.saved).then(left.at.total_cmp(&right.at)))
        .cloned()
}

fn remember(roots: &[PathBuf], device: &str, key: &str, at: f64, place: Option<String>, now: u64) -> io::Result<()> {
    if !at.is_finite() || at < 0.0 {
        return Ok(());
    }
    let mut marks = read(&own(&roots[0], device))?;
    marks.retain(|known, _| known.len() == KEY_LEN && known.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let saved = newest(&devices(roots), key).map_or(now, |mark| now.max(mark.saved + 1));
    marks.insert(key.to_owned(), Mark { at, saved, place });
    write(&roots[0], device, &marks)
}

#[cfg(test)]
#[path = "progress_tests.rs"]
mod tests;
