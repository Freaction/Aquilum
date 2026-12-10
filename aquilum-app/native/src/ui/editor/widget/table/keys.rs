use masonry::core::keyboard::KeyboardEvent;

use super::*;
use crate::ui::keymap::{self, Command, Scope};

impl TextEditor {
    pub(in super::super) fn table_key(&mut self, ctx: &mut EventCtx<'_>, event: &KeyboardEvent) -> bool {
        if !self.table_active() || event.state != KeyState::Down {
            return self.table_active();
        }
        let command = keymap::command(&[Scope::Text, Scope::Navigation, Scope::Table, Scope::Caret], &event.key, event.modifiers);
        if matches!(command, Some(Command::Undo | Command::Redo | Command::Copy | Command::Cut | Command::SelectAll)) {
            return false;
        }
        let Some((session, view)) = self.table_parts() else {
            self.table = None;
            return false;
        };
        let outcome = match command {
            Some(Command::DeleteBackward | Command::DeleteForward | Command::DeleteWord | Command::DeleteWordForward) => session.clear_range(view),
            Some(Command::Close) => {
                session.range = None;
                Outcome::Repaint
            }
            _ => Outcome::None,
        };
        self.apply(ctx, outcome);
        ctx.set_handled();
        true
    }
}
