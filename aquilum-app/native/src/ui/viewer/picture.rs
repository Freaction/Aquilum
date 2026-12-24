use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use masonry::core::{NewWidget, PaintCtx, UpdateCtx, WidgetId};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Rect};
use masonry::peniko::ImageBrush;

use super::{Shown, Viewer};
use crate::images::{MAX_WIDTH, WHOLE};
use crate::i18n::t;
use crate::ui::icons;
use crate::ui::keymap::Command;
use crate::ui::widgets::{ControlBar, IconButton};

pub const CONTROLS: [Command; 3] = [Command::ZoomOut, Command::ZoomIn, Command::ZoomReset];

pub(super) fn controls() -> ControlBar {
    let buttons = [(icons::ZOOM_OUT, "reader.pdf.zoomOut"), (icons::ZOOM_IN, "reader.pdf.zoomIn"), (icons::FULLSCREEN, "reader.actualSize")];
    ControlBar::new(buttons.map(|(icon, label)| NewWidget::new(IconButton::new(icon, t(label)))))
}

fn draw(ctx: &PaintCtx<'_>, painter: &mut Painter<'_>, image: &ImageBrush, place: Rect) {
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
        let whole = file.as_ref().and_then(|file| crate::images::largest(file));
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

    pub(super) fn paint_frame(&self, ctx: &PaintCtx<'_>, painter: &mut Painter<'_>) {
        let (Some(image), Some(place)) = (self.frame(), self.placed()) else { return };
        painter.push_fill_clip(self.size.to_rect());
        draw(ctx, painter, &image, place);
        painter.pop_clip();
    }

    pub(super) fn paint_picture(&mut self, ctx: &PaintCtx<'_>, painter: &mut Painter<'_>) {
        if let Some(place) = self.placed().filter(|_| self.tab) {
            self.viewport.publish(ctx.widget_id().to_raw(), ctx.window_transform().transform_rect_bbox(self.size.to_rect()), Axis::Vertical, -place.y0);
        }
        self.paint_frame(ctx, painter);
        self.bar.paint(painter);
    }

    #[cfg(test)]
    pub fn shown(&self) -> Option<&ImageBrush> {
        self.picture.as_ref()
    }
}
