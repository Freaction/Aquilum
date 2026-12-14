use serde::Deserialize;

#[derive(Deserialize)]
pub struct Item {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub resource_id: String,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub modified: String,
}

#[derive(Deserialize)]
pub struct Listing {
    #[serde(rename = "_embedded")]
    pub embedded: Page,
}

#[derive(Deserialize)]
pub struct Page {
    pub items: Vec<Item>,
    pub total: usize,
}

#[derive(Deserialize)]
pub struct Link {
    pub href: String,
}

#[derive(Deserialize)]
pub struct Folder {
    pub resource_id: String,
}

#[derive(Deserialize, Default)]
pub struct Failure {
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Deserialize)]
pub struct Quota {
    pub total_space: u64,
    pub used_space: u64,
}
