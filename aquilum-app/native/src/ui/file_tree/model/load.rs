use std::collections::HashSet;
use std::path::{Path, PathBuf};

use aquilum_core::files::models::{FileItem, FileItemType};
use aquilum_core::files::workspace::read_directory_impl;

use super::{Lists, Row, TreeModel};
use aquilum_core::search::paths::identity;

impl TreeModel {
    pub fn expand_to(&mut self, path: &Path) {
        let Some(root) = self.root.clone() else { return };
        let mut folders: Vec<PathBuf> = path.ancestors().skip(1).take_while(|dir| dir.starts_with(&root) && *dir != root.as_path()).map(Path::to_path_buf).collect();
        folders.reverse();
        for folder in folders {
            let key = identity(&folder);
            if self.expanded.insert(key.clone(), folder.clone()).is_none() && !self.directories.contains_key(&key) {
                self.load(&folder);
            }
        }
        self.rebuild();
    }

    pub fn reload_all(&mut self) {
        self.directories.clear();
        self.times.clear();
        if let Some(root) = self.root.clone() {
            self.load(&root);
        }
        self.rebuild();
    }

    pub fn refresh_paths(&mut self, changed: &[PathBuf]) {
        let mut dirs = HashSet::new();
        for path in changed {
            let mut current = path.parent();
            while let Some(dir) = current {
                if self.directories.contains_key(&identity(dir)) {
                    dirs.insert(dir.to_path_buf());
                    break;
                }
                current = dir.parent();
            }
        }
        for dir in dirs {
            self.load(&dir);
        }
        self.recount(changed);
        self.rebuild();
    }

    fn recount(&mut self, changed: &[PathBuf]) {
        let known: HashSet<PathBuf> = changed.iter().filter_map(|path| path.ancestors().skip(1).find(|dir| self.counts.knows(dir))).map(Path::to_path_buf).collect();
        for dir in known {
            self.counts.refresh(&dir);
        }
    }

    pub(super) fn load(&mut self, dir: &Path) {
        match read_directory_impl(dir) {
            Ok(mut items) => {
                if self.sort.by_time() {
                    self.stamp(&items);
                }
                self.order(&mut items);
                self.directories.insert(identity(dir), items);
            }
            Err(e) => {
                self.directories.remove(&identity(dir));
                report!("папка {} не прочитана: {e}", dir.display());
            }
        }
        let nested: Vec<PathBuf> = self.directories.get(&identity(dir)).into_iter().flatten()
            .filter(|i| i.item_type == FileItemType::Folder && self.expanded.contains_key(&identity(Path::new(&i.id))))
            .filter(|i| !self.directories.contains_key(&identity(Path::new(&i.id))))
            .map(|i| PathBuf::from(&i.id))
            .collect();
        for folder in nested {
            self.load(&folder);
        }
    }

    pub(super) fn rebuild(&mut self) {
        let mut rows = Vec::new();
        if let Some(root) = self.root.clone() {
            let key = identity(&root);
            if self.filter.is_some() {
                let kept = self.survivors(&root);
                if let Some(items) = kept.get(&key) {
                    self.visit(&kept, items, 0, &[], &mut rows);
                }
            } else if let Some(items) = self.directories.get(&key) {
                self.visit(&self.directories, items, 0, &[], &mut rows);
            }
        }
        self.rows = rows;
    }

    fn visit(&self, lists: &Lists, items: &[FileItem], depth: usize, continuing: &[usize], rows: &mut Vec<Row>) {
        let active = self.active.as_deref().map(identity);
        for (index, item) in items.iter().enumerate() {
            let path = PathBuf::from(&item.id);
            let key = identity(&path);
            let folder = item.item_type == FileItemType::Folder;
            let expanded = folder && if self.filter.is_some() { lists.contains_key(&key) } else { self.expanded.contains_key(&key) };
            let count = if folder && self.filter.is_none() { self.counts.total(&path) } else { None };
            let [color, icon] = self.decor.get(&key).map_or([None; 2], |(_, names)| *names);

            rows.push(Row {
                path,
                name: item.name.clone(),
                folder,
                depth,
                expanded,
                color,
                icon,
                items: count,
                guides: continuing.to_vec(),
                marks: self.filter.as_ref().map_or_else(Vec::new, |filter| filter.marks(&item.name)),
                active: active.as_deref() == Some(key.as_str()),
                selected: self.selected.contains(&key),
            });
            if expanded && let Some(children) = lists.get(&key).filter(|c| !c.is_empty()) {
                let is_last = index == items.len() - 1;
                let mut guides: Vec<usize> = continuing
                    .iter()
                    .copied()
                    .filter(|&g| !(is_last && depth > 0 && g == depth - 1))
                    .collect();
                guides.push(depth);
                self.visit(lists, children, depth + 1, &guides, rows);
            }
        }
    }
}
