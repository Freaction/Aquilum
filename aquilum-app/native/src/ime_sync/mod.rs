use std::collections::VecDeque;
use std::ops::Range;

use masonry::core::Ime;

#[cfg(test)]
mod edges;
#[cfg(test)]
mod keyboard;
#[cfg(test)]
mod protocol;
mod session;
mod text;
#[cfg(test)]
mod tests;

pub use session::Session;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImeState {
    pub text: String,
    pub anchor: usize,
    pub cursor: usize,
    pub compose: Option<Range<usize>>,
}

pub struct Message {
    pub session: i32,
    pub seq: i32,
    pub echo: bool,
    pub base: Option<usize>,
    pub state: ImeState,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Edit {
    Ime(Ime),
    Enter,
    Select { anchor: usize, cursor: usize },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppState {
    pub text: String,
    pub anchor: usize,
    pub cursor: usize,
    pub preedit: Option<(String, usize)>,
}

#[derive(Debug, Default)]
struct Mirror {
    seen: AppState,
    ime: ImeState,
    sent: VecDeque<(ImeState, AppState)>,
    drift: bool,
}

impl ImeState {
    pub fn from_utf16(text: String, selection: (usize, usize), compose: Option<(usize, usize)>) -> Self {
        let at = |unit| text::byte_of(&text, unit);
        let compose = compose.map(|(a, b)| at(a.min(b))..at(a.max(b))).filter(|range| !range.is_empty());
        Self { anchor: at(selection.0), cursor: at(selection.1), compose, text }
    }

    pub fn utf16(&self) -> ((usize, usize), Option<(usize, usize)>) {
        let at = |byte| text::utf16_of(&self.text, byte);
        ((at(self.anchor), at(self.cursor)), self.compose.as_ref().map(|range| (at(range.start), at(range.end))))
    }
}

impl AppState {
    fn range(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    pub fn to_ime(&self) -> ImeState {
        let Some((preedit, at)) = &self.preedit else {
            return ImeState { text: self.text.clone(), anchor: self.anchor, cursor: self.cursor, compose: None };
        };
        let mut text = self.text.clone();
        text.insert_str(self.cursor, preedit);
        let caret = self.cursor + at;
        ImeState { text, anchor: caret, cursor: caret, compose: Some(self.cursor..self.cursor + preedit.len()) }
    }
}

impl Mirror {
    fn new(app: &AppState) -> Self {
        Mirror { seen: app.clone(), ime: app.to_ime(), ..Mirror::default() }
    }

    fn report(&mut self, app: &AppState, same_window: bool) -> Option<ImeState> {
        let mut shown = app.to_ime();
        if same_window && shown.compose.is_none() && shown.text == self.ime.text {
            shown.compose.clone_from(&self.ime.compose);
            self.seen = AppState { text: app.text.clone(), anchor: self.ime.anchor, cursor: self.ime.cursor, preedit: None };
            self.drift = (app.anchor, app.cursor) != (self.ime.anchor, self.ime.cursor);
        }
        if same_window && shown == self.ime {
            (self.seen, self.drift) = (app.clone(), false);
            return None;
        }
        if self.sent.back().is_none_or(|(last, _)| *last != shown) {
            self.sent.push_back((shown.clone(), app.clone()));
        }
        Some(shown)
    }

    fn echoed(&mut self, ime: &ImeState) {
        let reported = std::iter::from_fn(|| self.sent.pop_front()).find(|(shown, _)| shown == ime);
        self.seen = reported.map_or_else(|| Self::target(ime), |(_, app)| app);
        (self.ime, self.drift) = (ime.clone(), false);
    }

    fn ime_changed(&mut self, ime: &ImeState) -> Vec<Edit> {
        let target = Self::target(ime);
        let mut edits = Vec::new();
        if self.drift && (target.text != self.seen.text || target.preedit != self.seen.preedit) {
            self.drift = false;
            edits.push(Edit::Select { anchor: self.seen.anchor, cursor: self.seen.cursor });
        }
        if target.text != self.seen.text {
            self.replace(&target, &mut edits);
        }
        if target.preedit.is_none() && (self.seen.anchor, self.seen.cursor) != (target.anchor, target.cursor) {
            edits.push(Edit::Select { anchor: target.anchor, cursor: target.cursor });
            (self.seen.anchor, self.seen.cursor, self.drift) = (target.anchor, target.cursor, false);
        }
        if target.preedit != self.seen.preedit {
            let (text, at) = target.preedit.clone().unwrap_or_default();
            let cursor = (!text.is_empty()).then_some((at, at));
            edits.push(Edit::Ime(Ime::Preedit(text, cursor)));
            self.seen.preedit = target.preedit;
        }
        self.ime.clone_from(ime);
        edits
    }

    fn target(ime: &ImeState) -> AppState {
        let region = ime.compose.clone().filter(|region| ime.anchor == ime.cursor && (region.start..=region.end).contains(&ime.cursor));
        let Some(region) = region else {
            return AppState { text: ime.text.clone(), anchor: ime.anchor, cursor: ime.cursor, preedit: None };
        };
        let mut text = ime.text.clone();
        let preedit = text.drain(region.clone()).collect();
        AppState { text, anchor: region.start, cursor: region.start, preedit: Some((preedit, ime.cursor - region.start)) }
    }

    fn replace(&mut self, target: &AppState, edits: &mut Vec<Edit>) {
        let old = self.seen.range();
        let (start, end, inserted) = text::changed(&self.seen.text, &old, &target.text, &target.range());
        let (before_bytes, after_bytes) = (old.start - start, end - old.end);
        if self.seen.preedit.take().is_some() {
            edits.push(Edit::Ime(Ime::Preedit(String::new(), None)));
        }
        if before_bytes > 0 || after_bytes > 0 {
            edits.push(Edit::Ime(Ime::DeleteSurrounding { before_bytes, after_bytes }));
        }
        let line = inserted.strip_suffix('\n').filter(|line| !line.contains('\n'));
        let commit = line.unwrap_or(inserted);
        if !commit.is_empty() || !old.is_empty() {
            edits.push(Edit::Ime(Ime::Commit(commit.to_owned())));
        }
        if line.is_some() {
            edits.push(Edit::Enter);
        }
        let caret = start + inserted.len();
        self.seen = AppState { text: target.text.clone(), anchor: caret, cursor: caret, preedit: None };
    }
}
