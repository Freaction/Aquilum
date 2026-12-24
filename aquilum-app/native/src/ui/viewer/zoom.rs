use masonry::core::{EventCtx, PointerEvent, WidgetMut};
use masonry::kurbo::{Point, Rect, Size, Vec2};
use masonry::peniko::ImageBrush;

use super::{Shown, Viewer, ViewerAction};
use crate::images::MAX_WIDTH;
use crate::ui::keymap::{Command, gesture, pointer};
use crate::ui::scroll::Motion;
use crate::ui::tokens::size;

const MAX_ZOOM: f64 = 16.0;

fn fit(size: (u32, u32), room: Rect, most: f64) -> Rect {
    let (width, height) = (f64::from(size.0), f64::from(size.1));
    let k = (room.width() / width).min(room.height() / height).min(most).max(0.0);
    Rect::from_center_size(room.center(), (width * k, height * k))
}

impl Viewer {
    pub(super) fn frame(&self) -> Option<ImageBrush> {
        self.state().and_then(|state| state.frame).or_else(|| self.picture.clone())
    }

    fn framed(&self) -> bool {
        self.tab && matches!(self.shown, Shown::Image { .. })
    }

    fn room(&self) -> Rect {
        let room = self.size.to_rect();
        if self.framed() { Rect { y1: self.bar.rect.y0.max(room.y1 / 2.0), ..room } } else { room }
    }

    pub(super) fn placed(&self) -> Option<Rect> {
        let (natural, most) = match self.shown {
            Shown::Image { natural, .. } => (crate::images::fitted(natural, MAX_WIDTH), 1.0),
            Shown::Video { .. } => (self.frame().map(|image| (image.image.width, image.image.height))?, f64::INFINITY),
        };
        let room = self.room();
        let room = if self.framed() { room.inset(-size::SPACE_24.min(room.width().min(room.height()) / 4.0)) } else { room };
        let place = fit(natural, room, most);
        Some(Rect::from_center_size(place.center() + self.shift, place.size() * self.zoom)).filter(|place| place.area() > 0.0)
    }

    pub(super) fn settle(&mut self) {
        let spare = self.placed().map_or(Size::ZERO, |place| (place.size() - self.room().size()) / 2.0);
        let within = |at: f64, spare: f64| at.clamp(-spare.max(0.0), spare.max(0.0));
        self.shift = Vec2::new(within(self.shift.x, spare.width), within(self.shift.y, spare.height));
    }

    fn zoom(&mut self, factor: f64, at: Point) {
        let zoom = (self.zoom * factor).clamp(1.0, MAX_ZOOM);
        let at = at - self.room().center();
        self.shift = at + (self.shift - at) * (zoom / self.zoom);
        self.zoom = zoom;
        self.settle();
    }

    pub fn zoom_by(this: &mut WidgetMut<'_, Self>, command: Command) {
        let factor = match command {
            Command::ZoomIn => gesture::ZOOM_STEP,
            Command::ZoomOut => 1.0 / gesture::ZOOM_STEP,
            _ => 0.0,
        };
        let center = this.widget.room().center();
        this.widget.zoom(factor, center);
        this.ctx.request_layout();
        this.ctx.request_render();
    }

    pub(super) fn pointer(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let video = matches!(self.shown, Shown::Video { .. });
        let ready = !video || self.controls_shown();
        let taken = video && self.video_pointer(ctx, event);
        let tapped = self.tapped(ctx, event, ready && !taken);
        if !taken {
            self.moved(ctx, event);
        }
        if tapped && video {
            self.toggle();
        } else if tapped && !self.tab {
            ctx.submit_action::<ViewerAction>(ViewerAction::Closed);
        }
    }

    fn tapped(&mut self, ctx: &EventCtx<'_>, event: &PointerEvent, ready: bool) -> bool {
        match event {
            PointerEvent::Down(down) => self.pressed = (ready && pointer::press(down.button)).then(|| ctx.local_position(down.state.position)),
            PointerEvent::Cancel(_) => self.pressed = None,
            PointerEvent::Up(up) => {
                let slop = pointer::drag_slop(up.pointer.pointer_type);
                return self.pressed.take().is_some_and(|from| (ctx.local_position(up.state.position) - from).hypot() <= slop);
            }
            _ => {}
        }
        false
    }

    fn moved(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.zoom == 1.0 && matches!(event, PointerEvent::Down(_)) {
            return;
        }
        let before = (self.zoom, self.shift);
        let bar = self.bar.rect;
        let wide = self.placed().is_some_and(|place| place.width() > self.size.width);
        match self.drag.motion(ctx, event, self.size.height, wide, |p| !bar.contains(p)) {
            Some(Motion::Zoom(factor, at)) => self.zoom(factor, at),
            Some(Motion::Pan(delta)) => {
                self.shift += delta;
                self.settle();
            }
            None => return,
        }
        if self.zoom != before.0 {
            ctx.request_layout();
        }
        if (self.zoom, self.shift) != before {
            ctx.request_render();
        }
    }

    #[cfg(test)]
    pub fn place(&self) -> Rect {
        self.placed().unwrap()
    }
}
