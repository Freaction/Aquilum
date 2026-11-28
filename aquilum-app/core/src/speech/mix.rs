use super::engine::Resample;
use std::collections::VecDeque;
use std::time::Duration;

pub(super) const RATE: u32 = 16_000;
const LATENCY: Duration = Duration::from_millis(120);
const BACKLOG: usize = RATE as usize * 3 / 10;

pub(super) struct Lane {
    resample: Option<Resample>,
    queue: VecDeque<f32>,
    produced: u64,
}

impl Lane {
    pub(super) fn new(resample: Option<Resample>) -> Lane {
        Lane { resample, queue: VecDeque::new(), produced: 0 }
    }

    pub(super) fn retune(&mut self, resample: Option<Resample>) {
        self.resample = resample;
        self.queue.clear();
    }

    pub(super) fn push(&mut self, samples: &[f32]) {
        match &self.resample {
            Some(resample) => resample.run(samples, &mut self.queue),
            None => self.queue.extend(samples),
        }
    }

    pub(super) fn pull(&mut self, elapsed: Duration) -> Vec<f32> {
        let due = (elapsed.saturating_sub(LATENCY).as_secs_f64() * f64::from(RATE)) as u64;
        let count = due.saturating_sub(self.produced) as usize;
        self.queue.drain(..self.queue.len().saturating_sub(count + BACKLOG));
        self.take(count)
    }

    pub(super) fn rest(&mut self) -> Vec<f32> {
        self.take(self.queue.len())
    }

    fn take(&mut self, count: usize) -> Vec<f32> {
        self.produced += count as u64;
        let mut samples: Vec<f32> = self.queue.drain(..count.min(self.queue.len())).collect();
        samples.resize(count, 0.0);
        samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lane_behind_the_clock_is_padded_with_zeros() {
        let mut lane = Lane::new(None);
        lane.push(&[0.5; 800]);
        let samples = lane.pull(Duration::from_millis(220));
        assert_eq!(samples.len(), 1600);
        assert_eq!((samples[799], samples[800]), (0.5, 0.0));
        assert!(lane.pull(Duration::from_millis(220)).is_empty());
    }

    #[test]
    fn a_lane_running_ahead_of_the_clock_drops_its_oldest_samples() {
        let mut lane = Lane::new(None);
        let ramp: Vec<f32> = (0..10_000).map(|i| i as f32).collect();
        lane.push(&ramp);
        let samples = lane.pull(Duration::from_millis(220));
        assert_eq!(samples.first().copied(), Some((10_000 - 1600 - BACKLOG) as f32));
        assert_eq!(lane.rest().len(), BACKLOG);
    }
}
