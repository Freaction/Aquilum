use masonry::core::{LayoutCtx, NewWidget, RegisterCtx, WidgetId, WidgetPod};
use masonry::imaging::Painter;
use masonry::kurbo::{Point, Rect, RoundedRect, Size};

use super::IconButton;
use crate::ui::theme;
use crate::ui::tokens::{number, size};

#[derive(Default)]
pub struct ControlBar {
    buttons: Vec<WidgetPod<IconButton>>,
    pub rect: Rect,
}

impl ControlBar {
    pub fn new(buttons: impl IntoIterator<Item = NewWidget<IconButton>>) -> Self {
        ControlBar { buttons: buttons.into_iter().map(NewWidget::to_pod).collect(), rect: Rect::ZERO }
    }

    pub fn ids(&self) -> Vec<WidgetId> {
        self.buttons.iter().map(WidgetPod::id).collect()
    }

    pub fn last(&mut self) -> Option<&mut WidgetPod<IconButton>> {
        self.buttons.last_mut()
    }

    pub fn register(&mut self, ctx: &mut RegisterCtx<'_>) {
        for button in &mut self.buttons {
            ctx.register_child(button);
        }
    }

    pub fn arrange(&mut self, ctx: &mut LayoutCtx<'_>, room: Rect) {
        if self.buttons.is_empty() {
            return;
        }
        let count = self.buttons.len() as f64;
        let width = (room.width() - size::SPACE_24).min(count * (size::SIZE_32 + size::SPACE_8) + size::SPACE_16).max(1.0);
        let cell = (width - size::SPACE_16).max(1.0) / count;
        let left = room.x0 + (room.width() - width) / 2.0;
        let bottom = room.y1 - size::SPACE_16;
        self.rect = Rect::new(left, bottom - size::SIZE_32 - size::SPACE_16, left + width, bottom);
        for (i, button) in self.buttons.iter_mut().enumerate() {
            ctx.run_layout(button, Size::new(cell.max(1.0), size::SIZE_32));
            ctx.place_child(button, Point::new(left + size::SPACE_8 + i as f64 * cell, self.rect.y0 + size::SPACE_8));
        }
    }

    pub fn paint(&self, painter: &mut Painter<'_>) {
        if !self.buttons.is_empty() {
            painter.fill(RoundedRect::from_rect(self.rect, size::RADIUS_XL), theme::current().bg_surface.multiply_alpha(number::OPACITY_60 as f32)).draw();
        }
    }
}
