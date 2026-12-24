use std::path::Path;
use std::time::Instant;

use masonry::kurbo::Point;

use super::Look;
use crate::ui::keymap::gesture::{VIDEO_IDLE, VIDEO_TIP};
use crate::ui::motion;
use crate::video::{self, Memory};

#[derive(Clone, Copy, Debug, Default)]
pub struct Session {
    pub pointer: Option<Point>,
    scrub: Option<f64>,
    still: Option<Instant>,
    tip: Option<(f64, Instant)>,
    flash: Option<(bool, Instant)>,
    seen: Look,
}

fn flashing(since: Instant) -> bool {
    motion::running(since.elapsed().as_secs_f64(), motion::SLOWER)
}

impl Session {
    pub fn stir(&mut self) {
        self.still = Some(Instant::now() + VIDEO_IDLE);
    }

    pub fn mute(&mut self, path: &Path) {
        video::mute(path);
        self.stir();
    }

    pub fn tick(&mut self, look: Look) -> (bool, bool, Option<Instant>) {
        let settled = self.settle();
        let flashing = self.flash.is_some();
        let moved = std::mem::replace(&mut self.seen, look) != look;
        (settled || flashing || moved, flashing, self.due())
    }

    pub fn seek(&mut self, path: &Path, fraction: f64) {
        video::seek(path, fraction);
        self.scrub = Some(fraction);
        self.stir();
    }

    pub fn scrubbed(&self) -> Option<f64> {
        self.scrub
    }

    pub fn release(&mut self) {
        if let Some(fraction) = self.scrub.take() {
            self.tip = Some((fraction, Instant::now() + VIDEO_TIP));
            self.stir();
        }
    }

    pub fn toggle(&mut self, path: &Path, memory: impl FnOnce() -> Memory) -> bool {
        let playing = video::state(path).is_some_and(|state| state.playing);
        let done = video::toggle(path, memory);
        if done {
            self.flash = Some((!playing, Instant::now()));
            self.stir();
        }
        done
    }

    pub fn shown(&self, playing: bool) -> bool {
        !playing || self.scrub.is_some() || self.still.is_some_and(|until| Instant::now() < until)
    }

    pub fn tipped(&self) -> Option<f64> {
        self.scrub.or(self.tip.filter(|(_, until)| Instant::now() < *until).map(|(fraction, _)| fraction))
    }

    pub fn flash(&self) -> Option<(bool, f64)> {
        let (playing, since) = self.flash.filter(|(_, since)| flashing(*since))?;
        Some((playing, motion::progress(since.elapsed().as_secs_f64(), motion::SLOWER)))
    }

    pub fn settle(&mut self) -> bool {
        let now = Instant::now();
        let before = (self.still.is_some(), self.tip.is_some(), self.flash.is_some());
        self.still = self.still.filter(|until| now < *until);
        self.tip = self.tip.filter(|(_, until)| now < *until);
        self.flash = self.flash.filter(|(_, since)| flashing(*since));
        before != (self.still.is_some(), self.tip.is_some(), self.flash.is_some())
    }

    pub fn due(&self) -> Option<Instant> {
        self.still.into_iter().chain(self.tip.map(|(_, until)| until)).min()
    }
}
