mod mode;
mod notes;
mod outline;
mod panel;

use std::ops::Range;
use std::path::PathBuf;

pub use aquilum_core::markdown::reader_link as reader;
pub use mode::{Method, Mode};
pub use notes::{base_warning, linked_file_path};
pub use outline::outline;
pub use panel::run;

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Note(PathBuf, Option<usize>),
    Wiki(String),
    Url(String),
    Spot(Range<usize>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub title: String,
    pub counter: Option<String>,
    pub target: Target,
    pub reasons: Vec<String>,
    pub depth: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    pub generation: u64,
    pub items: Vec<Item>,
    pub notice: Option<String>,
}

pub struct Request {
    pub generation: u64,
    pub workspace: PathBuf,
    pub document: PathBuf,
    pub mode: Mode,
    pub method: Method,
    pub text: String,
}
