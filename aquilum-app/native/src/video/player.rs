use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use super::progress::Progress;
use super::{Engine, MOVED, State};

const LANDED: f64 = 0.5;
const AIM_WAIT: Duration = Duration::from_secs(2);

pub struct Memory {
    pub start: Receiver<f64>,
    pub keep: Box<dyn Fn(f64, bool)>,
}

impl Default for Memory {
    fn default() -> Self {
        let (tx, start) = channel();
        let _ = tx.send(0.0);
        Memory { start, keep: Box::new(|_, _| {}) }
    }
}

pub(super) struct Player {
    pub(super) engine: Engine,
    state: State,
    progress: Progress,
    keep: Box<dyn Fn(f64, bool)>,
    aim: Option<(f64, Instant)>,
}

impl Player {
    pub(super) fn new(engine: Engine, memory: Memory) -> Player {
        Player { engine, state: State::default(), progress: Progress::new(memory.start), keep: memory.keep, aim: None }
    }

    pub(super) fn shown(&self) -> State {
        let position = self.aim.map_or(self.state.position, |(at, _)| at);
        State { position, ..self.state.clone() }
    }

    pub(super) fn busy(&self) -> bool {
        self.state.playing || self.aim.is_some() || self.engine.waits()
    }

    pub(super) fn seek(&mut self, fraction: f64) {
        self.progress.moved_by_hand();
        self.aim(fraction);
        self.tick();
    }

    fn aim(&mut self, fraction: f64) {
        self.engine.seek(fraction);
        self.aim = (self.state.duration > 0.0).then(|| (fraction.clamp(0.0, 1.0) * self.state.duration, Instant::now()));
    }

    pub(super) fn tick(&mut self) -> bool {
        let fresh = self.engine.frame();
        let changed = fresh.is_some();
        if let Some(frame) = fresh {
            self.state.frame = Some(frame);
        }
        let (playing, position, duration, muted) = self.engine.status();
        let moved = (position - self.state.position).abs() > MOVED || playing != self.state.playing || muted != self.state.muted;
        self.state = State { frame: self.state.frame.take(), playing, position, duration, muted, serial: self.state.serial };
        if let Some(fraction) = self.progress.seek(&self.state) {
            self.aim(fraction);
        }
        if let Some(at) = self.progress.due(&self.state) {
            (self.keep)(at, !playing);
        }
        let landed = self.aim.take_if(|(at, since)| (position - *at).abs() < LANDED || since.elapsed() > AIM_WAIT).is_some();
        let updated = changed || moved || landed;
        self.state.serial += u64::from(updated);
        updated
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.tick();
        if let Some(at) = self.progress.last(&self.state) {
            (self.keep)(at, true);
        }
    }
}
