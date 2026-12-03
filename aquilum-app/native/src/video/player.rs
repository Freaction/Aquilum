use std::sync::mpsc::{Receiver, channel};

use super::progress::Progress;
use super::{Engine, MOVED, State};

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
    pub(super) state: State,
    pub(super) progress: Progress,
    keep: Box<dyn Fn(f64, bool)>,
}

impl Player {
    pub(super) fn new(engine: Engine, memory: Memory) -> Player {
        Player { engine, state: State::default(), progress: Progress::new(memory.start), keep: memory.keep }
    }

    pub(super) fn tick(&mut self) -> bool {
        let fresh = self.engine.frame();
        let changed = fresh.is_some();
        if let Some(frame) = fresh {
            self.state.frame = Some(frame);
        }
        let (playing, position, duration, muted) = self.engine.status();
        let moved = (position - self.state.position).abs() > MOVED || playing != self.state.playing || muted != self.state.muted;
        self.state = State { frame: self.state.frame.take(), playing, position, duration, muted };
        if let Some(fraction) = self.progress.seek(&self.state) {
            self.engine.seek(fraction);
        }
        if let Some(at) = self.progress.due(&self.state) {
            (self.keep)(at, !playing);
        }
        changed || moved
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
