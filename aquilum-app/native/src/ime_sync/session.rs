use std::collections::VecDeque;

use super::{AppState, Edit, ImeState, Message, Mirror};

#[derive(Default)]
pub struct Session {
    mirror: Mirror,
    id: i32,
    base: Option<usize>,
    applied: i32,
    inbox: VecDeque<Message>,
}

impl Session {
    pub fn start(&mut self, base: usize, app: &AppState) -> (i32, ImeState) {
        self.stop();
        (self.mirror.ime, self.base) = (app.to_ime(), Some(base));
        (self.id, self.mirror.ime.clone())
    }

    pub fn stop(&mut self) {
        self.id += 1;
    }

    pub fn base(&self) -> Option<usize> {
        self.base
    }

    pub fn received(&mut self, message: Message) {
        self.inbox.push_back(message);
    }

    pub fn waiting(&self) -> bool {
        !self.inbox.is_empty()
    }

    pub fn take(&mut self, base: usize, app: &AppState) -> Vec<Edit> {
        let Some(message) = self.inbox.pop_front() else { return Vec::new() };
        self.applied = message.seq;
        if message.session != self.id {
            return Vec::new();
        }
        self.base = message.base;
        if message.echo {
            self.mirror.ime = message.state;
            return Vec::new();
        }
        let from = message.base.unwrap_or(0);
        let edits = self.mirror.ime_changed(&message.state, app, message.base == Some(base));
        let global = |edit| match edit {
            Edit::Select { anchor, cursor } => Edit::Select { anchor: from + anchor, cursor: from + cursor },
            edit => edit,
        };
        edits.into_iter().map(global).collect()
    }

    pub fn report(&self, base: usize, app: &AppState) -> Option<(i32, ImeState)> {
        self.mirror.report(app, self.base == Some(base)).map(|shown| (self.applied, shown))
    }
}
