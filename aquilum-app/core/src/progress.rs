use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use atomic_write_file::AtomicWriteFile;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::app_core::{Core, SYNC_AFTER_EDIT};
use crate::history::store::millis;
use crate::history::AQUILUM_FOLDER;
use crate::search::paths::slash_path;

pub const PROGRESS_FOLDER: &str = "progress";
const EXTENSION: &str = "json";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Mark {
    at: f64,
    saved: u64,
}

type Marks = BTreeMap<String, Mark>;

impl Core {
    pub fn last_position(&self, root: &Path, video: &Path) -> Option<f64> {
        newest(root, &key(root, video)?).map(|mark| mark.at)
    }

    pub fn remember_position(&self, root: &Path, video: &Path, at: f64, settled: bool) -> io::Result<()> {
        let Some(video) = key(root, video) else { return Ok(()) };
        remember(root, self.history.device(), &video, at, millis(SystemTime::now()))?;
        if settled {
            self.sync.request(SYNC_AFTER_EDIT);
        }
        Ok(())
    }
}

fn key(root: &Path, video: &Path) -> Option<String> {
    Some(slash_path(video.strip_prefix(root).ok()?).nfc().collect::<String>().to_lowercase())
}

fn folder(root: &Path) -> PathBuf {
    root.join(AQUILUM_FOLDER).join(PROGRESS_FOLDER)
}

fn read(file: &Path) -> io::Result<Marks> {
    match fs::read(file) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Marks::default()),
        Err(error) => Err(error),
    }
}

fn newest(root: &Path, video: &str) -> Option<Mark> {
    let files = fs::read_dir(folder(root)).ok()?;
    files
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == EXTENSION))
        .filter_map(|path| read(&path).ok()?.remove(video))
        .filter(|mark| mark.at.is_finite() && mark.at >= 0.0)
        .max_by(|left, right| left.saved.cmp(&right.saved).then(left.at.total_cmp(&right.at)))
}

fn remember(root: &Path, device: &str, video: &str, at: f64, now: u64) -> io::Result<()> {
    if !at.is_finite() || at < 0.0 {
        return Ok(());
    }
    let file = folder(root).join(format!("{device}.{EXTENSION}"));
    let mut own = read(&file)?;
    let saved = newest(root, video).map_or(now, |mark| now.max(mark.saved + 1));
    own.insert(video.to_owned(), Mark { at, saved });
    fs::create_dir_all(folder(root))?;
    let mut out = AtomicWriteFile::open(&file)?;
    out.write_all(&serde_json::to_vec_pretty(&own)?)?;
    out.commit()
}

#[cfg(test)]
#[path = "progress_tests.rs"]
mod tests;
