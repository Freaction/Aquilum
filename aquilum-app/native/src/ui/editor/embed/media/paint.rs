use masonry::imaging::Painter;
use masonry::kurbo::{Affine, BezPath, Circle, Rect, RoundedRect, Stroke, Vec2};
use masonry::parley::Alignment;
use masonry::peniko::Color;

use super::{BAR_PAD, HANDLE, MediaHit, MediaOverlay, MediaView, PLAY, zoom_button};
use crate::ui::icons::{self, Icon};
use crate::ui::menu::box_shadow;
use crate::ui::theme;
use crate::ui::widgets::paint_glyph;

pub(super) const RADIUS: f64 = 8.0;
const BAR_RADIUS: f64 = 8.0;
const BUTTON_RADIUS: f64 = 6.0;
const ICON: f64 = 16.0;
const ICON_STROKE: f64 = 1.6;
const FOCUS: f64 = 1.0;
const RING: f64 = 4.0;

fn place(image: &masonry::peniko::ImageBrush, frame: Rect, [l, t, r, b]: [f64; 4]) -> (Rect, f64) {
    let (iw, ih) = (f64::from(image.image.width), f64::from(image.image.height));
    let (w, h) = (iw * (r - l) / 100.0, ih * (b - t) / 100.0);
    let k = (frame.width() / w).max(frame.height() / h);
    let x = frame.x0 + (frame.width() - w * k) / 2.0 - iw * l / 100.0 * k;
    let y = frame.y0 + (frame.height() - h * k) / 2.0 - ih * t / 100.0 * k;
    (Rect::new(x, y, x + iw * k, y + ih * k), k)
}

pub fn draw_image(painter: &mut Painter<'_, impl masonry::imaging::PaintSink + ?Sized>, image: &masonry::peniko::ImageBrush, frame: Rect, crop: [f64; 4]) {
    let (placed, k) = place(image, frame, crop);
    painter.with_fill_clip(RoundedRect::from_rect(frame, RADIUS), |painter| painter.draw_image(image, Affine::translate(placed.origin().to_vec2()) * Affine::scale(k)));
}

fn icon_for(view: &MediaView, hit: MediaHit) -> Icon {
    match hit {
        MediaHit::Zoom => icons::MAXIMIZE,
        MediaHit::Crop => icons::CROP,
        MediaHit::Source => icons::CODE_XML,
        _ => match view.line.params.align {
            Alignment::Start | Alignment::Left => icons::ALIGN_LEFT,
            Alignment::End | Alignment::Right => icons::ALIGN_RIGHT,
            _ => icons::ALIGN_CENTER,
        },
    }
}

impl MediaView {
    pub fn paint(&self, painter: &mut Painter<'_>, x: f64, y: f64, overlay: &MediaOverlay) {
        let at = Vec2::new(x, y);
        self.paint_picture(painter, at, overlay);
        self.paint_chrome(painter, at, overlay);
    }

    pub fn paint_picture(&self, painter: &mut Painter<'_>, at: Vec2, overlay: &MediaOverlay) {
        if self.frame.area() <= 0.0 {
            return;
        }
        let frame = self.frame + at;
        let playing = overlay.video.as_ref().and_then(|v| v.frame.as_ref());
        match playing.or(self.image.as_ref()) {
            Some(image) => draw_image(painter, image, frame, self.crop()),
            None => painter.fill(RoundedRect::from_rect(frame, RADIUS), Color::BLACK).draw(),
        }
    }

    pub fn drawn(&self, image: &masonry::peniko::ImageBrush) -> masonry::kurbo::Size {
        place(image, self.frame, self.crop()).0.size()
    }

