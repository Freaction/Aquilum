use std::sync::mpsc::{Receiver, TryRecvError};

use super::State;

const KEEP_EVERY: f64 = 30.0;
const KEYFRAME: f64 = 10.0;
const FINISHED: f64 = 2.0;

enum Phase {
    Asking(Receiver<f64>),
    Seeking { at: f64, sought: bool },
    Free,
}

pub(super) struct Progress {
    phase: Phase,
    kept: f64,
}

impl Progress {
    pub(super) fn new(start: Receiver<f64>) -> Progress {
        Progress { phase: Phase::Asking(start), kept: 0.0 }
    }

    pub(super) fn seek(&mut self, state: &State) -> Option<f64> {
        if let Phase::Asking(start) = &self.phase {
            match start.try_recv() {
                Ok(at) => {
                    self.kept = at;
                    self.phase = if at > 0.0 { Phase::Seeking { at, sought: false } } else { Phase::Free };
                }
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => {
                    self.kept = state.position;
                    self.phase = Phase::Free;
                }
            }
        }
        let Phase::Seeking { at, sought } = &mut self.phase else { return None };
        if state.duration <= 0.0 {
            return None;
        }
        if *at >= state.duration - FINISHED {
            self.phase = Phase::Free;
        } else if !*sought {
            *sought = true;
            return Some(*at / state.duration);
        } else if state.position >= (*at - KEYFRAME).min(KEEP_EVERY) {
            self.phase = Phase::Free;
        }
        None
    }

    pub(super) fn moved_by_hand(&mut self) {
        self.phase = Phase::Free;
    }

    pub(super) fn due(&mut self, state: &State) -> Option<f64> {
        self.moved_past(state, if state.playing { KEEP_EVERY } else { super::MOVED })
    }

    pub(super) fn last(&mut self, state: &State) -> Option<f64> {
        self.moved_past(state, super::MOVED)
    }

    fn moved_past(&mut self, state: &State, step: f64) -> Option<f64> {
        let free = matches!(self.phase, Phase::Free);
        (free && (state.position - self.kept).abs() >= step).then(|| {
            self.kept = state.position;
            state.position
        })
    }
}

#[cfg(test)]
#[path = "progress_tests.rs"]
mod tests;
