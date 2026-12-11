use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};
use masonry::kurbo::Rect;

use super::super::{App, Outcome};
use crate::ui::note::bar::{Bar, Button, Head};
use crate::ui::widgets::Pressed;

impl App {
    pub(super) fn bars(&self) -> impl Iterator<Item = &Bar> {
        let (note, failed) = (self.note_ids.as_ref().map(|ids| &ids.bar), self.open_error_ids.as_ref().map(|ids| &ids.bar));
        let (book, media) = (self.reader.as_ref().map(|state| &state.bar), self.viewer.as_ref().map(|shown| &shown.bar));
        note.into_iter().chain(failed).chain(book).chain(media)
    }

    pub(in crate::app) fn bar_head<'a>(&self, name: &'a str, actions: Option<&'a str>) -> Head<'a> {
        let steps = (self.navigation.can_back(), self.navigation.can_forward());
        Head { name, actions, steps, focus_mode: self.interface.focus_mode(), compact: self.compact() }
    }

    pub(in crate::app) fn on_page_bar(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> Option<Outcome> {
        action.downcast_ref::<Pressed>()?;
        let button = self.bars().find_map(|bar| bar.button(id))?;
        match button {
            Button::Step(delta) => return Some(self.navigate(root, delta)),
            Button::Focus => self.toggle_focus_mode(root),
            Button::More => {
                let trigger = root.get_widget(id).map_or(Rect::ZERO, |w| w.ctx().bounding_box());
                self.open_page_menu(root, trigger);
            }
        }
        Some(Outcome::default())
    }
}
