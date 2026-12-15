use super::engine::Resample;
use std::collections::VecDeque;
use std::time::Duration;

pub(super) const RATE: u32 = 16_000;
const LATENCY: Duration = Duration::from_millis(120);
const BACKLOG: usize = RATE as usize * 3 / 10;
pub(super) const TURN: usize = RATE as usize;

pub(super) struct Lane {
    feeds: Vec<Feed>,
    produced: u64,
}

struct Feed {
    resample: Option<Resample>,
    queue: VecDeque<f32>,
}

impl Feed {
    fn new(resample: Option<Resample>) -> Feed {
        Feed { resample, queue: VecDeque::new() }
    }
}

impl Lane {
    pub(super) fn new(resamples: Vec<Option<Resample>>) -> Lane {
        Lane { feeds: resamples.into_iter().map(Feed::new).collect(), produced: 0 }
    }

    pub(super) fn retune(&mut self, feed: usize, resample: Option<Resample>) {
        if feed >= self.feeds.len() {
            self.feeds.resize_with(feed + 1, || Feed::new(None));
        }
        self.feeds[feed] = Feed::new(resample);
    }

    pub(super) fn push(&mut self, feed: usize, samples: &[f32]) {
        let Some(feed) = self.feeds.get_mut(feed) else { return };
        match &feed.resample {
            Some(resample) => resample.run(samples, &mut feed.queue),
            None => feed.queue.extend(samples),
        }
    }

    pub(super) fn pull(&mut self, elapsed: Duration, alone: bool) -> Vec<f32> {
        if let ([feed], true) = (self.feeds.as_slice(), alone) {
            return self.take(feed.queue.len().min(TURN));
        }
        let due = (elapsed.saturating_sub(LATENCY).as_secs_f64() * f64::from(RATE)) as u64;
        let count = due.saturating_sub(self.produced) as usize;
        for feed in &mut self.feeds {
            feed.queue.drain(..feed.queue.len().saturating_sub(count + BACKLOG));
        }
        self.take(count.min(TURN))
    }

    pub(super) fn rest(&mut self) -> Vec<f32> {
        let count = self.feeds.iter().map(|feed| feed.queue.len()).max().unwrap_or(0);
        self.take(count)
    }

    fn take(&mut self, count: usize) -> Vec<f32> {
        self.produced += count as u64;
        let mut samples = vec![0.0; count];
        for feed in &mut self.feeds {
            let available = count.min(feed.queue.len());
            samples.iter_mut().zip(feed.queue.drain(..available)).for_each(|(slot, sample)| *slot += sample);
        }
        samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lane_behind_the_clock_is_padded_with_zeros() {
        let mut lane = Lane::new(vec![None]);
        lane.push(0, &[0.5; 800]);
        let samples = lane.pull(Duration::from_millis(220), false);
        assert_eq!(samples.len(), 1600);
        assert_eq!((samples[799], samples[800]), (0.5, 0.0));
        assert!(lane.pull(Duration::from_millis(220), false).is_empty());
    }

    #[test]
    fn a_lane_running_ahead_of_the_clock_drops_its_oldest_samples() {
        let mut lane = Lane::new(vec![None]);
        let ramp: Vec<f32> = (0..10_000).map(|i| i as f32).collect();
        lane.push(0, &ramp);
        let samples = lane.pull(Duration::from_millis(220), false);
        assert_eq!(samples.first().copied(), Some((10_000 - 1600 - BACKLOG) as f32));
        assert_eq!(lane.rest().len(), BACKLOG);
    }

    #[test]
    fn devices_of_one_lane_are_mixed_and_a_silent_one_adds_nothing() {
        let mut lane = Lane::new(vec![None, None, None]);
        lane.push(0, &[0.25; 1600]);
        lane.push(1, &[0.5; 800]);
        let samples = lane.pull(Duration::from_millis(220), false);
        assert_eq!(samples.len(), 1600);
        assert_eq!((samples[0], samples[799], samples[800]), (0.75, 0.75, 0.25));
    }

    #[test]
    fn a_device_added_later_joins_the_mix() {
        let mut lane = Lane::new(Vec::new());
        assert_eq!(lane.pull(Duration::from_millis(220), false), vec![0.0; 1600]);
        lane.retune(2, None);
        lane.push(2, &[0.5; 1600]);
        lane.push(0, &[0.25; 1600]);
        assert_eq!(lane.pull(Duration::from_millis(320), false), vec![0.75; 1600]);
    }

    #[test]
    fn a_long_backlog_comes_out_in_turns_of_a_second_and_nothing_is_lost() {
        let ramp: Vec<f32> = (0..40_000).map(|i| i as f32).collect();
        for alone in [true, false] {
            let mut lane = Lane::new(vec![None]);
            lane.push(0, &ramp);
            let turns: Vec<Vec<f32>> = (0..4).map(|_| lane.pull(Duration::from_millis(2_620), alone)).collect();
            assert_eq!(turns.iter().map(Vec::len).collect::<Vec<_>>(), [16_000, 16_000, 8_000, 0], "{alone}");
            assert_eq!(turns.concat(), ramp, "{alone}");
        }
    }

    #[test]
    fn a_lone_device_goes_through_at_once_without_padding_or_drops() {
        let mut lane = Lane::new(vec![None]);
        lane.push(0, &[0.5; 800]);
        assert_eq!(lane.pull(Duration::ZERO, true), vec![0.5; 800]);
        assert!(lane.pull(Duration::from_secs(5), true).is_empty());
        let ramp: Vec<f32> = (0..10_000).map(|i| i as f32).collect();
        lane.push(0, &ramp);
        assert_eq!(lane.pull(Duration::from_millis(100), true), ramp);
        let mut pair = Lane::new(vec![None, None]);
        pair.push(0, &[0.5; 800]);
        assert!(pair.pull(Duration::ZERO, true).is_empty());
        assert_eq!(pair.pull(Duration::from_millis(170), true), vec![0.5; 800]);
    }
}
