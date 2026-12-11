use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use masonry::core::{EventCtx, NewWidget, PaintCtx, PointerEvent, UpdateCtx, WidgetId};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Point, Rect};
use masonry::peniko::ImageBrush;

use super::{Request, Shown, Viewer, ViewerAction};
use crate::ui::editor::{paint_zoom, zoom_button};
use crate::ui::keymap::pointer;
use crate::ui::tokens::size;

pub(super) fn fit(size: (u32, u32), room: Rect, most: f64) -> Rect {
    let (width, height) = (f64::from(size.0), f64::from(size.1));
    let k = (room.width() / width).min(room.height() / height).min(most).max(0.0);
    Rect::from_center_size(room.center(), (width * k, height * k))
}

pub(super) fn draw(ctx: &PaintCtx<'_>, painter: &mut Painter<'_>, image: &ImageBrush, place: Rect) {
    let scale = ctx.scale_factor();
    let snap = |v: f64| (v * scale).round() / scale;
    let k = place.width() / f64::from(image.image.width);
    let k = if (k * scale - 1.0).abs() < 0.01 { 1.0 / scale } else { k };
    painter.draw_image(image, Affine::translate((snap(place.x0), snap(place.y0))) * Affine::scale(k));
}

pub(super) fn load(path: PathBuf, width: Option<u32>) -> Receiver<ImageBrush> {
    let (tx, rx) = channel();
    let _ = aquilum_core::threads::background("просмотр медиа", move || {
        let _zone = aq_trace::zone("просмотр: декодирование");
        let picture = match width {
            Some(width) => std::fs::read(&path).ok().and_then(|bytes| crate::images::decode_within(&bytes, width)),
            None => crate::images::poster(&path),
        };
        if let Some(picture) = picture {
            let _ = tx.send(picture.image);
        }
    });
    rx
}

impl Viewer {
    pub(super) fn still(preview: Option<ImageBrush>, file: Option<PathBuf>, tab: bool) -> NewWidget<Self> {
        let whole = file.as_ref().and_then(|file| image::image_dimensions(file).ok()).map(crate::images::fitted);
        let bounds = whole.or(preview.as_ref().map(|image| (image.image.width, image.image.height))).unwrap_or_default();
        Self::open(Shown::Image { file, bounds }, preview, None, tab)
    }

    pub(super) fn receive(&mut self, ctx: &mut UpdateCtx<'_>) -> bool {
        let Some(coming) = &self.coming else { return false };
        match coming.try_recv() {
            Err(TryRecvError::Empty) => return true,
            Ok(image) => {
                self.picture = Some(image);
                ctx.request_render();
            }
            Err(TryRecvError::Disconnected) => {}
        }
        self.coming = None;
        self.sharpen(ctx.scale_factor(), ctx.widget_id());
        self.coming.is_some()
    }

    pub(super) fn sharpen(&mut self, scale: f64, id: WidgetId) {
        let (Shown::Image { file: Some(file), bounds }, None, Some(place)) = (&self.shown, &self.coming, self.placed()) else { return };
        let needed = ((place.width() * scale).ceil() as u32).min(bounds.0);
        if needed > self.asked.max(self.picture.as_ref().map_or(0, |image| image.image.width)) {
            self.asked = if self.asked == 0 { needed } else { bounds.0 };
            self.coming = Some(load(file.clone(), Some(self.asked)));
            crate::ui::timer::wake(id, Instant::now());
        }
    }

    fn placed(&self) -> Option<Rect> {
        let Shown::Image { bounds, .. } = self.shown else { return None };
        let room = self.size.to_rect();
        let room = if self.tab { room.inset(-size::SPACE_24.min(room.width().min(room.height()) / 4.0)) } else { room };
        Some(fit(bounds, room, 1.0)).filter(|place| place.area() > 0.0)
    }

    pub fn full_button(&self) -> Option<Rect> {
        match self.shown {
            Shown::Image { .. } => self.placed().filter(|_| self.tab).map(zoom_button),
            Shown::Video { .. } => Some(self.controls().place(super::Control::Full)),
        }
    }

    pub(super) fn zoom_at(&self, p: Point) -> bool {
        matches!(self.shown, Shown::Image { .. }) && self.full_button().is_some_and(|button| button.contains(p))
    }

    fn zooming(&self) -> bool {
        self.session.pointer.is_some_and(|p| self.zoom_at(p))
    }

    pub(super) fn picture_pointer(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if !self.tab {
            if matches!(event, PointerEvent::Down(_)) {
                ctx.submit_action::<ViewerAction>(ViewerAction::Closed);
            }
            return;
        }
        let was = self.zooming();
        match event {
            PointerEvent::Move(update) => self.session.pointer = Some(ctx.local_position(update.current.position)),
            PointerEvent::Leave(_) => self.session.pointer = None,
            PointerEvent::Down(down) if pointer::press(down.button) && self.zoom_at(ctx.local_position(down.state.position)) => {
                if let (Some(image), Shown::Image { file, .. }) = (self.picture.clone(), &self.shown) {
                    ctx.submit_action::<ViewerAction>(ViewerAction::Full(Request::View(image, file.clone())));
                }
            }
            _ => {}
        }
        if self.zooming() != was {
            ctx.request_render();
        }
    }

    pub(super) fn paint_picture(&self, ctx: &PaintCtx<'_>, painter: &mut Painter<'_>) {
        let (Some(image), Some(place)) = (&self.picture, self.placed()) else { return };
        draw(ctx, painter, image, place);
        if self.tab {
            paint_zoom(painter, place, self.zooming());
        }
    }

    #[cfg(test)]
    pub fn shown(&self) -> Option<&ImageBrush> {
        self.picture.as_ref()
    }
}
