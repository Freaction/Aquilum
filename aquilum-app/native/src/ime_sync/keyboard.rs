use std::collections::VecDeque;
use std::ops::Range;

use masonry::core::Ime;

use super::{AppState, Edit, ImeState, Message};

pub struct Keyboard {
    pub field: ImeState,
    session: i32,
    base: Option<usize>,
    sent: i32,
    last: Option<(ImeState, Option<usize>)>,
    pub outbox: VecDeque<Message>,
}

impl Keyboard {
    pub fn new(session: i32, base: usize, field: ImeState) -> Self {
        let last = Some((field.clone(), Some(base)));
        Keyboard { field, session, base: Some(base), sent: 0, last, outbox: VecDeque::new() }
    }

    pub fn start(&mut self, session: i32, base: usize, field: ImeState) {
        (self.last, self.field, self.session, self.base) = (Some((field.clone(), Some(base))), field, session, Some(base));
    }

    fn send(&mut self, echo: bool) {
        let now = Some((self.field.clone(), self.base));
        if self.last != now {
            self.last = now;
            self.sent += 1;
            self.outbox.push_back(Message { session: self.session, seq: self.sent, echo, base: self.base, state: self.field.clone() });
        }
    }

    pub fn apply(&mut self, applied: i32, base: usize, state: ImeState) {
        if applied < self.sent || self.last == Some((state.clone(), Some(base))) {
            return;
        }
        (self.field, self.base) = (state, Some(base));
        self.send(true);
    }

    fn selection(&self) -> Range<usize> {
        self.field.anchor.min(self.field.cursor)..self.field.anchor.max(self.field.cursor)
    }

    fn splice(&mut self, range: Range<usize>, with: &str, caret: usize) {
        let bound = |p: usize, point: bool| match p {
            p if p < range.start => p,
            p if p > range.end => p + with.len() - range.len(),
            _ if point => range.start + with.len(),
            _ => range.start,
        };
        let compose = self.field.compose.take().map(|c| bound(c.start, true)..bound(c.end, false));
        self.field.text.replace_range(range, with);
        (self.field.anchor, self.field.cursor, self.field.compose) = (caret, caret, compose.filter(|c| c.start < c.end));
    }

    pub fn finish_composing(&mut self) {
        self.field.compose = None;
        self.send(false);
    }

    pub fn write(&mut self, text: &str, composing: bool) {
        let range = self.field.compose.take().unwrap_or(self.selection());
        let end = range.start + text.len();
        self.splice(range.clone(), text, end);
        self.field.compose = (composing && !text.is_empty()).then_some(range.start..end);
        self.send(false);
    }

    pub fn backspace(&mut self) {
        let (at, anchor, cursor) = (self.selection().start, self.field.anchor, self.field.cursor);
        let gone = self.field.text[..at].chars().next_back().map_or(0, char::len_utf8);
        self.splice(at - gone..at, "", 0);
        (self.field.anchor, self.field.cursor) = (anchor - gone, cursor - gone);
        self.send(false);
    }

    pub fn select(&mut self, anchor: usize, cursor: usize) {
        (self.field.anchor, self.field.cursor) = (anchor, cursor);
        self.send(false);
    }

    pub fn delete_key(&mut self, forward: bool) {
        let mut range = self.selection();
        if range.is_empty() {
            let (before, after) = self.field.text.split_at(range.start);
            match forward {
                false => range.start -= before.chars().next_back().map_or(0, char::len_utf8),
                true => range.end += after.chars().next().map_or(0, char::len_utf8),
            }
        }
        self.splice(range.clone(), "", range.start);
        self.send(false);
    }

    pub fn type_key(&mut self, c: char) {
        let range = self.selection();
        self.splice(range.clone(), c.encode_utf8(&mut [0; 4]), range.start + c.len_utf8());
        self.send(false);
    }

    pub fn recompose(&mut self) {
        let (text, caret) = (&self.field.text, self.field.cursor);
        let start = text[..caret].trim_end_matches(|c: char| !c.is_whitespace()).len();
        let end = caret + text[caret..].find(char::is_whitespace).unwrap_or(text.len() - caret);
        self.field.compose = (start < end && self.field.anchor == caret).then_some(start..end);
        self.send(false);
    }

    pub fn react(&mut self) {
        if self.field.compose.as_ref().is_some_and(|c| self.field.anchor != self.field.cursor || !(c.start..=c.end).contains(&self.field.cursor)) {
            self.finish_composing();
        }
    }
}

pub struct App {
    state: AppState,
}

impl From<AppState> for App {
    fn from(state: AppState) -> Self {
        App { state }
    }
}

impl App {
    pub fn new(text: &str) -> Self {
        AppState { text: text.into(), anchor: text.len(), cursor: text.len(), preedit: None }.into()
    }

    pub fn tap(&mut self, at: usize) {
        if let Some((text, _)) = self.state.preedit.take() {
            self.replace(&text);
        }
        let at = (0..=at.min(self.state.text.len())).rev().find(|&at| self.state.text.is_char_boundary(at)).unwrap_or(0);
        (self.state.anchor, self.state.cursor) = (at, at);
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    pub fn text(&self) -> &str {
        &self.state.text
    }

    fn replace(&mut self, with: &str) {
        let range = self.state.range();
        self.state.text.replace_range(range.clone(), with);
        let caret = range.start + with.len();
        (self.state.anchor, self.state.cursor) = (caret, caret);
    }

    pub fn apply(&mut self, edit: Edit) {
        match edit {
            Edit::Ime(Ime::DeleteSurrounding { before_bytes, after_bytes }) => {
                let range = self.state.range();
                let state = &mut self.state;
                state.text.replace_range(range.end..(range.end + after_bytes).min(state.text.len()), "");
                let from = range.start.saturating_sub(before_bytes);
                state.text.replace_range(from..range.start, "");
                (state.anchor, state.cursor) = (state.anchor - (range.start - from), state.cursor - (range.start - from));
            }
            Edit::Ime(Ime::Preedit(text, cursor)) => {
                self.state.preedit = None;
                if !text.is_empty() {
                    self.replace("");
                    let at = cursor.map_or(text.len(), |(at, _)| at);
                    self.state.preedit = Some((text, at));
                }
            }
            Edit::Ime(Ime::Commit(text)) => {
                self.state.preedit = None;
                self.replace(&text);
            }
            Edit::Ime(Ime::Enabled | Ime::Disabled) => {}
            Edit::Enter => {
                self.state.preedit = None;
                let line = self.state.text[..self.state.cursor].rfind('\n').map_or(0, |at| at + 1);
                let next = if self.state.text[line..].starts_with("- ") { "\n- " } else { "\n" };
                self.replace(next);
            }
            Edit::Select { anchor, cursor } => (self.state.anchor, self.state.cursor) = (anchor, cursor),
        }
    }
}
