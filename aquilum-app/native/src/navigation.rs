use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::relative;
use aquilum_core::search::paths::identity;

const MAX_ENTRIES: usize = 100;

#[derive(Default, Deserialize, Serialize)]
struct Stored {
    entries: Vec<String>,
    index: i64,
}

pub struct Navigation {
    file: PathBuf,
    root: Option<PathBuf>,
    entries: Vec<PathBuf>,
    index: Option<usize>,
}

fn load_all(file: &Path) -> BTreeMap<String, Stored> {
    crate::state_file::load(file).unwrap_or_default()
}

impl Navigation {
    pub fn load(data_dir: &Path, root: Option<&Path>) -> Self {
        let file = data_dir.join("navigation.json");
        let mut navigation = Navigation { file, root: root.map(Path::to_path_buf), entries: Vec::new(), index: None };
        let Some(root) = root else { return navigation };
        if let Some(stored) = load_all(&navigation.file).remove(&identity(root)) {
            navigation.entries = stored.entries.iter().map(|rel| crate::paths::absolute(&root, rel)).collect();
            if !navigation.entries.is_empty() {
                navigation.index = Some(stored.index.clamp(0, navigation.entries.len() as i64 - 1) as usize);
            }
        }
        navigation
    }

    pub fn push(&mut self, path: &Path) {
        if self.index.and_then(|i| self.entries.get(i)).is_some_and(|current| identity(current) == identity(path)) {
            return;
        }
        self.entries.truncate(self.index.map_or(0, |i| i + 1));
        self.entries.push(path.to_path_buf());
        if self.entries.len() > MAX_ENTRIES {
            self.entries.drain(..self.entries.len() - MAX_ENTRIES);
        }
        self.index = Some(self.entries.len() - 1);
        self.save();
    }

    pub fn step(&mut self, delta: isize, shown: Option<&Path>) -> Option<PathBuf> {
        let index = self.index?;
        let shown = shown.map(identity);
        let other = |i: usize| shown.as_deref() != Some(identity(&self.entries[i]).as_str());
        let from = if delta < 0 && other(index) { index + 1 } else { index };
        let ahead = std::iter::successors(from.checked_add_signed(delta), |&i| i.checked_add_signed(delta));
        let next = ahead.take_while(|&i| i < self.entries.len()).find(|&i| other(i) && self.entries[i].is_file())?;
        self.index = Some(next);
        self.save();
        self.entries.get(next).cloned()
    }

    pub fn rename(&mut self, from: &Path, to: &Path) {
        let mut moved = false;
        for entry in &mut self.entries {
            if let Some(path) = aquilum_core::files::rebase(entry, from, to) {
                *entry = path;
                moved = true;
            }
        }
        if moved {
            self.save();
        }
    }

    pub fn settle(&self, from: &Path, to: Option<&Path>) {
        crate::disk::wait();
        let mut all = load_all(&self.file);
        crate::state_file::settle(&mut all, from, to);
        crate::state_file::save(&self.file, &all, "историю переходов");
    }

    pub fn can_back(&self) -> bool {
        self.index.is_some_and(|i| i > 0)
    }

    pub fn can_forward(&self) -> bool {
        self.index.is_some_and(|i| i + 1 < self.entries.len())
    }

    fn save(&self) {
        let Some(root) = self.root.clone() else { return };
        let stored = Stored { entries: self.entries.iter().filter_map(|p| relative(&root, p)).collect(), index: self.index.map_or(-1, |i| i as i64) };
        let file = self.file.clone();
        crate::disk::run(move || {
            let mut all = load_all(&file);
            all.insert(identity(&root), stored);
            crate::state_file::save(&file, &all, "историю переходов");
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_step_and_persist() {
        let data = crate::test_dir::tempdir();
        let root = data.path().join("vault");
        let a = root.join("a.md");
        let b = root.join("b.md");
        let c = root.join("c.md");
        std::fs::create_dir_all(&root).unwrap();
        for file in [&a, &b, &c] {
            std::fs::write(file, "").unwrap();
        }
        let mut nav = Navigation::load(data.path(), Some(&root));
        assert!(!nav.can_back() && !nav.can_forward());
        nav.push(&a);
        nav.push(&a);
        nav.push(&b);
        nav.push(&c);
        assert_eq!(nav.step(-1, None), Some(c.clone()), "со страницы вне истории назад ведёт к последней");
        assert_eq!(nav.step(-1, Some(&c)), Some(b.clone()));
        std::fs::remove_file(&b).unwrap();
        assert_eq!(nav.step(1, Some(&b)), Some(c.clone()));
        assert_eq!(nav.step(-1, Some(&c)), Some(a.clone()), "удалённый файл не пропущен");
        assert_eq!(nav.step(-1, Some(&a)), None);
        let d = root.join("d.md");
        std::fs::rename(&c, &d).unwrap();
        nav.rename(&c, &d);
        assert_eq!(nav.step(1, Some(&a)), Some(d.clone()), "история не пошла за переименованием");
        assert_eq!(nav.step(-1, Some(&d)), Some(a.clone()));
        std::fs::rename(&d, &c).unwrap();
        nav.rename(&d, &c);
        assert!(nav.can_forward());
        nav.push(&c);
        assert!(!nav.can_forward());
        crate::disk::wait();
        let nav = Navigation::load(data.path(), Some(&root));
        assert!(nav.can_back());
        assert_eq!(nav.entries, vec![a, c]);
    }
}
