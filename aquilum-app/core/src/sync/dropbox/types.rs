use serde::Deserialize;

#[derive(Deserialize)]
pub struct Owner {
    pub account_id: String,
}

#[derive(Deserialize)]
pub struct Metadata {
    pub path_display: String,
    pub id: String,
    pub rev: String,
    pub content_hash: String,
    pub size: u64,
    pub client_modified: String,
}

#[derive(Deserialize)]
#[serde(tag = ".tag", rename_all = "lowercase")]
pub enum Entry {
    File(Metadata),
    Folder { name: String },
    Deleted { path_display: String, path_lower: String },
}

#[derive(Deserialize)]
pub struct Page {
    pub entries: Vec<Entry>,
    pub cursor: String,
    pub has_more: bool,
}

#[derive(Deserialize)]
pub struct Cursor {
    pub cursor: String,
}

#[derive(Deserialize)]
pub struct Notice {
    pub changes: bool,
    pub backoff: Option<u64>,
}

#[derive(Deserialize)]
pub struct Usage {
    pub used: u64,
    pub allocation: Allocation,
}

#[derive(Deserialize)]
pub struct Allocation {
    pub allocated: u64,
}

#[derive(Deserialize)]
pub struct Session {
    pub session_id: String,
}
