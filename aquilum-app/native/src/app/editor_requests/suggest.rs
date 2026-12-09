use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};
use masonry::kurbo::{Point, Vec2};

use super::super::App;
use crate::i18n::t;
use crate::ui::editor::TextEditor;
use crate::ui::editor::resolve::Suggestions;
use crate::ui::menu::{Menu, MenuChoice};
use crate::ui::tokens::size;

impl App {
    pub(in crate::app) fn show_suggest(&mut self, root: &mut RenderRoot, view: Option<Suggestions>) {
        let layer = match (self.suggest_layer.take(), &view) {
            (Some((layer, shown)), Some(view)) if shown.editor == view.editor && shown.items == view.items && shown.query == view.query => Some(layer),
            (shown, _) => {
                if let Some((layer, _)) = shown {
                    root.remove_layer(layer);
                }
                None
            }
        };
        let Some(view) = view else { return };
        let layer = layer.unwrap_or_else(|| {
            let labels: Vec<&str> = view.items.iter().map(String::as_str).collect();
            let menu = Menu::offered(&t("editor.suggestions"), &labels, &view.query, view.editor);
            let layer = menu.id();
            root.add_layer(menu, Point::ZERO);
            layer
        });
        Menu::point(root, layer, view.selected);
        self.suggest_layer = Some((layer, view));
        self.place_suggest(root);
    }

    pub(in crate::app) fn place_suggest(&self, root: &mut RenderRoot) {
        let Some((layer, view)) = &self.suggest_layer else { return };
        let Some(transform) = root.get_widget(view.editor).map(|w| w.ctx().window_transform()) else { return };
        let caret = transform.transform_rect_bbox(view.caret) - Vec2::new(size::PADDING_XS + size::GAP_XS, 0.0);
        self.place_layer(root, *layer, caret);
    }

    pub(crate) fn on_suggest_pick(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> bool {
        let Some((layer, view)) = &self.suggest_layer else { return false };
        if !root.get_widget(*layer).is_some_and(|menu| menu.find_widget_by_id(id).is_some()) {
            return false;
        }
        if let Some(&MenuChoice::Item(index)) = action.downcast_ref::<MenuChoice>() {
            let editor = view.editor;
            root.focus_on(Some(editor));
            root.edit_widget(editor, |mut w| TextEditor::accept_suggestion(&mut w.downcast(), index));
        }
        true
    }
}
