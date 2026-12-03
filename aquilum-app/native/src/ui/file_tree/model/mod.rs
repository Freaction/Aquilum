mod counts;
mod edit;
mod filter;
#[cfg(test)]
mod filter_tests;
mod load;
mod select;
mod sort;
#[cfg(test)]
mod tests;
mod vault;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use aquilum_core::search::paths::identity;

pub use counts::Counts;
use filter::Filter;
pub use sort::Sort;
pub use vault::{Lists, index};

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub path: PathBuf,
    pub name: String,
    pub folder: bool,
    pub depth: usize,
    pub expanded: bool,
    pub color: Option<&'static str>,
    pub icon: Option<&'static str>,
    pub items: Option<u32>,
    pub guides: Vec<usize>,
    pub marks: Vec<(usize, usize)>,
    pub active: bool,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Decor {
    Color,
    Icon,
}

impl Decor {
    pub const ALL: [Decor; 2] = [Decor::Color, Decor::Icon];

    pub fn names(self) -> Vec<&'static str> {
        match self {
            Decor::Color => crate::ui::palette::NAMES.to_vec(),
            Decor::Icon => crate::ui::icons::marks::MARKS.iter().map(|(name, _)| *name).collect(),
        }
    }

    fn known(self, name: &str) -> Option<&'static str> {
        self.names().into_iter().find(|known| *known == name)
    }
}

#[derive(Debug, PartialEq)]
pub enum Press {
    Rebuild,
    Open { path: PathBuf, new_tab: bool },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Modifiers {
    pub action: bool,
    pub shift: bool,
}

#[derive(Default)]
pub struct TreeModel {
    root: Option<PathBuf>,
    directories: Lists,
    filter: Option<Filter>,
    index: Option<Lists>,
    expanded: BTreeMap<String, PathBuf>,
    collapsed: BTreeMap<String, PathBuf>,
    selected: HashSet<String>,
    anchor: Option<PathBuf>,
    active: Option<PathBuf>,
    renaming: Option<PathBuf>,
    rows: Vec<Row>,
    sort: Sort,
    times: HashMap<String, (i128, i128)>,
    counts: Counts,
    decor: BTreeMap<String, (PathBuf, Names)>,
}

type Names = [Option<&'static str>; 2];

impl TreeModel {
    pub fn new(root: Option<PathBuf>, expanded: impl IntoIterator<Item = PathBuf>) -> Self {
        let expanded = expanded.into_iter().map(|p| (identity(&p), p)).collect();
        let mut model = TreeModel { root, expanded, ..Default::default() };
        model.reload_all();
        model
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn set_counts(&mut self, counts: Counts) {
        self.counts = counts;
        self.rebuild();
    }

    pub fn load_decor(&mut self, decor: Decor, entries: impl IntoIterator<Item = (PathBuf, String)>) {
        for (path, name) in entries {
            if let Some(name) = decor.known(&name) {
                self.decor.entry(identity(&path)).or_insert((path, [None; 2])).1[decor as usize] = Some(name);
            }
        }
        self.rebuild();
    }

    pub fn decorate(&mut self, decor: Decor, paths: &[PathBuf], name: Option<&'static str>) {
        for path in paths {
            let key = identity(path);
            self.decor.entry(key.clone()).or_insert((path.clone(), [None; 2])).1[decor as usize] = name;
            if self.decor[&key].1 == [None; 2] {
                self.decor.remove(&key);
            }
        }
        self.rebuild();
    }

    pub fn decor(&self, decor: Decor, path: &Path) -> Option<&'static str> {
        self.decor.get(&identity(path)).and_then(|(_, names)| names[decor as usize])
    }

    pub fn decor_entries(&self, decor: Decor) -> Vec<(PathBuf, &'static str)> {
        self.decor.values().filter_map(|(path, names)| Some((path.clone(), names[decor as usize]?))).collect()
    }

    pub fn expanded_paths(&self) -> Vec<PathBuf> {
        self.expanded.values().cloned().collect()
    }

    pub fn sort(&self) -> Sort {
        self.sort
    }

    pub fn toggle_all(&mut self) -> bool {
        if self.expanded.is_empty() && self.collapsed.is_empty() {
            return false;
        }
        if self.expanded.is_empty() {
            std::mem::swap(&mut self.expanded, &mut self.collapsed);
        } else {
            self.collapsed = std::mem::take(&mut self.expanded);
        }
        self.rebuild();
        true
    }

    pub fn target_folder(&self) -> Option<PathBuf> {
        let folder = (self.selected.len() == 1)
            .then(|| self.rows.iter().find(|r| r.folder && self.selected.contains(&identity(&r.path))))
            .flatten();
        folder.map(|row| row.path.clone()).or_else(|| self.root.clone())
    }

    pub fn index_of(&self, path: &Path) -> Option<usize> {
        let key = identity(path);
        self.rows.iter().position(|r| identity(&r.path) == key)
    }

    pub fn set_active(&mut self, path: Option<PathBuf>) {
        self.anchor = path.clone();
        self.selected.clear();
        self.active = path;
        self.rebuild();
    }

    pub fn renaming(&self) -> Option<&Path> {
        self.renaming.as_deref()
    }

    pub fn start_rename(&mut self, path: PathBuf) {
        self.renaming = Some(path);
    }

    pub fn stop_rename(&mut self) {
        self.renaming = None;
    }
}
