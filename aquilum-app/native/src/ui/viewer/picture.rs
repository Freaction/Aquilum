use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use masonry::core::{EventCtx, NewWidget, PaintCtx, PointerEvent, UpdateCtx, WidgetId, WidgetMut};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Point, Rect, Size, Vec2};
use masonry::peniko::ImageBrush;

use super::{Shown, Viewer, ViewerAction};
use crate::images::{MAX_WIDTH, WHOLE};
use crate::i18n::t;
use crate::ui::icons;
use crate::ui::keymap::{Command, gesture};
use crate::ui::scroll::Motion;
use crate::ui::tokens::size;
use crate::ui::widgets::{ControlBar, IconButton};

const MAX_ZOOM: f64 = 16.0;
pub const CONTROLS: [Command; 3] = [Command::ZoomOut, Command::ZoomIn, Command::ZoomReset];

pub(super) fn controls() -> ControlBar {
    let buttons = [(icons::ZOOM_OUT, "reader.pdf.zoomOut"), (icons::ZOOM_IN, "reader.pdf.zoomIn"), (icons::FULLSCREEN, "reader.actualSize")];
    ControlBar::new(buttons.map(|(icon, label)| NewWidget::new(IconButton::new(icon, t(label)))))
}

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
        let whole = file.as_ref().and_then(|file| image::image_dimensions(file).ok());
        let natural = whole.or(preview.as_ref().map(|image| (image.image.width, image.image.height))).unwrap_or_default();
        Self::open(Shown::Image { file, natural }, preview, None, tab)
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
        let (Shown::Image { file: Some(file), natural }, None, Some(place)) = (&self.shown, &self.coming, self.placed()) else { return };
        let (usual, whole) = (crate::images::fitted(*natural, MAX_WIDTH).0, crate::images::fitted(*natural, WHOLE).0);
        let needed = ((place.width() * scale).ceil() as u32).min(whole);
        let limit = if needed > usual { WHOLE } else if self.asked == 0 { needed } else { usual };
        let held = self.picture.as_ref().map_or(0, |image| image.image.width);
        if limit != self.asked && (held < needed || held > usual && limit != WHOLE) {
            self.asked = limit;
            self.coming = Some(load(file.clone(), Some(limit)));
            crate::ui::timer::wake(id, Instant::now());
        }
    }

    fn room(&self) -> Rect {
        let room = self.size.to_rect();
        if self.tab { Rect { y1: self.bar.rect.y0.max(room.y1 / 2.0), ..room } } else { room }
    }

    fn placed(&self) -> Option<Rect> {
        let Shown::Image { natural, .. } = self.shown else { return None };
        let room = self.room();
        let room = if self.tab { room.inset(-size::SPACE_24.min(room.width().min(room.height()) / 4.0)) } else { room };
        let place = fit(crate::images::fitted(natural, MAX_WIDTH), room, 1.0);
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

    pub fn zoom_picture(this: &mut WidgetMut<'_, Self>, command: Command) -> bool {
        let viewer = &mut this.widget;
        if matches!(viewer.shown, Shown::Video { .. }) {
            return false;
        }
        let factor = match command {
            Command::ZoomIn => gesture::ZOOM_STEP,
            Command::ZoomOut => 1.0 / gesture::ZOOM_STEP,
            _ => 0.0,
        };
        viewer.zoom(factor, viewer.room().center());
        this.ctx.request_layout();
        this.ctx.request_render();
        true
    }

    pub(super) fn picture_pointer(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if !self.tab {
            if matches!(event, PointerEvent::Down(_)) {
                ctx.submit_action::<ViewerAction>(ViewerAction::Closed);
            }
            return;
        }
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

    pub(super) fn paint_picture(&mut self, ctx: &PaintCtx<'_>, painter: &mut Painter<'_>) {
        let (Some(image), Some(place)) = (&self.picture, self.placed()) else { return };
        let room = self.size.to_rect();
        if self.tab {
            self.viewport.publish(ctx.widget_id().to_raw(), ctx.window_transform().transform_rect_bbox(room), Axis::Vertical, -place.y0);
        }
        painter.push_fill_clip(room);
        draw(ctx, painter, image, place);
        painter.pop_clip();
        self.bar.paint(painter);
    }

    #[cfg(test)]
    pub fn place(&self) -> Rect {
        self.placed().unwrap()
    }

    #[cfg(test)]
    pub fn shown(&self) -> Option<&ImageBrush> {
        self.picture.as_ref()
    }
}
