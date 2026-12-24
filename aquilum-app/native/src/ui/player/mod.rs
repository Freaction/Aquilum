mod paint;
mod session;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::time::Instant;

use masonry::core::PaintCtx;
use masonry::kurbo::{Point, Rect, Size};

use crate::ui::tokens::size;
use crate::video::State;

pub use session::Session;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    serial: u64,
    thumb: f64,
    second: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Toggle,
    Track,
    Mute,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub frame: Rect,
    pub radius: f64,
    pub full: bool,
}

impl Controls {
    fn row(&self) -> Rect {
        Rect::new(self.frame.x0, self.frame.y1 - size::VIDEO_CONTROLS_HEIGHT, self.frame.x1, self.frame.y1)
    }

    pub fn bar(&self) -> Rect {
        Rect::new(self.frame.x0, self.row().y0 - size::VIDEO_KNOB_SIZE - size::VIDEO_CONTROLS_GAP, self.frame.x1, self.frame.y1)
    }

    pub fn track(&self) -> Rect {
        let (y, half) = (self.row().y0 - size::VIDEO_KNOB_SIZE / 2.0, size::VIDEO_TRACK_HEIGHT / 2.0);
        Rect::new(self.frame.x0 + size::VIDEO_CONTROLS_PADDING, y - half, self.frame.x1 - size::VIDEO_CONTROLS_PADDING, y + half)
    }

    fn thumb(&self, state: &State, session: &Session, scale: f64) -> (f64, f64) {
        let part = session.scrubbed().unwrap_or(if state.duration > 0.0 { (state.position / state.duration).clamp(0.0, 1.0) } else { 0.0 });
        let second = session.scrubbed().map_or(state.position, |part| part * state.duration);
        ((self.track().width() * part * scale).round() / scale, second.floor())
    }

    pub fn look(&self, state: &State, session: &Session, shown: bool, scale: f64) -> Look {
        let (thumb, second) = if shown { self.thumb(state, session, scale) } else { Default::default() };
        Look { serial: state.serial, thumb, second }
    }

    pub fn place(&self, control: Control) -> Rect {
        let icon = size::VIDEO_ICON_SIZE;
        let step = icon + size::VIDEO_CONTROLS_GAP;
        let end = self.frame.x1 - size::VIDEO_CONTROLS_PADDING;
        let x = match control {
            Control::Toggle => self.frame.x0 + size::VIDEO_CONTROLS_PADDING + icon / 2.0,
            Control::Mute => end - icon / 2.0 - step,
            Control::Full => end - icon / 2.0,
            Control::Track => return self.track(),
        };
        let y = self.row().center().y;
        Rect::new(x - step / 2.0, y - step / 2.0, x + step / 2.0, y + step / 2.0)
    }

    pub fn hit(&self, p: Point) -> Option<Control> {
        if !self.bar().contains(p) {
            return None;
        }
        let track = self.track();
        if (p.y - track.center().y).abs() <= size::VIDEO_KNOB_SIZE && p.x >= track.x0 - size::VIDEO_KNOB_SIZE && p.x <= track.x1 + size::VIDEO_KNOB_SIZE {
            return Some(Control::Track);
        }
        [Control::Toggle, Control::Mute, Control::Full].into_iter().find(|control| self.place(*control).contains(p))
    }

    pub fn fraction(&self, p: Point) -> f64 {
        let track = self.track();
        ((p.x - track.x0) / track.width().max(1.0)).clamp(0.0, 1.0)
    }
}

pub fn fit(ctx: &PaintCtx<'_>, path: &Path, size: Size) {
    let scale = ctx.scale_factor();
    if crate::video::fit(path, Some(((size.width * scale).round() as u32, (size.height * scale).round() as u32))) {
        crate::ui::timer::wake(ctx.widget_id(), Instant::now());
    }
}
