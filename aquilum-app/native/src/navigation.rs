use std::path::{Path, PathBuf};

use crate::memory::Memory;
use aquilum_core::search::paths::identity;

const MAX_ENTRIES: usize = 100;

pub struct Navigation {
    memory: Memory,
    entries: Vec<PathBuf>,
    index: Option<usize>,
}

impl Navigation {
    pub fn load(memory: Memory) -> Self {
        let state = memory.state().clone();
        let entries: Vec<PathBuf> = state.visited.iter().map(|path| memory.absolute(path)).collect();
        let index = entries.len().checked_sub(1).map(|last| state.visit.map_or(last, |index| index.min(last)));
        Navigation { memory, entries, index }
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
        if self.entries.iter_mut().fold(false, |moved, entry| aquilum_core::files::follow(entry, from, to) | moved) {
            self.save();
        }
    }

    pub fn can_back(&self) -> bool {
        self.index.is_some_and(|i| i > 0)
    }

    pub fn can_forward(&self) -> bool {
        self.index.is_some_and(|i| i + 1 < self.entries.len())
    }

    fn save(&self) {
        let inside = |entries: &[PathBuf]| -> Vec<String> { entries.iter().filter_map(|path| self.memory.relative(path)).collect() };
        self.memory.edit(|state| {
            state.visited = inside(&self.entries);
            state.visit = self.index.and_then(|at| inside(&self.entries[..=at]).len().checked_sub(1));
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
        let mut nav = Navigation::load(Memory::open(Some(&root), &root, ""));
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
        let nav = Navigation::load(Memory::open(Some(&root), &root, ""));
        assert!(nav.can_back());
        assert_eq!(nav.entries, vec![a, c]);
    }

    #[test]
    fn a_note_outside_the_vault_does_not_shift_the_place_in_the_kept_history() {
        let (vault, away) = (crate::test_dir::tempdir(), crate::test_dir::tempdir());
        let mut nav = Navigation::load(Memory::open(Some(vault.path()), vault.path(), ""));
        for path in [vault.path().join("a.md"), away.path().join("чужая.md"), vault.path().join("b.md"), vault.path().join("c.md")] {
            std::fs::write(&path, "").unwrap();
            nav.push(&path);
        }
        let shown = nav.step(-1, Some(&vault.path().join("c.md"))).unwrap();
        assert_eq!(shown, vault.path().join("b.md"));
        let mut nav = Navigation::load(Memory::open(Some(vault.path()), vault.path(), ""));
        assert_eq!(nav.step(-1, Some(&shown)), Some(vault.path().join("a.md")), "после перезапуска «назад» ведёт не туда");
    }
}
