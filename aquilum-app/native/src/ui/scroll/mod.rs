mod area;
pub mod bar;
mod drag;
mod glide;
mod input;
mod pan;
mod widget;

#[cfg(test)]
mod tests;

pub use area::ScrollArea;
pub use drag::{Drag, Motion};
pub use pan::{HScroll, Pan};

use masonry::kurbo::{Axis, Rect, Vec2};

#[derive(Default)]
pub(super) struct Viewport(Option<u64>);

impl Viewport {
    pub(super) fn publish(&mut self, id: u64, bounds: Rect, axis: Axis, offset: f64) {
        crate::render::scroll::publish(id, bounds, axis, offset);
        self.0 = Some(id);
    }

    fn translation(&mut self, ctx: &masonry::core::ComposeCtx<'_>, rect: Rect, axis: Axis, offset: f64) -> Vec2 {
        let scale = ctx.scale_factor();
        let offset = (offset * scale).round() / scale;
        self.publish(ctx.widget_id().to_raw(), ctx.window_transform().transform_rect_bbox(rect), axis, offset);
        axis.pack_vec2(-offset, 0.0)
    }
}

impl Drop for Viewport {
    fn drop(&mut self) {
        if let Some(id) = self.0 {
            crate::render::scroll::forget(id);
        }
    }
}

pub const PAGE: f64 = 0.875;

thread_local! {
    static CONTACT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

pub fn touched() {
    CONTACT.with(|contact| contact.set(contact.get().wrapping_add(1)));
}

pub fn contact() -> u32 {
    CONTACT.with(std::cell::Cell::get)
}

pub fn pixels(delta: &masonry::core::ScrollDelta, scale: f64, page: f64) -> masonry::kurbo::Vec2 {
    use masonry::core::ScrollDelta;
    use masonry::kurbo::Vec2;
    match *delta {
        ScrollDelta::LineDelta(x, y) => Vec2::new(f64::from(x), f64::from(y)) * crate::ui::keymap::gesture::WHEEL_LINE,
        ScrollDelta::PixelDelta(p) => Vec2::new(p.x, p.y) / scale,
        ScrollDelta::PageDelta(x, y) => Vec2::new(f64::from(x), f64::from(y)) * page,
    }
}

pub fn sideways(d: masonry::kurbo::Vec2, shift: bool) -> f64 {
    if shift && d.x == 0.0 {
        d.y
    } else if d.x.abs() > d.y.abs() {
        d.x
    } else {
        0.0
    }
}

#[derive(Debug)]
pub struct Scrolled(pub f64);
