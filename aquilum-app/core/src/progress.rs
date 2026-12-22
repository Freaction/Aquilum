use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::app_core::{Core, SYNC_AFTER_EDIT};
use crate::marks::{Mark, Marks, Value};

pub const PROGRESS_FOLDER: &str = "progress";
const EDGE: u64 = 4096;
const KEY_LEN: usize = 32;

#[derive(Clone, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
struct Position {
    at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    place: Option<String>,
}

impl Value for Position {
    const FOLDER: &'static str = PROGRESS_FOLDER;

    fn fits(&self, key: &str) -> bool {
        self.at.is_finite() && self.at >= 0.0 && key.len() == KEY_LEN && key.bytes().all(|byte| byte.is_ascii_hexdigit())
    }
}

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
        self.marks::<Position>(Some(root)).remove(key).map(|mark| (mark.value.at, mark.value.place))
    }

    pub fn remember_position(&self, root: &Path, key: &str, at: f64, place: Option<String>, settled: bool) -> io::Result<()> {
        let mark = Mark::now(Position { at, place }).after(self.marks(Some(root)).get(key));
        self.keep_marks(root, Marks::from([(key.to_owned(), mark)]))?;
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
}

#[cfg(test)]
#[path = "progress_tests.rs"]
mod tests;