    pub fn paint_chrome(&self, painter: &mut Painter<'_>, at: Vec2, overlay: &MediaOverlay) {
        if self.frame.area() <= 0.0 {
            return;
        }
        let tm = theme::current();
        let frame = self.frame + at;
        if self.video && overlay.crop.is_none() && overlay.video.is_none() {
            let c = frame.center();
            painter.fill(Circle::new(c, PLAY / 2.0), Color::BLACK.with_alpha(0.5)).draw();
            let mut triangle = BezPath::new();
            triangle.move_to((c.x - PLAY * 0.14, c.y - PLAY * 0.2));
            triangle.line_to((c.x + PLAY * 0.22, c.y));
            triangle.line_to((c.x - PLAY * 0.14, c.y + PLAY * 0.2));
            triangle.close_path();
            painter.fill(&triangle, Color::WHITE).draw();
        }
        if overlay.selected {
            painter.stroke(RoundedRect::from_rect(frame.inflate(RING / 2.0, RING / 2.0), RADIUS + RING / 2.0), &Stroke::new(RING), tm.border_focus_ring).draw();
            painter.stroke(RoundedRect::from_rect(frame.inset(-FOCUS / 2.0), RADIUS), &Stroke::new(FOCUS), tm.border_focus).draw();
        }
        if let Some(crop) = overlay.crop {
            let inner = self.crop_rect(crop) + at;
            painter.with_fill_clip(RoundedRect::from_rect(frame, RADIUS), |painter| {
                for r in [
                    Rect::new(frame.x0, frame.y0, frame.x1, inner.y0),
                    Rect::new(frame.x0, inner.y1, frame.x1, frame.y1),
                    Rect::new(frame.x0, inner.y0, inner.x0, inner.y1),
                    Rect::new(inner.x1, inner.y0, frame.x1, inner.y1),
                ] {
                    painter.fill(r, tm.bg_overlay).draw();
                }
                painter.stroke(inner.inset(-0.5), &Stroke::new(1.0), tm.border_contrast_inverse).draw();
            });
            for h in self.handles(crop) {
                painter.fill(Circle::new(h + at, HANDLE / 2.0), tm.icon_accent).draw();
            }
        }
        if overlay.hovered || overlay.crop.is_some() {
            if overlay.fade < 1.0 {
                let mut group = masonry::imaging::GroupRef::new();
                group.composite.alpha = overlay.fade;
                painter.push_group(group);
                self.paint_toolbar(painter, at, overlay);
                painter.pop_group();
            } else {
                self.paint_toolbar(painter, at, overlay);
            }
        }
    }

    fn paint_toolbar(&self, painter: &mut Painter<'_>, at: Vec2, overlay: &MediaOverlay) {
        let tm = theme::current();
        paint_bar(painter, self.toolbar() + at);
        for (button, rect) in self.toolbar_items() {
            let rect = rect + at;
            match button {
                None => painter.fill(RoundedRect::from_rect(rect, 2.0), tm.icon_quiet).draw(),
                Some(hit) => paint_button(painter, rect, icon_for(self, hit), overlay.hover == Some(hit) || (hit == MediaHit::Crop && overlay.crop.is_some())),
            }
        }
        if self.video {
            return;
        }
        let grip = self.grip() + at;
        box_shadow(painter, RoundedRect::from_rect(grip, BUTTON_RADIUS), tm.shadow_action);
        painter.fill(RoundedRect::from_rect(grip, BUTTON_RADIUS), tm.bg_scrim).draw();
        let hovered = overlay.hover == Some(MediaHit::Grip);
        paint_glyph(painter, grip, icons::MOVE_DIAGONAL, hovered.then_some(tm.bg_surface_overlay), tm.icon_muted, ICON, ICON_STROKE);
    }
}

fn paint_bar(painter: &mut Painter<'_>, bar: Rect) {
    let tm = theme::current();
    let shape = RoundedRect::from_rect(bar, BAR_RADIUS);
    box_shadow(painter, shape, tm.shadow_action);
    painter.fill(shape, tm.bg_scrim).draw();
    painter.stroke(RoundedRect::from_rect(bar.inset(-0.5), BAR_RADIUS), &Stroke::new(1.0), tm.border_contrast_inverse).draw();
}

fn paint_button(painter: &mut Painter<'_>, rect: Rect, icon: Icon, active: bool) {
    let tm = theme::current();
    let color = if active { tm.icon_primary } else { tm.icon_secondary };
    paint_glyph(painter, rect, icon, active.then_some(tm.bg_surface_overlay), color, ICON, ICON_STROKE);
}

pub fn paint_zoom(painter: &mut Painter<'_>, frame: Rect, active: bool) {
    let button = zoom_button(frame);
    paint_bar(painter, button.inset(BAR_PAD));
    paint_button(painter, button, icons::MAXIMIZE, active);
}
