use std::path::Path;

use super::dictionaries;
use super::engines::Checker;

const FOLDERS: [&str; 3] = ["/usr/share/hunspell", "/usr/share/myspell", "/usr/share/myspell/dicts"];

pub(super) fn languages() -> Vec<String> {
    dictionaries::list(&FOLDERS.map(Into::into)).into_iter().filter(|listed| listed.missing().is_none()).map(|listed| listed.name).collect()
}

pub(super) fn open(language: &str) -> Option<Box<dyn Checker>> {
    FOLDERS.iter().find_map(|folder| dictionaries::open(Path::new(folder), language).ok()).map(|(_, checker)| checker)
}
