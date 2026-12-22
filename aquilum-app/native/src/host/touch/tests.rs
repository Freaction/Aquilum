use std::time::{Duration, Instant};

use masonry::kurbo::{Point, Vec2};

use super::detector::Touch;
use crate::ui::keymap::gesture::{LONG_PRESS, TAP_TIMEOUT, TOUCH_RESAMPLE};

const DP: f64 = 2.0;
const FRAME: Duration = Duration::from_millis(8);

fn ms(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

fn scrolled(touch: &mut Touch, at: Instant) -> Vec2 {
    touch.frame(at).scroll.map_or(Vec2::ZERO, |(_, delta)| delta)
}

fn dragged(touch: &mut Touch, at: Instant) -> Vec2 {
    scrolled(touch, at + TOUCH_RESAMPLE)
}

fn near(a: Vec2, b: Vec2) -> bool {
    (a - b).hypot() < 1e-9
}

fn tap(touch: &mut Touch, at: Instant, x: f64) -> Option<u8> {
    touch.down(1, Point::new(x, 100.0), at, DP);
    touch.up(1, Point::new(x, 100.0), at + Duration::from_millis(60)).map(|(_, count)| count)
}

fn flick(touch: &mut Touch, start: Instant, step: f64) -> Instant {
    touch.down(1, Point::new(100.0, 100.0), start, 1.0);
    for k in 1..=10 {
        touch.moved(1, Point::new(100.0, 100.0 + step * f64::from(k)), start + FRAME * k);
        dragged(touch, start + FRAME * k);
    }
    let end = start + FRAME * 10;
    assert_eq!(touch.up(1, Point::new(100.0, 100.0 + step * 10.0), end), None, "после прокрутки нет нажатия");
    end
}

#[test]
fn a_tap_clicks_where_the_finger_went_down() {
    let start = Instant::now();
    let mut touch = Touch::default();
    touch.down(1, Point::new(100.0, 100.0), start, DP);
    touch.moved(1, Point::new(104.0, 103.0), ms(start, 40));
    assert_eq!(touch.up(1, Point::new(104.0, 103.0), ms(start, 80)), Some((Point::new(100.0, 100.0), 1)));
    assert_eq!(scrolled(&mut touch, ms(start, 90)), Vec2::ZERO);
}

#[test]
fn quick_taps_in_one_place_count_up() {
    let start = Instant::now();
    let mut touch = Touch::default();
    assert_eq!(tap(&mut touch, start, 100.0), Some(1));
    assert_eq!(tap(&mut touch, ms(start, 300), 140.0), Some(2));
    assert_eq!(tap(&mut touch, ms(start, 600), 100.0), Some(3));
    assert_eq!(tap(&mut touch, ms(start, 1000), 100.0), Some(1), "пауза дольше 300 мс начинает счёт заново");
    assert_eq!(tap(&mut touch, ms(start, 1200), 400.0), Some(1), "касание дальше 100 dp начинает счёт заново");
}

#[test]
fn a_drag_past_the_slop_scrolls_with_the_finger_without_a_jump() {
    let start = Instant::now();
    let mut touch = Touch::default();
    touch.down(1, Point::new(100.0, 100.0), start, DP);
    touch.moved(1, Point::new(100.0, 110.0), ms(start, 8));
    assert_eq!(scrolled(&mut touch, ms(start, 8)), Vec2::ZERO, "в пределах 8 dp это ещё нажатие");
    touch.moved(1, Point::new(100.0, 130.0), ms(start, 16));
    let frame = touch.frame(ms(start, 16) + TOUCH_RESAMPLE);
    let (anchor, delta) = frame.scroll.expect("прокрутка");
    assert_eq!(anchor, Point::new(100.0, 100.0), "прокрутка идёт в точке касания");
    assert!(near(delta, Vec2::new(0.0, 14.0)), "первый шаг {delta:?} вместо 30 - 16");
    touch.moved(1, Point::new(100.0, 150.0), ms(start, 24));
    assert!(near(dragged(&mut touch, ms(start, 24)), Vec2::new(0.0, 20.0)));
    assert_eq!(touch.deadline(), None, "прокрутка отменяет долгое нажатие");
    assert_eq!(touch.settle(ms(start, 100)), None, "палец ушёл в прокрутку раньше, чем устоялся, — границу под ним не хватаем");
    assert_eq!(touch.up(1, Point::new(100.0, 150.0), ms(start, 100)), None);
    assert_eq!(scrolled(&mut touch, ms(start, 108)), Vec2::ZERO, "палец стоял перед отрывом — инерции нет");
    assert!(!touch.active(ms(start, 108)));
}

#[test]
fn holding_still_opens_the_context_menu_once_and_does_not_click() {
    let start = Instant::now();
    let mut touch = Touch::default();
    touch.down(1, Point::new(50.0, 60.0), start, DP);
    assert_eq!(touch.deadline(), Some(start + TAP_TIMEOUT));
    assert_eq!(touch.settle(ms(start, 99)), None);
    assert_eq!(touch.settle(ms(start, 100)), Some(Point::new(50.0, 60.0)));
    assert_eq!(touch.settle(ms(start, 150)), None, "палец устаивается один раз");
    assert_eq!(touch.deadline(), Some(start + LONG_PRESS));
    touch.moved(1, Point::new(53.0, 62.0), ms(start, 200));
    assert_eq!(touch.long_press(ms(start, 399)), None);
    assert_eq!(touch.long_press(ms(start, 400)), Some(Point::new(50.0, 60.0)));
    assert_eq!(touch.long_press(ms(start, 500)), None);
    touch.moved(1, Point::new(100.0, 160.0), ms(start, 600));
    assert_eq!(scrolled(&mut touch, ms(start, 600)), Vec2::ZERO, "после долгого нажатия палец не прокручивает");
    assert_eq!(touch.up(1, Point::new(100.0, 160.0), ms(start, 700)), None);
}

#[test]
fn a_second_finger_cancels_the_tap_and_pinches_after_the_span_slop() {
    let start = Instant::now();
    let mut touch = Touch::default();
    touch.down(1, Point::new(0.0, 0.0), start, 1.0);
    touch.down(2, Point::new(200.0, 0.0), ms(start, 10), 1.0);
    assert_eq!(touch.deadline(), None);
    touch.moved(2, Point::new(210.0, 0.0), ms(start, 20));
    assert!(touch.frame(ms(start, 20)).pinch.is_none(), "разлёт в пределах 16 dp ещё не щипок");
    touch.moved(2, Point::new(240.0, 0.0), ms(start, 30));
    touch.moved(2, Point::new(300.0, 0.0), ms(start, 40));
    let frame = touch.frame(ms(start, 40) + TOUCH_RESAMPLE);
    let (focus, delta) = frame.pinch.expect("щипок");
    assert!((delta - 0.25).abs() < 1e-9, "масштаб {delta} вместо 300/240 - 1");
    assert_eq!(focus, Point::new(150.0, 0.0));
    assert!(near(frame.scroll.expect("сдвиг центра").1, Vec2::new(45.0, 0.0)));
    assert_eq!(touch.up(2, Point::new(300.0, 0.0), ms(start, 50)), None);
    assert_eq!(touch.up(1, Point::new(0.0, 0.0), ms(start, 60)), None, "два пальца — не нажатие");
}

#[test]
fn a_flick_keeps_scrolling_at_the_speed_of_the_finger_and_stops() {
    let start = Instant::now();
    let mut touch = Touch::default();
    let end = flick(&mut touch, start, 10.0);
    let steps: Vec<f64> = (1..400).map(|k| scrolled(&mut touch, end + FRAME * k).y).take_while(|&y| y > 0.0).collect();
    assert!((steps[0] / 10.0 - 1.0).abs() < 0.05, "первый шаг инерции {} вместо 10", steps[0]);
    assert!(steps.windows(2).all(|w| w[1] <= w[0]), "инерция не замедляется плавно: {steps:?}");
    assert!(!touch.active(end + FRAME * 400), "инерция не закончилась");
}

#[test]
fn touching_a_running_fling_stops_it_without_a_click() {
    let start = Instant::now();
    let mut touch = Touch::default();
    let end = flick(&mut touch, start, 10.0);
    assert!(scrolled(&mut touch, end + FRAME).y > 0.0);
    let at = end + FRAME * 2;
    touch.down(1, Point::new(300.0, 300.0), at, 1.0);
    assert_eq!(touch.deadline(), None);
    assert_eq!(touch.up(1, Point::new(300.0, 300.0), at + FRAME), None);
    assert_eq!(scrolled(&mut touch, at + FRAME * 2), Vec2::ZERO);
}

#[test]
fn a_cancelled_touch_neither_clicks_nor_presses_long() {
    let start = Instant::now();
    let mut touch = Touch::default();
    touch.down(1, Point::new(10.0, 10.0), start, DP);
    touch.cancel(1);
    assert_eq!(touch.deadline(), None);
    assert_eq!(touch.up(1, Point::new(10.0, 10.0), ms(start, 50)), None);
}

fn quick_flick(render_every: u64, release_delay: u64) -> (Touch, Instant) {
    let start = Instant::now();
    let mut touch = Touch::default();
    touch.down(1, Point::new(100.0, 100.0), start, 1.0);
    for sample in 1..=6 {
        let time = sample * 6;
        let distance = 0.04 * (time * time) as f64;
        touch.moved(1, Point::new(100.0, 100.0 + distance), ms(start, time));
        if sample % render_every == 0 { touch.frame(ms(start, time)); }
    }
    let released = ms(start, 36 + release_delay);
    assert!(touch.up(1, Point::new(100.0, 100.0 + 0.04 * 36.0 * 36.0), released).is_none());
    scrolled(&mut touch, released);
    (touch, released)
}

#[test]
fn a_short_flick_has_inertia_even_before_the_first_rendered_frame() {
    let (mut touch, released) = quick_flick(100, 0);
    assert!(scrolled(&mut touch, ms(released, 16)).y > 10.0, "the gesture lost its velocity while no frame was drawn");
}

#[test]
fn finger_velocity_does_not_depend_on_rendering_cadence() {
    let mut steps = Vec::new();
    for every in [1, 3, 100] {
        let (mut touch, released) = quick_flick(every, 0);
        steps.push(scrolled(&mut touch, ms(released, 16)).y);
    }
    assert!(steps.iter().all(|&step| (step - steps[0]).abs() < 1e-6), "the same finger movement produced different inertia: {steps:?}");
}

#[test]
fn an_unchanged_lift_position_does_not_brake_a_fast_flick() {
    let (mut immediate, released) = quick_flick(1, 0);
    let expected = scrolled(&mut immediate, ms(released, 16));
    let (mut delayed, released) = quick_flick(1, 8);
    let actual = scrolled(&mut delayed, ms(released, 16));
    assert!(near(actual, expected), "lifting the finger inserted a false stop: {actual:?}, expected {expected:?}");
}

#[test]
fn slowing_swipes_keep_their_direction_after_release() {
    let start = Instant::now();
    for positions in [[0.0, 10.0, 18.0, 24.0, 28.0, 30.0], [0.0, 24.0, 42.0, 54.0, 60.0, 62.0]] {
        for direction in [-1.0, 1.0] {
            let mut touch = Touch::default();
            touch.down(1, Point::new(100.0, 100.0), start, 1.0);
            for (k, y) in positions.into_iter().enumerate().skip(1) {
                touch.moved(1, Point::new(100.0, 100.0 + y * direction), ms(start, k as u64 * 8));
            }
            let released = ms(start, 44);
            touch.up(1, Point::new(100.0, 100.0 + positions[5] * direction), released);
            scrolled(&mut touch, released);
            let step = scrolled(&mut touch, released + FRAME).y;
            assert!(step * direction > 0.0, "a slowing swipe {positions:?} stopped or reversed: {step}");
        }
    }
}

#[test]
fn a_gentle_swipe_from_an_event_burst_slows_down_instead_of_racing_away() {
    let start = Instant::now();
    let mut touch = Touch::default();
    touch.down(1, Point::new(100.0, 100.0), start, 1.0);
    for frame in 1..=6 {
        let base = start + Duration::from_millis(frame * 8);
        let y0 = 8.0 * frame as f64;
        for (k, y) in [y0, y0 + 2.0, y0 + 4.0, y0 + 6.0, y0 + 8.0].into_iter().enumerate() {
            touch.moved(1, Point::new(100.0, 100.0 + y), base + Duration::from_micros(k as u64 * 40));
        }
        scrolled(&mut touch, base);
    }
    let released = start + Duration::from_millis(48);
    touch.up(1, Point::new(100.0, 148.0), released);
    scrolled(&mut touch, released);
    let steps: Vec<f64> = (1..200).map(|k| scrolled(&mut touch, released + FRAME * k).y).take_while(|&y| y > 0.0).collect();
    let path: f64 = steps.iter().sum();
    assert!(steps.len() > 3, "лёгкий свайп должен дать инерцию");
    assert!(steps.windows(2).all(|w| w[1] <= w[0]), "инерция не замедляется: {steps:?}");
    assert!(path < 400.0, "пачка событий унесла на {path} px вместо короткой инерции");
    assert!(steps[0] > 3.0, "инерция слишком слабая: {}", steps[0]);
}

#[test]
fn a_fast_flick_keeps_inertia_when_frames_arrive_as_instant_bursts() {
    let start = Instant::now();
    let mut touch = Touch::default();
    touch.down(1, Point::new(100.0, 100.0), start, 1.0);
    for frame in 1..=8 {
        let base = start + Duration::from_millis(frame * 8);
        let y0 = 20.0 * frame as f64;
        for (k, y) in [y0, y0 + 5.0, y0 + 10.0, y0 + 15.0, y0 + 20.0].into_iter().enumerate() {
            touch.moved(1, Point::new(100.0, 100.0 + y), base + Duration::from_micros(k as u64 * 30));
        }
        scrolled(&mut touch, base);
    }
    let released = start + Duration::from_millis(64);
    touch.up(1, Point::new(100.0, 260.0), released);
    scrolled(&mut touch, released);
    let step = scrolled(&mut touch, released + FRAME).y;
    assert!(step > 10.0, "быстрый свайп пачками Instant потерял инерцию: {step}");
    assert!(touch.active(released + FRAME), "после отрыва инерция должна держать кадры");
}

#[test]
fn a_quick_flick_drained_in_one_instant_burst_still_flings() {
    let start = Instant::now();
    let mut touch = Touch::default();
    touch.down(1, Point::new(100.0, 100.0), start, 1.0);
    let burst = start + Duration::from_millis(2);
    for (k, y) in [24.0, 80.0, 160.0, 260.0, 380.0].into_iter().enumerate() {
        touch.moved(1, Point::new(100.0, 100.0 + y), burst + Duration::from_micros(k as u64 * 40));
    }
    let released = start + Duration::from_millis(36);
    assert!(touch.up(1, Point::new(100.0, 480.0), released).is_none());
    scrolled(&mut touch, released);
    let steps: Vec<f64> = (1..200).map(|k| scrolled(&mut touch, released + FRAME * k).y).take_while(|&y| y > 0.0).collect();
    assert!(steps.len() > 3, "быстрый свайп в одной пачке Instant потерял инерцию");
    assert!(steps[0] > 8.0, "инерция слишком слабая для быстрого свайпа: {}", steps[0]);
    assert!(steps.windows(2).all(|w| w[1] <= w[0]), "нет замедления: {steps:?}");
}

#[test]
fn a_drag_resumes_directly_after_a_gap_in_events() {
    let start = Instant::now();
    let mut touch = Touch::default();
    touch.down(1, Point::new(100.0, 100.0), start, 1.0);
    touch.moved(1, Point::new(100.0, 120.0), ms(start, 16));
    scrolled(&mut touch, ms(start, 16));
    assert_eq!(touch.settle(ms(start, 500)), None);
    assert_eq!(touch.long_press(ms(start, 500)), None);
    touch.moved(1, Point::new(100.0, 170.0), ms(start, 500));
    assert!(near(scrolled(&mut touch, ms(start, 508)), Vec2::new(0.0, 50.0)), "a gap must not stop movement under the finger");
    touch.moved(1, Point::new(100.0, 140.0), ms(start, 516));
    assert!(near(dragged(&mut touch, ms(start, 516)), Vec2::new(0.0, -30.0)), "the content must follow a direction change immediately");
}

#[test]
fn a_frame_ahead_of_its_touch_sample_keeps_the_finger_pace() {
    let start = Instant::now();
    let mut touch = Touch::default();
    let at = |k: u32| Point::new(100.0, 100.0 + 10.0 * f64::from(k));
    touch.down(1, at(0), start, 1.0);
    for k in 1..=5 {
        touch.moved(1, at(k), start + FRAME * k);
        dragged(&mut touch, start + FRAME * k);
    }
    let ahead = dragged(&mut touch, start + FRAME * 6);
    assert!(near(ahead, Vec2::new(0.0, 10.0)), "кадр раньше своего события стоит на месте: {ahead:?}");
    touch.moved(1, at(6), start + FRAME * 6);
    touch.moved(1, at(7), start + FRAME * 7);
    let next = dragged(&mut touch, start + FRAME * 7);
    assert!(near(next, Vec2::new(0.0, 10.0)), "после опоздавшего события шаг двойной: {next:?}");
    assert_eq!(touch.up(1, at(7), start + FRAME * 8), None);
    assert_eq!(scrolled(&mut touch, start + FRAME * 8).x, 0.0);
}

#[test]
fn a_held_finger_drags_instead_of_scrolling() {
    let (mut touch, start) = (Touch::default(), Instant::now());
    touch.down(1, Point::new(100.0, 100.0), start, DP);
    assert_eq!(touch.settle(ms(start, 100)), Some(Point::new(100.0, 100.0)));
    touch.hold(Vec2::ZERO);
    touch.moved(1, Point::new(100.0, 300.0), ms(start, 50));
    assert!(near(scrolled(&mut touch, ms(start, 58)), Vec2::ZERO), "удержание не прокручивает");
    assert_eq!(touch.up(1, Point::new(100.0, 300.0), ms(start, 80)), None);
    assert!(!touch.held(), "отрыв снимает удержание");
}

#[test]
fn a_border_taken_from_the_side_keeps_its_distance_to_the_finger() {
    let (mut touch, start) = (Touch::default(), Instant::now());
    touch.down(1, Point::new(100.0, 100.0), start, 1.0);
    assert_eq!(touch.carries(Point::new(100.0, 100.0)), None, "палец ещё ничего не держит");
    touch.moved(1, Point::new(112.0, 101.0), ms(start, 20));
    let (at, _) = touch.asks().expect("движение вбок спрашивает, кому оно");
    assert_eq!(at, Point::new(100.0, 100.0));
    touch.hold(Point::new(85.0, 100.0) - Point::new(112.0, 101.0));
    touch.answer(true);
    for x in [130.0, 90.0, 400.0] {
        touch.moved(1, Point::new(x, 140.0), ms(start, 40));
        assert_eq!(touch.carries(Point::new(x, 140.0)), Some(Point::new(x - 27.0, 139.0)), "{x}");
        assert_eq!((touch.asks(), touch.swiped()), (None, None), "{x}: ширина панели превратилась в жест");
        assert!(near(scrolled(&mut touch, ms(start, 60)), Vec2::ZERO), "{x}: страница поехала вместе с границей");
    }
    assert_eq!(touch.up(1, Point::new(400.0, 140.0), ms(start, 80)), None);
    assert_eq!(touch.carries(Point::new(400.0, 140.0)), None, "граница отпущена");
}
