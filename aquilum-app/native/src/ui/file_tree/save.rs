use std::collections::BTreeMap;

use super::{Decor, FileTree};

impl FileTree {
    pub(super) fn save(&self) {
        let (memory, model) = (&self.memory, &self.model);
        memory.edit(|state| {
            state.expanded = model.expanded_paths().iter().filter_map(|path| memory.relative(path)).collect();
            state.sort = model.sort();
            state.bookmarks = model.bookmarks();
            state.decor = Decor::ALL
                .into_iter()
                .map(|decor| (decor, model.decor_entries(decor).into_iter().filter_map(|(path, name)| Some((memory.relative(&path)?, name.to_owned()))).collect()))
                .filter(|(_, names): &(Decor, BTreeMap<_, _>)| !names.is_empty())
                .collect();
        });
    }

    pub fn keep_offset(&self) {
        if !self.model.filtering() {
            self.memory.edit(|state| state.offsets[usize::from(self.model.bookmarks())] = self.offset);
        }
    }
}
