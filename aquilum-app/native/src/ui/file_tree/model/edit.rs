use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aquilum_core::files::models::FileItem;
use aquilum_core::files::{follow, rebase};
use aquilum_core::search::paths::{identity, strip_root};

use super::TreeModel;
use super::bookmarks::LIST;

fn shift<T>(entries: &mut BTreeMap<String, T>, from: &Path, to: &Path, path: impl Fn(&mut T) -> &mut PathBuf) {
    let keys: Vec<String> = entries.keys().filter(|key| strip_root(from, Path::new(key)).is_some()).cloned().collect();
    let moved: Vec<T> = keys.iter().filter_map(|key| entries.remove(key)).collect();
    for mut entry in moved {
        follow(path(&mut entry), from, to);
        entries.insert(identity(path(&mut entry)), entry);
    }
}

impl TreeModel {
    pub fn follow(&mut self, moves: &[(PathBuf, PathBuf)]) {
        for (from, to) in moves {
            self.shift(from, to);
        }
        self.rebuild();
    }

    fn shift(&mut self, from: &Path, to: &Path) {
        for path in [&mut self.active, &mut self.anchor, &mut self.renaming].into_iter().flatten() {
            follow(path, from, to);
        }
        shift(&mut self.expanded, from, to, |path| path);
        shift(&mut self.collapsed, from, to, |path| path);
        shift(&mut self.decor, from, to, |(path, _)| path);
        let key_of = |key: &str| rebase(Path::new(key), from, to).map(|path| identity(&path));
        self.selected = std::mem::take(&mut self.selected).into_iter().map(|key| key_of(&key).unwrap_or(key)).collect();
        let parent = from.parent().map(identity);
        self.directories = std::mem::take(&mut self.directories)
            .into_iter()
            .map(|(key, mut items)| {
                let moved = key_of(&key);
                if moved.is_some() || key == LIST || Some(&key) == parent.as_ref() {
                    for item in &mut items {
                        if let Some(path) = rebase(Path::new(&item.id), from, to) {
                            *item = FileItem::new(&path, item.item_type);
                        }
                    }
                }
                (moved.unwrap_or(key), items)
            })
            .collect();
    }
}
