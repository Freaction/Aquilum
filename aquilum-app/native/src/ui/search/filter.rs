use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, NewWidget, WidgetId};
use masonry::widgets::Flex;

use super::input::{Placeholder, after_gap, field, input_row};
use crate::i18n::t;
use crate::ui::editor::{TextAction, TextEditor};
use crate::ui::handle::Handle;
use crate::ui::icons;
use crate::ui::settings::controls::InputBox;
use crate::ui::tokens::size;
use crate::ui::widgets::{ControlSize, IconButton, IconView, Pressed, Slot};

#[derive(Clone, Copy)]
pub struct Filter {
    pub input: WidgetId,
    pub field: Handle<TextEditor>,
    pub clear: WidgetId,
    placeholder: Handle<Placeholder>,
    clear_slot: Handle<Slot>,
}

pub fn filter_box(query: &str, hint: String) -> (NewWidget<InputBox<Flex>>, Filter) {
    let (placeholder, field, placeholder_handle) = field(query, hint, size::INPUT_CONTENT_HEIGHT);
    let glyph = ControlSize::Xs.fit().field_icon();
    let icon = IconView::new(icons::SEARCH, glyph, glyph, 1.4, |t| t.icon_faint);
    let clear = NewWidget::new(IconButton::new(icons::X, t("search.clear")).inline());
    let clear_id = clear.id();
    let slot = Slot::shown(after_gap(clear), !query.is_empty());
    let clear_slot = Handle::of(&slot);
    let widget = InputBox::raised(InputBox::compact(input_row(icon, placeholder, Some(slot.erased()))));
    let filter = Filter { input: widget.id(), field, clear: clear_id, placeholder: placeholder_handle, clear_slot };
    (widget, filter)
}

impl Filter {
    pub fn set(self, root: &mut RenderRoot, query: &str) {
        self.field.edit(root, |mut field| TextEditor::reset_text(&mut field, query));
        self.show(root, query);
    }

    fn show(self, root: &mut RenderRoot, query: &str) {
        self.placeholder.edit(root, |mut placeholder| Placeholder::set_empty(&mut placeholder, query.is_empty()));
        self.clear_slot.edit(root, |mut slot| Slot::set_shown(&mut slot, !query.is_empty()));
    }

    pub fn typed(self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> Option<String> {
        if id == self.clear && action.downcast_ref::<Pressed>().is_some() {
            root.focus_on(Some(self.field.id()));
        } else {
            match action.downcast_ref::<TextAction>().filter(|_| id == self.field.id())? {
                TextAction::Changed(query) => {
                    self.show(root, query);
                    return Some(query.clone());
                }
                TextAction::Cancelled => {}
                _ => return None,
            }
        }
        self.set(root, "");
        Some(String::new())
    }
}
