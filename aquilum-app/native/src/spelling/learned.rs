use std::collections::HashSet;

use aquilum_core::marks::{Marks, merge};
use aquilum_core::spelling::Word;

use super::words;

#[derive(Default)]
pub(super) struct Learned {
    pub(super) marks: Marks<Word>,
    pub(super) words: HashSet<String>,
}

impl Learned {
    pub(super) fn known(&self) -> impl Iterator<Item = &String> {
        self.marks.iter().filter(|(_, mark)| mark.value.known).map(|(word, _)| word)
    }

    pub(super) fn take(&mut self, fresh: Marks<Word>) -> bool {
        let changed = merge(&mut self.marks, fresh);
        if changed {
            self.words = self.known().flat_map(|entry| words(entry)).map(|(_, word)| word.to_lowercase()).collect();
        }
        changed
    }
}
