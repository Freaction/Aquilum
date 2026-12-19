mod motion;

use std::time::Instant;

use masonry::kurbo::{Point, Vec2};

use super::scale::Scale;
use super::sweep::Sweep;
use crate::fling::{Fling, Trail};
use crate::ui::keymap::gesture::{DOUBLE_TAP, DOUBLE_TAP_SLOP, LONG_PRESS, TAP_TIMEOUT, TOUCH_RESAMPLE};

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Idle,
    Pressed(Instant, u8),
    Held,
    Scrolling,
    Done,
}

pub struct Frame {
    pub scroll: Option<(Point, Vec2)>,
    pub pinch: Option<(Point, f64)>,
}

#[derive(Default)]
pub struct Touch {
    fingers: Vec<(usize, Point)>,
    phase: Phase,
    dp: f64,
    down: Point,
    focus: Point,
    travel: Vec2,
    applied: Vec2,
    trail: Trail,
    scroll_anchor: Option<(Instant, f64, f64)>,
    scroll_moves: u32,
    scale: Scale,
    scroll: Vec2,
    zoom: f64,
    fling: Option<Fling>,
    tap: Option<(Instant, Point, u8)>,
    settled: bool,
    sweep: Sweep,
}

impl Touch {
    pub fn down(&mut self, finger: usize, position: Point, at: Instant, dp: f64) {
        self.fingers.retain(|&(id, _)| id != finger);
        self.fingers.push((finger, position));
        self.sweep = Sweep::Off;
        if self.fingers.len() > 1 {
            if self.phase != Phase::Scrolling {
                self.applied = self.travel;
            }
            self.phase = Phase::Scrolling;
        } else {
            self.dp = dp;
            self.down = position;
            self.travel = Vec2::ZERO;
            self.applied = Vec2::ZERO;
            self.trail.clear();
            self.scroll_anchor = None;
            self.scroll_moves = 0;
            self.settled = false;
            let repeated = self.tap.take().filter(|&(up, from, _)| at.saturating_duration_since(up) <= DOUBLE_TAP && (position - from).hypot() < DOUBLE_TAP_SLOP * dp);
            self.phase = match (self.fling.take(), repeated) {
                (Some(_), _) => {
                    self.sweep = Sweep::Waiting(at);
                    Phase::Scrolling
                }
                (None, Some((_, _, count))) => Phase::Pressed(at, count.saturating_add(1)),
                (None, None) => Phase::Pressed(at, 1),
            };
        }
        self.regroup();
    }

    pub fn moved(&mut self, finger: usize, position: Point, at: Instant) {
        let Some(slot) = self.fingers.iter_mut().find(|(id, _)| *id == finger) else { return };
        slot.1 = position;
        let focus = self.centroid();
        let step = focus - std::mem::replace(&mut self.focus, focus);
        self.travel += step;
        match self.phase {
            Phase::Pressed(pressed, _) => {
                if self.slipped(pressed) {
                    self.phase = Phase::Scrolling;
                    self.begin_scroll(at);
                }
            }
            Phase::Scrolling => {
                if let Sweep::Waiting(pressed) = self.sweep {
                    self.slipped(pressed);
                }
                self.follow(at);
                if self.scroll_anchor.is_none() {
                    self.begin_scroll(at);
                } else {
                    self.scroll_moves = self.scroll_moves.saturating_add(1);
                    self.trail.push(at, self.travel.x, self.travel.y);
                }
                self.zoom += self.scale.moved(self.span(), self.dp);
            }
            Phase::Idle | Phase::Held | Phase::Done => {}
        }
    }

    pub fn up(&mut self, finger: usize, position: Point, at: Instant) -> Option<(Point, u8)> {
        if self.fingers.iter().any(|&(id, previous)| id == finger && previous != position) {
            self.moved(finger, position, at);
        }
        if !self.lift(finger) || !self.fingers.is_empty() {
            return None;
        }
        match std::mem::take(&mut self.phase) {
            Phase::Pressed(_, count) => {
                self.tap = Some((at, self.down, count));
                Some((self.down, count))
            }
            Phase::Scrolling if self.sweep != Sweep::Off => None,
            Phase::Scrolling => {
                self.scroll += self.travel - std::mem::replace(&mut self.applied, self.travel);
                self.fling = self.release(at);
                None
            }
            Phase::Idle | Phase::Held | Phase::Done => None,
        }
    }

    pub fn pressed(&self) -> bool {
        matches!(self.phase, Phase::Pressed(..))
    }

    pub fn hold(&mut self) {
        self.phase = Phase::Held;
    }

    pub fn held(&self) -> bool {
        self.phase == Phase::Held
    }

    pub fn cancel(&mut self, finger: usize) {
        if self.lift(finger) {
            self.phase = if self.fingers.is_empty() { Phase::Idle } else { Phase::Done };
        }
    }

    pub fn settle(&mut self, now: Instant) -> Option<Point> {
        let due = matches!(self.phase, Phase::Pressed(at, _) if !self.settled && now >= at + TAP_TIMEOUT);
        self.settled |= due;
        due.then_some(self.down)
    }

    pub fn long_press(&mut self, now: Instant) -> Option<Point> {
        matches!(self.phase, Phase::Pressed(at, _) if now >= at + LONG_PRESS).then(|| {
            self.phase = Phase::Done;
            self.down
        })
    }

    pub fn deadline(&self) -> Option<Instant> {
        match self.phase {
            Phase::Pressed(at, _) => Some(at + if self.settled { LONG_PRESS } else { TAP_TIMEOUT }),
            _ => None,
        }
    }

    pub fn active(&self, now: Instant) -> bool {
        self.fling.is_some() || self.scroll != Vec2::ZERO || self.zoom != 0.0 || self.phase == Phase::Scrolling && self.trail.fresh(now)
    }

    pub fn frame(&mut self, at: Instant) -> Frame {
        let mut scroll = std::mem::take(&mut self.scroll);
        if let Some((x, y)) = self.trail.at(at - TOUCH_RESAMPLE).filter(|_| self.phase == Phase::Scrolling && self.sweep == Sweep::Off) {
            scroll += Vec2::new(x, y) - std::mem::replace(&mut self.applied, Vec2::new(x, y));
        }
        if let Some(step) = self.fling.as_mut().map(|fling| fling.advance(at)) {
            match step {
                Some((x, y)) => scroll += Vec2::new(x, y),
                None => self.fling = None,
            }
        }
        let zoom = std::mem::take(&mut self.zoom);
        Frame { scroll: (scroll != Vec2::ZERO).then_some((self.down, scroll)), pinch: (zoom != 0.0).then_some((self.focus, zoom.exp_m1())) }
    }

    fn lift(&mut self, finger: usize) -> bool {
        let count = self.fingers.len();
        self.fingers.retain(|&(id, _)| id != finger);
        let lifted = self.fingers.len() < count;
        if lifted && !self.fingers.is_empty() {
            self.regroup();
        }
        lifted
    }
}
