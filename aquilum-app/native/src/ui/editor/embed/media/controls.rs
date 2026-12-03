use masonry::kurbo::{Point, Vec2};

use super::paint::RADIUS;
use super::{MediaHit, MediaView};
use crate::ui::player::{Control, Controls};

impl MediaView {
    pub fn controls(&self, at: Vec2) -> Controls {
        Controls { frame: self.frame + at, radius: RADIUS, full: false }
    }

    pub fn seek_fraction(&self, p: Point) -> f64 {
        self.controls(Vec2::ZERO).fraction(p)
    }

    pub(super) fn control_hit(&self, p: Point) -> Option<MediaHit> {
        Some(match self.controls(Vec2::ZERO).hit(p)? {
            Control::Toggle => MediaHit::Toggle,
            Control::Track => MediaHit::Bar,
            Control::Mute => MediaHit::Mute,
            Control::Full => MediaHit::Full,
        })
    }
}
