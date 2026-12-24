use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use super::clock::Clock;
use super::progress::Progress;
use super::{Engine, State};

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
    clock: Clock,
    progress: Progress,
    keep: Box<dyn Fn(f64, bool)>,
    aim: Option<(f64, Instant)>,
    opened: Instant,
}

impl Player {
    pub(super) fn new(engine: Engine, memory: Memory) -> Player {
        Player { engine, state: State::default(), clock: Clock::default(), progress: Progress::new(memory.start), keep: memory.keep, aim: None, opened: Instant::now() }
    }

    pub(super) fn shown(&self) -> State {
        let position = self.aim.map_or(self.state.position, |(at, _)| at);
        State { position, ..self.state.clone() }
    }

    pub(super) fn busy(&self) -> bool {
        let measuring = self.state.duration <= 0.0 && self.opened.elapsed() < AIM_WAIT;
        self.state.playing || self.aim.is_some() || self.engine.waits() || measuring
    }

    pub(super) fn tell(&mut self, act: impl FnOnce(&mut Engine)) {
        act(&mut self.engine);
        self.ask(Instant::now());
        self.tick();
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

    fn ask(&mut self, now: Instant) {
        let (playing, position, duration, muted) = self.engine.status();
        let switched = (playing, muted, duration) != (self.state.playing, self.state.muted, self.state.duration);
        if self.aim.is_some() {
            self.clock.reset();
        }
        self.clock.read(now, playing, position);
        let landed = self.aim.take_if(|(at, since)| (position - *at).abs() < LANDED || since.elapsed() > AIM_WAIT).is_some();
        let serial = self.state.serial + u64::from(switched || landed);
        self.state = State { playing, duration, muted, serial, ..std::mem::take(&mut self.state) };
    }

    pub(super) fn tick(&mut self) -> bool {
        let (now, before) = (Instant::now(), self.state.serial);
        if let Some(frame) = self.engine.frame() {
            self.state.frame = Some(frame);
            self.state.serial += 1;
        }
        if self.aim.is_some() || self.clock.due(now) || self.clock.at(now) >= self.state.duration {
            self.ask(now);
        }
        let end = Some(self.state.duration).filter(|duration| *duration > 0.0).unwrap_or(f64::MAX);
        self.state.position = self.clock.at(now).min(end);
        if let Some(fraction) = self.progress.seek(&self.state) {
            self.aim(fraction);
        }
        if let Some(at) = self.progress.due(&self.state) {
            (self.keep)(at, !self.state.playing);
        }
        self.state.serial != before
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.clock.reset();
        self.tick();
        if let Some(at) = self.progress.last(&self.state) {
            (self.keep)(at, true);
        }
    }
}
