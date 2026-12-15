use super::Echo;

fn bursts(seconds: usize, mut seed: u32) -> Vec<f32> {
    (0..seconds * 16_000).map(|at| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (seed >> 8) as f32 / (1 << 24) as f32 - 0.5;
        if at % 8_000 < 5_000 { noise * 0.5 } else { 0.0 }
    }).collect()
}

fn decibels(before: &[f32], after: &[f32]) -> f32 {
    let power = |samples: &[f32]| samples.iter().map(|sample| sample * sample).sum::<f32>().max(1e-20);
    10.0 * (power(before) / power(after)).log10()
}

#[test]
fn what_the_speakers_play_is_removed_from_the_first_seconds_and_the_voice_stays() {
    let (rate, delay) = (16_000, 2_400);
    let played = bursts(6, 5);
    let voice = bursts(6, 9);
    let heard: Vec<f32> = (0..played.len()).map(|at| at.checked_sub(delay).map_or(0.0, |at| 0.3 * played[at]) + if at >= 4 * rate { voice[at] } else { 0.0 }).collect();
    let played: Vec<f32> = played.iter().enumerate().map(|(at, &sample)| if at < 4 * rate { sample } else { 0.0 }).collect();
    let mut echo = Echo::new(0, 1);
    let mut clean: Vec<f32> = heard.chunks(1_234).zip(played.chunks(1_234)).flat_map(|(heard, played)| echo.cancel(heard, played)).collect();
    clean.extend(echo.rest());
    assert_eq!(clean.len(), heard.len());
    let removed = decibels(&heard[rate..4 * rate], &clean[rate..4 * rate]);
    assert!(removed > 25.0, "echo down by {removed:.1} dB");
    let kept = -decibels(&heard[9 * rate / 2..6 * rate], &clean[9 * rate / 2..6 * rate]);
    assert!(kept > -1.0, "voice changed by {kept:.1} dB");
}

#[test]
fn a_late_speaker_lane_holds_the_microphone_back_without_losing_it() {
    let heard = bursts(1, 3);
    let mut echo = Echo::new(0, 1);
    assert!(echo.cancel(&heard, &[]).is_empty());
    let clean = echo.cancel(&[], &vec![0.0; heard.len()]);
    assert_eq!(clean.len(), heard.len() / 160 * 160);
    assert_eq!(echo.rest().len(), heard.len() % 160);
}
