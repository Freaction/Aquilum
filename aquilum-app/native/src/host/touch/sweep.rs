use std::time::Instant;

use masonry::kurbo::Vec2;

use crate::ui::keymap::gesture::{SWIPE_DISTANCE, SWIPE_SLOPE, SWIPE_TIME};

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Sweep {
    #[default]
    Off,
    Waiting(Instant),
    Asking(Instant),
    Free(Instant),
    Done(bool),
}

fn level(path: Vec2) -> bool {
    path.y.abs() <= path.x.abs() * SWIPE_SLOPE
}

impl Sweep {
    pub fn begin(path: Vec2, pressed: Instant) -> Self {
        if level(path) { Sweep::Asking(pressed) } else { Sweep::Off }
    }

    pub fn answer(&mut self, taken: bool) {
        if let Sweep::Asking(pressed) = *self {
            *self = if taken { Sweep::Off } else { Sweep::Free(pressed) };
        }
    }

    pub fn follow(&mut self, path: Vec2, at: Instant, dp: f64) {
        let Sweep::Free(pressed) = *self else { return };
        if !level(path) || at.saturating_duration_since(pressed) > SWIPE_TIME {
            *self = Sweep::Off;
        } else if path.x.abs() >= SWIPE_DISTANCE * dp {
            *self = Sweep::Done(path.x > 0.0);
        }
    }
}
