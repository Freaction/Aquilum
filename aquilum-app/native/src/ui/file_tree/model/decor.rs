use std::path::{Path, PathBuf};

use aquilum_core::search::paths::identity;
use serde::{Deserialize, Serialize};

use super::TreeModel;

pub const ON: &str = "on";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Decor {
    Color,
    Icon,
    Bookmark,
    Properties,
}

impl Decor {
    pub const ALL: [Decor; 4] = [Decor::Color, Decor::Icon, Decor::Bookmark, Decor::Properties];

    pub fn names(self) -> Vec<&'static str> {
        match self {
            Decor::Color => crate::ui::palette::NAMES.to_vec(),
            Decor::Icon => crate::ui::icons::names(),
            Decor::Bookmark | Decor::Properties => vec![ON],
        }
    }
}

pub(super) type Names = [Option<&'static str>; Decor::ALL.len()];

impl TreeModel {
    pub fn load_decor(&mut self, decor: Decor, entries: impl IntoIterator<Item = (PathBuf, String)>) {
        let known = decor.names();
        for (path, name) in entries {
            if let Some(name) = known.iter().find(|known| **known == name) {
                self.decor.entry(identity(&path)).or_insert((path, Names::default())).1[decor as usize] = Some(name);
            }
        }
    }

    pub fn decorate(&mut self, decor: Decor, paths: &[PathBuf], name: Option<&'static str>) {
        for path in paths {
            let key = identity(path);
            self.decor.entry(key.clone()).or_insert((path.clone(), Names::default())).1[decor as usize] = name;
            if self.decor[&key].1 == Names::default() {
                self.decor.remove(&key);
            }
        }
        self.load_bookmarks();
        self.rebuild();
    }

    pub fn decor(&self, decor: Decor, path: &Path) -> Option<&'static str> {
        self.decor.get(&identity(path)).and_then(|(_, names)| names[decor as usize])
    }

    pub fn decor_entries(&self, decor: Decor) -> Vec<(PathBuf, &'static str)> {
        self.decor.values().filter_map(|(path, names)| Some((path.clone(), names[decor as usize]?))).collect()
    }
}
