use masonry::app::RenderRoot;
use masonry::kurbo::Point;

use super::FileTree;

impl FileTree {
    pub fn filter(&mut self, root: &mut RenderRoot, query: &str) {
        if let Some(toolbar) = self.toolbar {
            toolbar.filter.set(root, query);
        }
        self.set_filter(root, query);
    }

    pub fn filter_field(&self) -> Option<masonry::core::WidgetId> {
        self.toolbar.map(|toolbar| toolbar.filter.field.id())
    }

    pub fn press_outside(&mut self, root: &mut RenderRoot, at: Point) {
        self.drop(root, false);
        let Some(toolbar) = self.toolbar.filter(|toolbar| root.focused_widget() == Some(toolbar.filter.field.id())) else { return };
        let pressed = root.get_layer_root(0).find_widget_under_pointer(at).map(|widget| widget.id());
        let inside = pressed.zip(root.get_widget(toolbar.filter.input)).is_some_and(|(id, input)| input.find_widget_by_id(id).is_some());
        if !inside {
            root.focus_on(None);
        }
    }

    pub(super) fn set_filter(&mut self, root: &mut RenderRoot, query: &str) {
        self.keep_offset();
        self.model.set_filter(query);
        if !self.model.filtering() {
            self.indexing = None;
        } else if !self.model.indexed() && self.indexing.is_none() {
            self.reindex();
        }
        self.rewind(root);
    }
}
