use std::path::Path;

use aquilum_core::files::models::{FileItem, FileItemType};
use aquilum_core::text::matcher::{EXACT, Fold, Matcher, Mode, Options};

use super::vault::Lists;
use super::{Sort, TreeModel};
use aquilum_core::search::paths::identity;

const NAME: Options = Options { fold: Fold::Ascii, mode: Mode::Substring, ..EXACT };

pub struct Filter {
    query: String,
    each: Vec<Matcher>,
    marks: Matcher,
}

impl Filter {
    fn new(query: &str) -> Option<Self> {
        let terms: Vec<&str> = query.split_whitespace().collect();
        (!terms.is_empty()).then(|| Filter { query: query.to_owned(), each: terms.iter().map(|term| Matcher::new(term, NAME)).collect(), marks: Matcher::any(&terms, NAME) })
    }

    fn matches(&self, name: &str) -> bool {
        self.each.iter().all(|matcher| matcher.first(name).is_some())
    }

    pub(super) fn marks(&self, name: &str) -> Vec<(usize, usize)> {
        self.marks.find_all(name).into_iter().map(|found| (found.start, found.end)).collect()
    }
}

fn keep(source: &Lists, filter: &Filter, key: &str, items: &[FileItem], kept: &mut Lists) -> bool {
    let survivors: Vec<FileItem> = items
        .iter()
        .filter(|item| {
            let folder = identity(Path::new(&item.id));
            let inside = item.item_type == FileItemType::Folder && source.get(&folder).is_some_and(|items| keep(source, filter, &folder, items, kept));
            inside || filter.matches(&item.name)
        })
        .cloned()
        .collect();
    let any = !survivors.is_empty();
    if any {
        kept.insert(key.to_owned(), survivors);
    }
    any
}

impl TreeModel {
    pub fn set_filter(&mut self, query: &str) {
        self.filter = Filter::new(query);
        if self.filter.is_none() {
            self.index = None;
        }
        self.rebuild();
    }

    pub fn filtering(&self) -> bool {
        self.filter.is_some()
    }

    pub fn filter_query(&self) -> &str {
        self.filter.as_ref().map_or("", |filter| filter.query.as_str())
    }

    pub fn indexed(&self) -> bool {
        self.index.is_some()
    }

    pub fn set_index(&mut self, index: Lists) {
        if self.filter.is_some() {
            self.index = Some(index);
            self.rebuild();
        }
    }

    pub(super) fn survivors(&mut self, key: &str) -> Lists {
        let mut kept = Lists::new();
        let source = self.index.as_ref().unwrap_or(&self.directories);
        if let (Some(filter), Some(items)) = (&self.filter, source.get(key).or_else(|| self.directories.get(key))) {
            keep(source, filter, key, items, &mut kept);
        }
        if self.index.is_some() && self.sort != Sort::NameAsc {
            if self.sort.by_time() {
                let unknown: Vec<FileItem> = kept.values().flatten().filter(|item| !self.times.contains_key(&identity(Path::new(&item.id)))).cloned().collect();
                self.stamp(&unknown);
            }
            for items in kept.values_mut() {
                self.order(items);
            }
        }
        kept
    }
}
