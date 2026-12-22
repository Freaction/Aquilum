use masonry::app::RenderRoot;
use masonry::core::{NewWidget, PropertySet, WidgetId};
use masonry::layout::Length;
use masonry::properties::Gap;
use masonry::properties::types::CrossAxisAlignment;
use masonry::widgets::Flex;

use super::IconButton;
use crate::ui::handle::Handle;
use crate::ui::icons::Icon;
use crate::ui::tokens::size;

pub struct Modes<T>(Vec<(Handle<IconButton>, T)>);

impl<T: Copy + PartialEq> Modes<T> {
    pub fn row(entries: impl IntoIterator<Item = (T, Icon, String)>, current: T) -> (NewWidget<Flex>, Self) {
        let mut row = Flex::row().cross_axis_alignment(CrossAxisAlignment::Center);
        let mut buttons = Vec::new();
        for (mode, icon, label) in entries {
            let button = NewWidget::new(IconButton::mode(icon, label, mode == current));
            buttons.push((Handle::of(&button), mode));
            row = row.with_fixed(button);
        }
        (NewWidget::new(row).with_props(PropertySet::new().with(Gap::new(Length::px(size::SPACE_6)))), Modes(buttons))
    }

    pub fn set(&self, root: &mut RenderRoot, current: T) {
        for (button, mode) in &self.0 {
            button.edit(root, |mut button| IconButton::set_pressed(&mut button, *mode == current));
        }
    }

    pub fn pressed(&self, id: WidgetId) -> Option<T> {
        self.0.iter().find(|(button, _)| button.id() == id).map(|(_, mode)| *mode)
    }

    #[cfg(test)]
    pub fn ids(&self) -> Vec<WidgetId> {
        self.0.iter().map(|(button, _)| button.id()).collect()
    }
}
