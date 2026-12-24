use std::time::{Duration, Instant};

use super::Clock;

const FRAME: Duration = Duration::from_micros(8333);

fn steps(start: f64, frames: u32, engine: impl Fn(f64) -> f64) -> (Vec<f64>, f64, u32) {
    let begun = Instant::now();
    let mut clock = Clock::default();
    let (mut shown, mut asked, mut seconds) = (Vec::new(), 0, 0.0);
    for frame in 0..frames {
        let now = begun + FRAME * frame;
        seconds = (now - begun).as_secs_f64();
        if clock.due(now) {
            asked += 1;
            clock.read(now, true, engine(start + seconds));
        }
        shown.push(clock.at(now));
    }
    (shown.windows(2).map(|pair| pair[1] - pair[0]).collect(), shown[shown.len() - 1] - engine(start + seconds), asked)
}

fn even(steps: &[f64], spread: f64) -> bool {
    let frame = FRAME.as_secs_f64();
    steps.iter().all(|step| (step - frame).abs() <= frame * spread)
}

#[test]
fn an_engine_that_counts_in_coarse_steps_still_moves_the_thumb_evenly() {
    for coarse in [0.01, 0.04, 0.1] {
        let (steps, gap, asked) = steps(3.0, 600, |at| (at / coarse).floor() * coarse);
        assert!(even(&steps, coarse * 1.1), "шаг движка {coarse}: {:?}", steps.iter().copied().fold((f64::MAX, f64::MIN), |(a, b), s| (a.min(s), b.max(s))));
        assert!(gap.abs() <= coarse, "часы ушли от движка на {gap}");
        assert!(asked <= 21, "движок спрошен {asked} раз за пять секунд");
    }
}

#[test]
fn a_late_start_is_caught_up_without_a_step_back() {
    let (steps, gap, _) = steps(0.0, 600, |at| (at - 0.2).max(0.0));
    assert!(steps.iter().all(|step| *step > 0.0), "бегунок пошёл назад");
    assert!(gap.abs() < 0.02, "отставание звука не догнали: {gap}");
}

#[test]
fn a_far_position_a_pause_and_a_reset_are_taken_exactly() {
    let begun = Instant::now();
    let after = |ms: u64| begun + Duration::from_millis(ms);
    let mut clock = Clock::default();
    assert!(clock.due(begun) && clock.at(begun) == 0.0);
    clock.read(begun, true, 1.0);
    assert!(!clock.due(after(100)) && clock.due(after(250)));
    clock.read(after(250), true, 40.0);
    assert_eq!(clock.at(after(250)), 40.0, "дальний скачок");
    clock.read(after(500), false, 40.2);
    assert_eq!(clock.at(after(900)), 40.2, "на паузе время стоит");
    clock.read(after(1000), true, 40.2);
    clock.reset();
    assert!(clock.due(after(1001)));
    clock.read(after(1010), true, 40.0);
    assert_eq!(clock.at(after(1010)), 40.0, "после перемотки берётся место движка");
}
