mod context;

use super::*;
use crate::ui::editor::resolve::{Request, Suggestions};
use crate::ui::editor::slash::Slash;
use crate::ui::keymap::{self, Command, Scope};
use masonry::core::WidgetId;
use masonry::core::keyboard::Modifiers;

const OPEN: &str = "[[";
const CLOSE: &str = "]]";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    Link { wrap: bool, close: bool },
    Key,
    Value,
}

impl Source {
    fn lead(self) -> usize {
        match self {
            Source::Link { wrap: false, .. } => OPEN.len(),
            _ => 0,
        }
    }

    fn local(self) -> bool {
        !matches!(self, Source::Link { .. })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Suggest {
    from: usize,
    pub(in crate::ui::editor::widget) to: usize,
    query: String,
    items: Vec<String>,
    selected: usize,
    source: Source,
}

impl TextEditor {
    fn keep_selected(&self, query: &str, items: &[String]) -> usize {
        self.suggest.as_ref().filter(|s| s.query == query).map_or(0, |s| s.selected.min(items.len().saturating_sub(1)))
    }

    pub(super) fn update_suggest(&mut self, id: WidgetId, inserted: bool) {
        if let Some(next) = self.property_suggest() {
            let selected = self.keep_selected(&next.query, &next.items);
            self.suggest = Some(Suggest { selected, ..next });
            return self.publish_suggest(id);
        }
        let Some(resolver) = self.doc.resolver.clone() else { return };
        self.slash = self.slash_typed().filter(|_| inserted);
        if self.slash.is_some() {
            self.close_suggest();
            return self.publish_commands(id);
        }
        let min = resolver.suggest_min();
        let Some((from, to, query, source)) = self.suggest_context().filter(|c| min.is_some_and(|min| c.2.chars().count() >= min)) else {
            return self.close_suggest();
        };
        let items = resolver.suggest(&query).or_else(|| self.suggest.as_ref().map(|s| s.items.clone())).unwrap_or_default();
        let selected = self.keep_selected(&query, &items);
        self.suggest = Some(Suggest { from, to, query, items, selected, source });
        self.publish_suggest(id);
    }

    pub(super) fn poll_suggest(&mut self, id: WidgetId) {
        let Some(current) = self.suggest.as_ref().filter(|s| !s.source.local()) else { return };
        let Some(items) = self.doc.resolver.as_ref().and_then(|r| r.suggest(&current.query)) else { return };
        if items != current.items {
            if let Some(s) = &mut self.suggest {
                s.items = items;
                s.selected = 0;
            }
            self.publish_suggest(id);
        }
    }

    pub(super) fn publish_suggest(&mut self, id: WidgetId) {
        let Some(resolver) = self.doc.resolver.clone() else { return };
        let view = self.suggest.as_ref().filter(|s| !s.items.is_empty() && self.laid_out()).map(|s| Suggestions {
            editor: id,
            caret: self.caret_at((s.from - s.source.lead()).min(self.focus), 0, Affinity::Downstream),
            query: s.query.clone(),
            items: s.items.clone(),
            selected: s.selected,
        });
        if view != self.suggest_shown {
            self.suggest_shown = view.clone();
            resolver.request(Request::Suggest(view));
        }
    }

    pub(super) fn publish_commands(&mut self, id: WidgetId) {
        let Some(resolver) = self.doc.resolver.clone().filter(|_| self.laid_out()) else { return };
        if let Some(slash) = self.slash.take() {
            resolver.request(Request::Commands { editor: id, caret: self.caret_at(slash, 0, Affinity::Downstream), slash });
        }
    }

    pub(super) fn close_suggest(&mut self) {
        self.suggest = None;
        self.hide_suggest();
    }

    pub(super) fn hide_suggest(&mut self) {
        if self.suggest_shown.take().is_some()
            && let Some(resolver) = &self.doc.resolver
        {
            resolver.request(Request::Suggest(None));
        }
    }

    pub fn accept_suggestion(this: &mut WidgetMut<'_, Self>, index: usize) {
        if this.widget.accept_suggest(index) {
            Self::edited(this);
        }
    }

    pub(super) fn suggest_open(&self) -> bool {
        self.suggest_shown.is_some()
    }

    pub(super) fn suggest_key(&mut self, id: WidgetId, key: &Key, modifiers: Modifiers) -> Option<bool> {
        let count = self.suggest.as_ref().map_or(0, |s| s.items.len());
        if !self.suggest_open() || count == 0 {
            return None;
        }
        let page = 8;
        let current = self.suggest.as_ref().map_or(0, |s| s.selected);
        if keymap::closes(key, modifiers) {
            self.close_suggest();
            return Some(false);
        }
        let selected = match keymap::command(&[Scope::List, Scope::Navigation], key, modifiers)? {
            command @ (Command::ListNext | Command::ListPrevious) => keymap::cycle(current, count, command == Command::ListNext),
            Command::PageDown => (current + page).min(count - 1),
            Command::PageUp => current.saturating_sub(page),
            Command::ListOpen | Command::ListCreate => return Some(self.accept_suggest(current)),
            _ => return None,
        };
        if let Some(s) = &mut self.suggest {
            s.selected = selected;
        }
        self.publish_suggest(id);
        Some(false)
    }

    pub(super) fn accept_suggest(&mut self, index: usize) -> bool {
        let Some((source, title)) = self.suggest.as_ref().and_then(|s| Some((s.source, s.items.get(index)?.clone()))) else { return false };
        let insert = match source {
            Source::Link { wrap, close } => format!("{}{title}{}", if wrap { OPEN } else { "" }, if close { CLOSE } else { "" }),
            Source::Key => format!("{title}: "),
            Source::Value => title,
        };
        self.take_compose();
        let Some((from, to)) = self.suggest.as_ref().map(|s| (s.from, s.to)) else { return false };
        let skip = matches!(source, Source::Link { close: false, .. }) && self.doc.after(to).starts_with(CLOSE);
        let caret = from + insert.len() + if skip { CLOSE.len() } else { 0 };
        self.dispatch(vec![(from..to, insert)], Some((caret, caret)), Kind::Other);
        self.close_suggest();
        true
    }

    pub fn run_command(this: &mut WidgetMut<'_, Self>, slash: usize, command: &Slash) {
        let widget = &mut *this.widget;
        if slash >= widget.doc.len() || widget.doc.slice(slash..slash + 1) != "/" {
            return;
        }
        let (mut text, mut caret) = command.text();
        let mut range = slash..slash + 1;
        if !command.inline {
            let line = widget.doc.line_at(slash);
            let before = widget.doc.slice(line.start..slash).trim_end().len();
            if before > 0 {
                range.start = line.start + before;
                text.insert(0, '\n');
                caret += 1;
            }
            if !widget.doc.slice(range.end..line.end).trim().is_empty() {
                text.push('\n');
            }
        }
        let caret = range.start + caret;
        widget.take_compose();
        widget.follow_caret = true;
        widget.dispatch(vec![(range, text)], Some((caret, caret)), Kind::Other);
        Self::edited(this);
    }
}
