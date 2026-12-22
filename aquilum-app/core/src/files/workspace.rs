use super::attachments::{BOOK_EXTENSIONS, MEDIA_EXTENSIONS};
use super::error::FileCommandError;
use super::models::{FileItem, FileItemType};
use crate::search::paths::{has_extension, is_hidden_name, is_note};
use crate::text::collate;
use std::fs;
use std::path::Path;

pub fn read_directory_impl(path: &Path) -> Result<Vec<FileItem>, FileCommandError> {
    let mut items = Vec::new();

    for entry in fs::read_dir(path)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };

        if is_hidden_name(&entry.file_name()) || file_type.is_symlink() {
            continue;
        }

        let shown = is_note(&path) || has_extension(&path, MEDIA_EXTENSIONS) || has_extension(&path, BOOK_EXTENSIONS);
        if file_type.is_dir() {
            items.push(FileItem::new(&path, FileItemType::Folder));
        } else if file_type.is_file() && shown {
            items.push(FileItem::new(&path, FileItemType::File));
        }
    }

    items.sort_by_cached_key(by_name);

    Ok(items)
}

pub fn by_name(item: &FileItem) -> (bool, collate::Key) {
    (item.item_type == FileItemType::File, collate::key(&item.name))
}
