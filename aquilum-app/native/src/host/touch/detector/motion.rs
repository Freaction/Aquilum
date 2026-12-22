use std::time::Instant;

use masonry::kurbo::{Point, Vec2};

use super::{Phase, Sweep, Touch};
use crate::fling::Fling;
use crate::ui::keymap::gesture::{FLING_BURST_FRAME, FLING_MAX_VELOCITY, FLING_MIN_VELOCITY, TOUCH_SLOP};

impl Touch {
    pub fn hold(&mut self, offset: Vec2) {
        (self.phase, self.offset) = (Phase::Held, offset);
    }

    pub fn held(&self) -> bool {
        self.phase == Phase::Held
    }

    pub fn carries(&self, finger: Point) -> Option<Point> {
        self.held().then_some(finger + self.offset)
    }

    pub fn asks(&mut self) -> Option<(Point, Vec2)> {
        matches!(self.sweep, Sweep::Asking(_)).then(|| {
            let step = self.travel - std::mem::replace(&mut self.applied, self.travel);
            (self.down, Vec2::new(step.x, 0.0))
        })
    }

    pub fn answer(&mut self, taken: bool) {
        self.sweep.answer(taken);
    }

    pub fn swiped(&mut self) -> Option<bool> {
        let Sweep::Done(right) = self.sweep else { return None };
        (self.sweep, self.phase) = (Sweep::Off, Phase::Done);
        Some(right)
    }

    pub(super) fn slipped(&mut self, pressed: Instant) -> bool {
        let offset = self.focus - self.down;
        let slop = TOUCH_SLOP * self.dp;
        if offset.hypot() <= slop {
            return false;
        }
        self.applied = self.travel - offset * (1.0 - slop / offset.hypot());
        self.sweep = Sweep::begin(offset, pressed);
        true
    }

    pub(super) fn follow(&mut self, at: Instant) {
        let before = self.sweep;
        self.sweep.follow(self.travel, at, self.dp);
        if before != Sweep::Off && self.sweep == Sweep::Off {
            self.applied = self.travel;
        }
    }

    pub(super) fn begin_scroll(&mut self, at: Instant) {
        self.scroll_anchor = Some((at, self.travel.x, self.travel.y));
        self.scroll_moves = 1;
        self.trail.clear();
        self.trail.push(at, self.travel.x, self.travel.y);
    }

    pub(super) fn release(&mut self, at: Instant) -> Option<Fling> {
        let (max, min) = (FLING_MAX_VELOCITY * self.dp, FLING_MIN_VELOCITY * self.dp);
        let (vx, vy) = self.trail.velocity(at).or_else(|| self.collapsed_flick_velocity(at))?;
        let velocity = (vx.clamp(-max, max), vy.clamp(-max, max));
        (velocity.0.abs() > min || velocity.1.abs() > min).then(|| Fling::spline(at, velocity, self.dp))
    }

    pub(super) fn collapsed_flick_velocity(&self, at: Instant) -> Option<(f64, f64)> {
        if self.trail.len() != 1 || !self.trail.fresh(at) {
            return None;
        }
        let (t0, x0, y0) = self.scroll_anchor?;
        let wall = at.saturating_duration_since(t0);
        let from_moves = FLING_BURST_FRAME * self.scroll_moves.max(1);
        let dt = wall.max(from_moves).as_secs_f64();
        Some(((self.travel.x - x0) / dt, (self.travel.y - y0) / dt))
    }

    pub(super) fn regroup(&mut self) {
        self.focus = self.centroid();
        self.scale.regroup(self.span(), self.dp);
    }

    pub(super) fn centroid(&self) -> Point {
        let sum = self.fingers.iter().fold(Vec2::ZERO, |sum, &(_, p)| sum + p.to_vec2());
        (sum / self.fingers.len() as f64).to_point()
    }

    pub(super) fn span(&self) -> f64 {
        let deviation = self.fingers.iter().fold(Vec2::ZERO, |sum, &(_, p)| sum + Vec2::new((p.x - self.focus.x).abs(), (p.y - self.focus.y).abs()));
        (deviation * 2.0 / self.fingers.len() as f64).hypot()
    }
}
