const TARGET: f32 = 0.01;
const NOISE_CAP: f32 = 1e-5;
const MAX_GAIN: f32 = 31.6;
const FRAME: usize = super::mix::RATE as usize / 100;
const STEP: f32 = 1.007;
const FAST: f32 = 1.03;
const FAR: f32 = 2.0;
const FLOOR_RISE: f32 = 1.002;
const SPEECH_OVER_FLOOR: f32 = 10.0;
const SETTLE: f32 = 0.05;

pub(super) struct Gain {
    floor: f32,
    level: f32,
    gain: f32,
}

impl Gain {
    pub(super) fn new() -> Gain {
        Gain { floor: 1.0, level: TARGET, gain: 1.0 }
    }

    /// Выравнивает громкость кадрами по 10 мс: тихий микрофон или тихий собеседник поднимаются до разборчивого уровня.
    pub(super) fn level(&mut self, samples: &mut [f32]) {
        samples.chunks_mut(FRAME).for_each(|frame| self.apply(frame));
    }

    fn apply(&mut self, frame: &mut [f32]) {
        let power = frame.iter().map(|sample| sample * sample).sum::<f32>() / frame.len().max(1) as f32;
        self.floor = if power < self.floor { power.max(1e-12) } else { self.floor * FLOOR_RISE };
        if power > self.floor * SPEECH_OVER_FLOOR {
            self.level += (power - self.level) * SETTLE;
        }
        let wanted = (TARGET / self.level).sqrt().min((NOISE_CAP / self.floor).sqrt()).clamp(1.0, MAX_GAIN);
        let step = if wanted > self.gain * FAR || wanted * FAR < self.gain { FAST } else { STEP };
        self.gain = wanted.clamp(self.gain / step, self.gain * step);
        frame.iter_mut().for_each(|sample| *sample = (*sample * self.gain).clamp(-1.0, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::Gain;

    fn speech(seconds: usize, level: f32, pause: f32) -> Vec<f32> {
        let mut seed = 9_u32;
        (0..seconds * 16_000).map(|at| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 8) as f32 / (1 << 24) as f32 - 0.5;
            noise * if at % 8_000 < 5_000 { level } else { pause }
        }).collect()
    }

    fn power(samples: &[f32]) -> f32 {
        samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32
    }

    fn run(mut samples: Vec<f32>) -> Vec<f32> {
        let mut gain = Gain::new();
        gain.level(&mut samples);
        samples
    }

    #[test]
    fn a_quiet_voice_is_raised_and_a_loud_one_left_alone() {
        let quiet = run(speech(8, 0.01, 0.0001));
        let raised = power(&quiet[16_000 * 7..16_000 * 7 + 5_000]);
        assert!((0.003..0.03).contains(&raised), "quiet voice at {raised}");
        let loud = speech(4, 0.5, 0.005);
        assert_eq!(run(loud.clone()), loud);
    }

    #[test]
    fn a_noisy_room_is_not_pulled_above_the_noise_cap() {
        let out = run(speech(8, 0.01, 0.003));
        let pause = power(&out[16_000 * 7 + 5_000..16_000 * 7 + 8_000]);
        assert!(pause < 2e-5, "noise raised to {pause}");
    }
}
