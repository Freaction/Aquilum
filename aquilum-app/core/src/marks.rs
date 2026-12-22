use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use atomic_write_file::AtomicWriteFile;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::app_core::Core;
use crate::history::store::millis;
use crate::history::AQUILUM_FOLDER;
use crate::progress::PROGRESS_FOLDER;
use crate::search::paths::same_path;
use crate::spelling::SPELLING_FOLDER;

const EXTENSION: &str = "json";

pub trait Value: Clone + PartialOrd + Serialize + DeserializeOwned {
    const FOLDER: &'static str;

    fn fits(&self, key: &str) -> bool;
}

#[derive(Clone, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Mark<T> {
    pub saved: u64,
    #[serde(flatten)]
    pub value: T,
}

pub type Marks<T> = BTreeMap<String, Mark<T>>;

impl<T> Mark<T> {
    pub fn now(value: T) -> Self {
        Mark { saved: millis(SystemTime::now()), value }
    }

    pub fn after(self, known: Option<&Mark<T>>) -> Self {
        Mark { saved: known.map_or(self.saved, |known| self.saved.max(known.saved + 1)), ..self }
    }
}

pub fn shared(relative: &str) -> bool {
    let mut parts = relative.split('/');
    matches!((parts.next(), parts.next(), parts.next(), parts.next()), (Some(AQUILUM_FOLDER), Some(PROGRESS_FOLDER | SPELLING_FOLDER), Some(name), None) if !name.starts_with('.'))
}

pub fn shared_folders(root: &Path) -> [PathBuf; 2] {
    [PROGRESS_FOLDER, SPELLING_FOLDER].map(|name| root.join(AQUILUM_FOLDER).join(name))
}

pub fn merge<T: Value>(marks: &mut Marks<T>, fresh: Marks<T>) -> bool {
    let mut changed = false;
    for (key, mark) in fresh {
        if mark.value.fits(&key) && marks.get(&key).is_none_or(|known| *known < mark) {
            marks.insert(key, mark);
            changed = true;
        }
    }
    changed
}

pub(crate) fn folder<T: Value>(root: &Path) -> PathBuf {
    root.join(AQUILUM_FOLDER).join(T::FOLDER)
}

pub(crate) fn own<T: Value>(root: &Path, device: &str) -> PathBuf {
    folder::<T>(root).join(format!("{device}.{EXTENSION}"))
}

pub(crate) fn read<T: Value>(file: &Path) -> io::Result<Marks<T>> {
    let mut marks = Marks::default();
    match fs::read(file) {
        Ok(bytes) => merge(&mut marks, serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => return Err(error),
    };
    Ok(marks)
}

pub(crate) fn gather<T: Value>(roots: &[PathBuf]) -> Marks<T> {
    let files = roots.iter().filter_map(|root| fs::read_dir(folder::<T>(root)).ok()).flat_map(|files| files.flatten().map(|entry| entry.path()));
    let mut marks = Marks::default();
    for file in files.filter(|path| path.extension().is_some_and(|extension| extension == EXTENSION)) {
        merge(&mut marks, read(&file).unwrap_or_default());
    }
    marks
}

pub(crate) fn keep<T: Value>(root: &Path, device: &str, fresh: Marks<T>) -> io::Result<()> {
    let own = own::<T>(root, device);
    let mut marks = read(&own)?;
    if merge(&mut marks, fresh) {
        fs::create_dir_all(folder::<T>(root))?;
        let mut out = AtomicWriteFile::open(own)?;
        out.write_all(&serde_json::to_vec_pretty(&marks)?)?;
        out.commit()?;
    }
    Ok(())
}

impl Core {
    pub fn marks<T: Value>(&self, root: Option<&Path>) -> Marks<T> {
        let others = self.known_roots().into_iter().filter(|known| root.is_none_or(|root| !same_path(known, root)));
        gather(&root.map(Path::to_path_buf).into_iter().chain(others).collect::<Vec<_>>())
    }

    pub fn keep_marks<T: Value>(&self, root: &Path, fresh: Marks<T>) -> io::Result<()> {
        keep(root, self.history.device(), fresh)
    }
}
