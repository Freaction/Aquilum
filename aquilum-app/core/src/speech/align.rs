use std::collections::VecDeque;

const DECIMATE: usize = 8;
const WINDOW: usize = 16_000;
const LATE: usize = 9_600;
const EARLY: usize = 3_200;
const EVERY: usize = 8_000;
const LEAD: usize = 480;
const AUDIBLE: f32 = 1e-6;
const CONFIDENT: f32 = 0.3;

pub(super) struct Align {
    heard: VecDeque<f32>,
    played: VecDeque<f32>,
    since: usize,
    lag: isize,
}

impl Align {
    pub(super) fn new() -> Align {
        Align { heard: VecDeque::new(), played: VecDeque::new(), since: 0, lag: LEAD as isize }
    }

    pub(super) fn delays(&self) -> [usize; 2] {
        let shift = self.lag - LEAD as isize;
        [usize::try_from(-shift).unwrap_or(0), usize::try_from(shift).unwrap_or(0)]
    }

    pub(super) fn observe(&mut self, heard: &[f32], played: &[f32]) {
        self.heard.extend(heard);
        self.played.extend(played);
        self.heard.drain(..self.heard.len().saturating_sub(WINDOW + EARLY));
        self.played.drain(..self.played.len().saturating_sub(WINDOW + EARLY + LATE));
        self.since += heard.len();
        if self.since >= EVERY && self.heard.len() == WINDOW + EARLY && self.played.len() == WINDOW + EARLY + LATE {
            self.since = 0;
            if let Some(lag) = estimate(&self.heard, &self.played) { self.lag = lag; }
        }
    }
}

fn decimate(samples: &VecDeque<f32>) -> Vec<f32> {
    samples.iter().copied().collect::<Vec<_>>().chunks_exact(DECIMATE).map(|chunk| chunk.iter().sum::<f32>()).collect()
}

fn estimate(heard: &VecDeque<f32>, played: &VecDeque<f32>) -> Option<isize> {
    let (heard, played) = (decimate(heard), decimate(played));
    let window = WINDOW / DECIMATE;
    let microphone = &heard[..window];
    let energy = |samples: &[f32]| samples.iter().map(|sample| sample * sample).sum::<f32>();
    let level = energy(microphone);
    if level < AUDIBLE * (window * DECIMATE * DECIMATE) as f32 { return None; }
    let late = LATE / DECIMATE;
    let early = EARLY / DECIMATE;
    let score = |lag: isize| {
        let start = (played.len() - window - early) as isize - lag;
        let start = usize::try_from(start).ok()?;
        let reference = played.get(start..start + window)?;
        let level_reference = energy(reference);
        (level_reference > 0.0).then(|| microphone.iter().zip(reference).map(|(a, b)| a * b).sum::<f32>() / (level * level_reference).sqrt())
    };
    let (lag, best) = (-(early as isize)..=late as isize).filter_map(|lag| Some((lag, score(lag)?))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    (best > CONFIDENT).then_some(lag * DECIMATE as isize)
}

#[cfg(test)]
mod tests {
    use super::{Align, LEAD};

    fn noise(length: usize, mut seed: u32) -> Vec<f32> {
        (0..length).map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32 - 0.5
        }).collect()
    }

    #[test]
    fn the_echo_delay_is_found_on_both_sides() {
        for delay in [-1_600_isize, 0, 960, 2_400, 6_400] {
            let played = noise(16_000 * 3, 5);
            let heard: Vec<f32> = (0..played.len() as isize).map(|at| played.get((at - delay).max(0) as usize).map_or(0.0, |sample| 0.3 * sample)).collect();
            let mut align = Align::new();
            for (heard, played) in heard.chunks(800).zip(played.chunks(800)) { align.observe(heard, played); }
            assert!((align.lag - delay).abs() <= 16, "delay {delay}, found {}", align.lag);
            let [microphone, reference] = align.delays();
            assert_eq!(delay - reference as isize + microphone as isize, LEAD as isize);
        }
    }
}
