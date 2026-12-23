use super::{Fold, Matcher, Options, EXACT};

const NAME: Options = Options { fold: Fold::Ascii, ..EXACT };

pub struct Terms {
    each: Vec<Matcher>,
    marks: Matcher,
}

impl Terms {
    pub fn new(query: &str) -> Option<Self> {
        let terms: Vec<&str> = query.split_whitespace().collect();
        (!terms.is_empty()).then(|| Self { each: terms.iter().map(|term| Matcher::new(term, NAME)).collect(), marks: Matcher::any(&terms, NAME) })
    }

    pub fn matches(&self, texts: &[&str]) -> bool {
        self.each.iter().all(|matcher| texts.iter().any(|text| matcher.first(text).is_some()))
    }

    pub fn marks(&self, text: &str) -> Vec<(usize, usize)> {
        self.marks.find_all(text).into_iter().map(|found| (found.start, found.end)).collect()
    }
}
