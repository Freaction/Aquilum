mod align;
mod catalog;
mod voice;
mod draft;
mod dtln;
mod gain;
mod engine;
mod fetch;
mod finals;
mod mix;
mod session;
mod store;
mod track;
mod unpack;

pub use catalog::Tier;
pub use session::{Session, Update};
pub use store::{disk_bytes, install, installed, missing_bytes, remove, tidy, Failure};

use std::path::{Path, PathBuf};

pub fn root(data_dir: &Path) -> PathBuf {
    data_dir.join("speech")
}

pub fn supported() -> bool {
    catalog::ENGINE.is_some()
}

#[cfg(test)]
mod tests;
