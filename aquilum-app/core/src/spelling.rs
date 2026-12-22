use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app_core::Core;
use crate::marks::{self, Value};

pub const SPELLING_FOLDER: &str = "spelling";

#[derive(Clone, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Word {
    pub known: bool,
}

impl Value for Word {
    const FOLDER: &'static str = SPELLING_FOLDER;

    fn fits(&self, key: &str) -> bool {
        !key.is_empty()
    }
}

pub fn folder(root: &Path) -> PathBuf {
    marks::folder::<Word>(root)
}

pub fn holds(path: &Path) -> bool {
    path.parent().is_some_and(|parent| parent.ends_with(folder(Path::new(""))))
}

impl Core {
    pub fn spelling_folders(&self) -> Vec<PathBuf> {
        self.known_roots().iter().map(|root| folder(root)).filter(|folder| folder.is_dir()).collect()
    }
}
