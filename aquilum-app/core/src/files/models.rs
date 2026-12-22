use crate::search::paths::is_markdown;
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FileItemType {
    File,
    Folder,
}

#[derive(Clone, Debug, Serialize)]
pub struct FileItem {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub item_type: FileItemType,
}

impl FileItem {
    pub fn new(path: &Path, item_type: FileItemType) -> Self {
        let name = if item_type == FileItemType::File && is_markdown(path) { path.file_stem() } else { path.file_name() };
        FileItem { id: path.to_string_lossy().into_owned(), name: name.unwrap_or_default().to_string_lossy().into_owned(), item_type }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileWriteResult {
    pub hash: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRenameResult {
    pub updated_paths: Vec<std::path::PathBuf>,
}
