use std::path::{Path, PathBuf};

use super::TreeModel;
use aquilum_core::search::paths::identity;

fn shifted(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;
    Some(if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) })
}

impl TreeModel {
    pub fn moved(&mut self, sources: &[PathBuf], target: &Path) {
        for source in sources {
            if let Some(name) = source.file_name() {
                self.relocate(source, &target.join(name));
            }
        }
        self.rebuild();
    }

    fn relocate(&mut self, from: &Path, to: &Path) {
        let moved: Vec<(String, PathBuf)> = self.expanded.iter().filter_map(|(key, path)| Some((key.clone(), shifted(path, from, to)?))).collect();
        for (key, path) in moved {
            self.expanded.remove(&key);
            self.expanded.insert(identity(&path), path);
        }
        let decorated: Vec<_> = self.decor.iter().filter_map(|(key, (path, names))| Some((key.clone(), shifted(path, from, to)?, *names))).collect();
        for (key, path, names) in decorated {
            self.decor.remove(&key);
            self.decor.insert(identity(&path), (path, names));
        }
    }

    pub fn patch(&mut self, from: &Path, to: &Path, name: &str) {
        let from_key = identity(from);
        for items in self.directories.values_mut() {
            for item in items.iter_mut().filter(|i| identity(Path::new(&i.id)) == from_key) {
                item.id = to.to_string_lossy().into_owned();
                item.name = name.to_owned();
            }
        }
        self.relocate(from, to);
        if let Some(items) = self.directories.remove(&from_key) {
            self.directories.insert(identity(to), items);
        }
        if self.active.as_deref().is_some_and(|a| identity(a) == from_key) {
            self.active = Some(to.to_path_buf());
        }
        self.rebuild();
    }
}
