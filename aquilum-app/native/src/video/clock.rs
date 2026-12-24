use std::time::{Duration, Instant};

const ASK: Duration = Duration::from_millis(250);
const JUMP: f64 = 0.3;

#[derive(Default)]
pub(super) struct Clock {
    since: Option<Instant>,
    position: f64,
    rate: f64,
}

impl Clock {
    pub(super) fn at(&self, now: Instant) -> f64 {
        self.position + self.since.map_or(0.0, |since| now.saturating_duration_since(since).as_secs_f64() * self.rate)
    }

    pub(super) fn due(&self, now: Instant) -> bool {
        self.since.is_none_or(|since| now.saturating_duration_since(since) >= ASK)
    }

    pub(super) fn reset(&mut self) {
        self.since = None;
    }

    pub(super) fn read(&mut self, now: Instant, playing: bool, position: f64) {
        let shown = self.at(now);
        let gap = position - shown;
        let steady = playing && self.rate > 0.0 && self.since.is_some() && gap.abs() < JUMP;
        self.rate = if steady { 1.0 + gap } else { f64::from(u8::from(playing)) };
        self.position = if steady { shown } else { position };
        self.since = Some(now);
    }
}

#[cfg(test)]
#[path = "clock_tests.rs"]
mod tests;
