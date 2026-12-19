use std::time::{Duration, Instant};

use masonry::kurbo::{Point, Vec2};

use super::detector::Touch;
use crate::ui::keymap::gesture::TOUCH_RESAMPLE;

const START: Point = Point::new(200.0, 300.0);

struct Outcome {
    swiped: Option<bool>,
    scrolled: Vec2,
    moving: bool,
}

fn path(taken: bool, step: u64, points: &[(f64, f64)]) -> Outcome {
    drive(Touch::default(), Instant::now(), taken, step, points)
}

fn flung() -> (Touch, Instant) {
    let (mut touch, mut at) = (Touch::default(), Instant::now());
    touch.down(1, START, at, 1.0);
    for k in 1..=10 {
        at += Duration::from_millis(10);
        touch.moved(1, START + Vec2::new(0.0, -30.0 * f64::from(k)), at);
        touch.frame(at + TOUCH_RESAMPLE);
    }
    touch.up(1, START + Vec2::new(0.0, -300.0), at);
    assert!(touch.active(at + Duration::from_millis(40)), "страница не покатилась");
    (touch, at + Duration::from_millis(60))
}

fn drive(mut touch: Touch, mut at: Instant, taken: bool, step: u64, points: &[(f64, f64)]) -> Outcome {
    let (mut swiped, mut scrolled) = (None, Vec2::ZERO);
    touch.down(1, START, at, 1.0);
    for &(x, y) in points {
        at += Duration::from_millis(step);
        touch.moved(1, START + Vec2::new(x, y), at);
        if let Some((_, delta)) = touch.asks() {
            touch.answer(taken);
            scrolled += if taken { delta } else { Vec2::ZERO };
        }
        swiped = swiped.or(touch.swiped());
        scrolled += touch.frame(at + TOUCH_RESAMPLE).scroll.map_or(Vec2::ZERO, |(_, delta)| delta);
    }
    let last = points.last().unwrap();
    touch.up(1, START + Vec2::new(last.0, last.1), at);
    Outcome { swiped, scrolled, moving: touch.active(at + Duration::from_millis(40)) }
}

fn line(x: f64, y: f64) -> Vec<(f64, f64)> {
    (1..=10).map(|k| (x * f64::from(k) / 10.0, y * f64::from(k) / 10.0)).collect()
}

#[test]
fn a_clear_sideways_swipe_is_reported_once_with_its_direction_and_moves_nothing() {
    for (x, right) in [(120.0, true), (-120.0, false), (75.0, true)] {
        for y in [0.0, 20.0, -20.0] {
            let done = path(false, 10, &line(x, y));
            assert_eq!((done.swiped, done.scrolled, done.moving), (Some(right), Vec2::ZERO, false), "{x} {y}");
        }
    }
}

#[test]
fn scrolling_down_with_a_drift_never_becomes_a_swipe() {
    for (x, y) in [(60.0, 100.0), (120.0, 120.0), (100.0, 60.0), (-100.0, 300.0), (90.0, -45.0), (200.0, 100.0)] {
        let done = path(false, 10, &line(x, y));
        assert_eq!(done.swiped, None, "{x} {y}");
        assert!(done.scrolled.y.abs() > y.abs() / 2.0, "прокрутка съедена: {x} {y} {:?}", done.scrolled);
    }
    let hook: Vec<_> = line(0.0, 60.0).into_iter().chain((1..=10).map(|k| (f64::from(k) * 30.0, 60.0))).collect();
    assert_eq!(path(false, 10, &hook).swiped, None, "поворот вбок посреди прокрутки открыл панель");
}

#[test]
fn a_swipe_that_turns_down_gives_the_page_back_to_the_finger() {
    let turn: Vec<_> = line(40.0, 0.0).into_iter().chain((1..=10).map(|k| (40.0, f64::from(k) * 20.0))).collect();
    let done = path(false, 10, &turn);
    assert_eq!(done.swiped, None);
    assert!(done.scrolled.y > 150.0 && done.scrolled.x.abs() < 1e-9, "{:?}", done.scrolled);
}

#[test]
fn a_short_or_slow_move_is_not_a_swipe() {
    assert_eq!(path(false, 10, &line(60.0, 0.0)).swiped, None, "короткое движение");
    assert_eq!(path(false, 120, &line(120.0, 0.0)).swiped, None, "медленное движение");
}

#[test]
fn whatever_scrolls_sideways_under_the_finger_keeps_the_whole_gesture() {
    let done = path(true, 10, &line(150.0, 10.0));
    assert_eq!(done.swiped, None);
    assert!((135.0..=150.0).contains(&done.scrolled.x), "таблица отстала от пальца: {:?}", done.scrolled);
    assert!(done.moving, "таблица потеряла инерцию");
}

#[test]
fn a_second_finger_cancels_the_swipe() {
    let (mut touch, at) = (Touch::default(), Instant::now());
    touch.down(1, START, at, 1.0);
    touch.moved(1, START + Vec2::new(30.0, 0.0), at);
    touch.asks();
    touch.answer(false);
    touch.down(2, START + Vec2::new(0.0, 100.0), at, 1.0);
    touch.moved(1, START + Vec2::new(300.0, 0.0), at);
    assert_eq!(touch.swiped(), None);
}

#[test]
fn a_sideways_swipe_while_the_page_still_rolls_opens_the_panel() {
    for (x, y, right) in [(120.0, 0.0, true), (-120.0, 20.0, false), (90.0, -15.0, true)] {
        let (touch, at) = flung();
        let done = drive(touch, at, false, 10, &line(x, y));
        assert_eq!((done.swiped, done.scrolled, done.moving), (Some(right), Vec2::ZERO, false), "{x} {y}");
    }
}

#[test]
fn catching_a_rolling_page_and_scrolling_on_never_opens_a_panel() {
    for (x, y) in [(0.0, 200.0), (60.0, 100.0), (100.0, 60.0), (-90.0, -200.0)] {
        let (touch, at) = flung();
        let done = drive(touch, at, false, 10, &line(x, y));
        assert_eq!(done.swiped, None, "{x} {y}");
        assert!(done.scrolled.y.abs() > y.abs() / 2.0, "прокрутка съедена: {x} {y} {:?}", done.scrolled);
    }
    let (touch, at) = flung();
    let hook: Vec<_> = line(0.0, 60.0).into_iter().chain((1..=10).map(|k| (f64::from(k) * 30.0, 60.0))).collect();
    assert_eq!(drive(touch, at, false, 10, &hook).swiped, None, "поворот вбок посреди прокрутки открыл панель");
    let (touch, at) = flung();
    let done = drive(touch, at, true, 10, &line(150.0, 10.0));
    assert_eq!(done.swiped, None, "таблица отдала жест панели");
    assert!(done.scrolled.x > 100.0, "таблица не поехала: {:?}", done.scrolled);
}
