use masonry::core::{PaintCtx, render_text};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Circle, Rect, RoundedRect, RoundedRectRadii};
use masonry::peniko::Gradient;

use super::{Control, Controls, Session};
use crate::dates::clock;
use crate::ui::icons::{self, Icon};
use crate::ui::text::{Line, Style};
use crate::ui::theme;
use crate::ui::tokens::{number, size};
use crate::ui::widgets::{EASE_OUT, bezier, paint_glyph};
use crate::video::State;

fn played(position: f64, duration: f64) -> f64 {
    if duration > 0.0 { (position / duration).clamp(0.0, 1.0) } else { 0.0 }
}

impl Controls {
    pub fn paint(&self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>, state: &State, session: &Session, shown: bool) {
        if shown {
            self.paint_bar(ctx, painter, state, session);
        }
        self.paint_flash(painter, session);
    }

    fn paint_bar(&self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>, state: &State, session: &Session) {
        let tm = theme::current();
        let bar = self.bar();
        let shade = Gradient::new_linear((bar.x0, bar.y0), (bar.x0, bar.y1)).with_stops([tm.video_controls_bg.with_alpha(0.0), tm.video_controls_bg]);
        painter.fill(RoundedRect::from_rect(bar, RoundedRectRadii::new(0.0, 0.0, self.radius, self.radius)), &shade).draw();
        let mut glyph = |control: Control, icon: Icon| paint_glyph(painter, self.place(control), icon, None, tm.video_controls_icon, size::VIDEO_ICON_SIZE, number::VIDEO_ICON_STROKE);
        glyph(Control::Toggle, if state.playing { icons::PAUSE } else { icons::PLAY });
        glyph(Control::Mute, if state.muted { icons::VOLUME_OFF } else { icons::VOLUME });
        glyph(Control::Full, if self.full { icons::MINIMIZE } else { icons::MAXIMIZE });
        let position = session.scrubbed().map_or(state.position, |fraction| fraction * state.duration);
        let track = self.track();
        let radius = size::VIDEO_TRACK_HEIGHT / 2.0;
        let knob = track.x0 + track.width() * played(position, state.duration);
        painter.fill(RoundedRect::from_rect(track, radius), tm.video_track_bg).draw();
        painter.fill(RoundedRect::new(track.x0, track.y0, knob, track.y1, radius), tm.video_track_fill).draw();
        painter.fill(Circle::new((knob, track.center().y), size::VIDEO_KNOB_SIZE / 2.0), tm.video_track_fill).draw();
        let style = Style::small();
        let x = self.place(Control::Toggle).center().x + size::VIDEO_ICON_SIZE / 2.0 + size::VIDEO_CONTROLS_GAP;
        let room = self.place(Control::Mute).center().x - size::VIDEO_ICON_SIZE / 2.0 - size::VIDEO_CONTROLS_GAP - x;
        if room > 0.0 {
            let time = format!("{} / {}", clock(position), clock(state.duration));
            let mut line = Line::default();
            let layout = line.layout(ctx, &time, room, style);
            let y = self.place(Control::Toggle).center().y - style.line_height / 2.0;
            render_text(painter, Affine::translate((x, y)), layout, &[tm.video_controls_text.into()], true);
        }
        if let Some((x, at)) = self.tip(state, session) {
            self.paint_tip(ctx, painter, &clock(at), x);
        }
    }

    fn paint_flash(&self, painter: &mut Painter<'_>, session: &Session) {
        let Some((playing, progress)) = session.flash() else { return };
        let tm = theme::current();
        let (fade, grow) = ((1.0 - progress * progress) as f32, 1.0 + (number::VIDEO_FLASH_SCALE - 1.0) * bezier(EASE_OUT, progress));
        let (center, size) = (self.frame.center(), size::VIDEO_FLASH_SIZE * grow);
        painter.fill(Circle::new(center, size / 2.0), tm.video_controls_bg.multiply_alpha(fade)).draw();
        let icon = if playing { icons::PLAY } else { icons::PAUSE };
        paint_glyph(painter, Rect::from_center_size(center, (size, size)), icon, None, tm.video_controls_icon.multiply_alpha(fade), size::VIDEO_FLASH_ICON_SIZE * grow, number::VIDEO_ICON_STROKE);
    }

    pub(super) fn tip(&self, state: &State, session: &Session) -> Option<(f64, f64)> {
        if state.duration <= 0.0 {
            return None;
        }
        let track = self.track();
        let at = |fraction: f64| (track.x0 + track.width() * fraction, fraction * state.duration);
        if let Some(fraction) = session.tipped() {
            return Some(at(fraction));
        }
        let p = session.pointer.filter(|p| self.hit(*p) == Some(Control::Track))?;
        let knob = played(state.position, state.duration);
        Some(at(if (p.x - at(knob).0).abs() <= size::VIDEO_KNOB_SIZE / 2.0 { knob } else { self.fraction(p) }))
    }

    fn paint_tip(&self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>, text: &str, x: f64) {
        let tm = theme::current();
        let style = Style::small();
        let mut line = Line::default();
        let layout = line.layout(ctx, text, f64::MAX, style);
        let width = f64::from(layout.width()).ceil() + size::TOOLTIP_PADDING_X * 2.0;
        let height = style.line_height + size::TOOLTIP_PADDING_Y * 2.0;
        let (left, right) = (self.frame.x0 + size::VIDEO_CONTROLS_PADDING, self.frame.x1 - size::VIDEO_CONTROLS_PADDING - width);
        let x0 = (x - width / 2.0).min(right).max(left);
        let bottom = self.track().center().y - size::VIDEO_KNOB_SIZE;
        let bubble = Rect::new(x0, bottom - height, x0 + width, bottom);
        painter.fill(RoundedRect::from_rect(bubble, size::TOOLTIP_RADIUS), tm.tooltip_bg).draw();
        render_text(painter, Affine::translate((bubble.x0 + size::TOOLTIP_PADDING_X, bubble.y0 + size::TOOLTIP_PADDING_Y)), layout, &[tm.tooltip_text.into()], true);
    }
}
