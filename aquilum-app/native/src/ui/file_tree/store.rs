use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::model::{Decor, Sort};
use crate::state_file::settle;
use aquilum_core::search::paths::identity;

pub(super) struct ExpandedStore {
    path: PathBuf,
    workspaces: BTreeMap<String, Vec<String>>,
    sorts: BTreeMap<String, Sort>,
    decor: [BTreeMap<String, BTreeMap<String, String>>; 2],
    offsets: BTreeMap<String, f64>,
}

#[derive(Default, Deserialize, Serialize)]
struct StoreFile {
    workspaces: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    sorts: BTreeMap<String, Sort>,
    #[serde(default)]
    colors: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    icons: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    offsets: BTreeMap<String, f64>,
}

impl ExpandedStore {
    pub(super) fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("expanded-folders.json");
        let file = crate::state_file::load::<StoreFile>(&path).unwrap_or_default();
        ExpandedStore { path, workspaces: file.workspaces, sorts: file.sorts, decor: [file.colors, file.icons], offsets: file.offsets }
    }

    pub(super) fn offset(&self, root: &Path) -> f64 {
        self.offsets.get(&identity(root)).copied().unwrap_or(0.0)
    }

    pub(super) fn set_offset(&mut self, root: &Path, offset: f64) {
        if self.offset(root) != offset {
            self.offsets.insert(identity(root), offset);
            self.save();
        }
    }

    pub(super) fn sort(&self, root: &Path) -> Sort {
        self.sorts.get(&identity(root)).copied().unwrap_or_default()
    }

    pub(super) fn set_sort(&mut self, root: &Path, sort: Sort) {
        self.sorts.insert(identity(root), sort);
        self.save();
    }

    pub(super) fn decor(&self, root: &Path, decor: Decor) -> Vec<(PathBuf, String)> {
        self.decor[decor as usize].get(&identity(root)).into_iter().flatten().map(|(relative, name)| (root.join(relative), name.clone())).collect()
    }

    pub(super) fn set_decor(&mut self, root: &Path, decor: Decor, entries: &[(PathBuf, &str)]) {
        let relative: BTreeMap<_, _> = entries
            .iter()
            .filter_map(|(path, name)| Some((path.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/"), (*name).to_owned())))
            .collect();
        self.decor[decor as usize].insert(identity(root), relative);
        self.decor[decor as usize].retain(|_, names| !names.is_empty());
        self.save();
    }

    pub(super) fn get(&self, root: &Path) -> Vec<PathBuf> {
        self.workspaces
            .get(&identity(root))
            .into_iter()
            .flatten()
            .map(|relative| root.join(relative))
            .collect()
    }

    pub(super) fn set(&mut self, root: &Path, expanded: &[PathBuf]) {
        let relative = expanded
            .iter()
            .filter_map(|p| p.strip_prefix(root).ok())
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        self.workspaces.insert(identity(root), relative);
        self.save();
    }

    pub(super) fn settle(&mut self, from: &Path, to: Option<&Path>, decor: bool) {
        settle(&mut self.workspaces, from, to);
        settle(&mut self.sorts, from, to);
        settle(&mut self.offsets, from, to);
        if decor {
            self.decor.iter_mut().for_each(|decor| settle(decor, from, to));
        }
        self.save();
    }

    fn save(&self) {
        let [colors, icons] = self.decor.clone();
        let file = StoreFile { workspaces: self.workspaces.clone(), sorts: self.sorts.clone(), colors, icons, offsets: self.offsets.clone() };
        crate::state_file::save(&self.path, &file, "раскрытые папки");
    }
}
