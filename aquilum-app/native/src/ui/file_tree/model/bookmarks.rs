use std::path::Path;

use aquilum_core::files::error::FileCommandError;
use aquilum_core::files::models::{FileItem, FileItemType};
use aquilum_core::files::workspace::read_directory_impl;

use super::{Decor, TreeModel};

pub(super) const LIST: &str = "";

impl TreeModel {
    pub fn bookmarks(&self) -> bool {
        self.bookmarks
    }

    pub fn show_bookmarks(&mut self, shown: bool) {
        self.bookmarks = shown;
        self.load_bookmarks();
        self.rebuild();
    }

    pub(super) fn load_bookmarks(&mut self) {
        if self.bookmarks {
            self.load(Path::new(LIST));
        }
    }

    pub(super) fn read(&self, dir: &Path) -> Result<Vec<FileItem>, FileCommandError> {
        if dir == Path::new(LIST) { Ok(self.bookmarked()) } else { read_directory_impl(dir) }
    }

    fn bookmarked(&self) -> Vec<FileItem> {
        self.decor_entries(Decor::Bookmark)
            .into_iter()
            .filter_map(|(path, _)| {
                let kind = std::fs::metadata(&path).ok()?;
                Some(FileItem::new(&path, if kind.is_dir() { FileItemType::Folder } else { FileItemType::File }))
            })
            .collect()
    }
}
