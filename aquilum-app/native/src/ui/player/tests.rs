use masonry::kurbo::{Point, Rect};

use super::{Control, Controls, Session};
use crate::dates::clock;
use crate::video::State;

fn controls() -> Controls {
    Controls { frame: Rect::new(100.0, 50.0, 740.0, 410.0), radius: 8.0, full: false }
}

fn state(position: f64, duration: f64) -> State {
    State { position, duration, ..State::default() }
}

#[test]
fn time_reads_as_minutes_and_hours_only_when_needed() {
    assert_eq!(clock(0.0), "0:00");
    assert_eq!(clock(75.9), "1:15");
    assert_eq!(clock(3662.0), "1:01:02");
    assert_eq!(clock(-4.0), "0:00");
}

#[test]
fn every_control_is_hit_at_its_own_place_and_the_picture_is_not() {
    let c = controls();
    for control in [Control::Toggle, Control::Mute, Control::Full] {
        assert_eq!(c.hit(c.place(control).center()), Some(control));
    }
    let track = c.track();
    assert_eq!(c.hit(Point::new(track.center().x, track.center().y + 8.0)), Some(Control::Track));
    assert_eq!(c.hit(Point::new(track.x1 + 4.0, track.center().y)), Some(Control::Track), "конец дорожки берётся с запасом");
    assert_eq!(c.hit(Point::new(track.center().x, c.bar().y0 - 1.0)), None, "над панелью — само видео");
    assert_eq!(c.hit(Point::new(c.frame.center().x, c.place(Control::Toggle).center().y)), None, "пустое место панели");
    assert!(c.place(Control::Mute).x1 <= c.place(Control::Full).x0 + 0.5 && c.place(Control::Full).x1 <= c.frame.x1, "кнопки не наезжают друг на друга и не выходят за кадр");
}

#[test]
fn a_click_on_the_track_lands_where_it_was_made() {
    let c = controls();
    let track = c.track();
    assert_eq!(c.fraction(Point::new(track.x0 + track.width() * 0.25, track.center().y)), 0.25);
    assert_eq!(c.fraction(Point::new(track.x0 - 30.0, 0.0)), 0.0);
    assert_eq!(c.fraction(Point::new(track.x1 + 30.0, 0.0)), 1.0);
}

fn over(p: Point) -> Session {
    let mut session = Session::default();
    session.pointer = Some(p);
    session
}

#[test]
fn the_tip_shows_the_time_under_the_pointer_and_the_current_time_on_the_thumb() {
    let c = controls();
    let track = c.track();
    let y = track.center().y;
    let playing = state(30.0, 120.0);
    let x = |fraction: f64| track.x0 + track.width() * fraction;
    let (at, time) = c.tip(&playing, &over(Point::new(x(0.75), y))).unwrap();
    assert!((time - 90.0).abs() < 1e-9 && (at - x(0.75)).abs() < 1e-9);
    assert_eq!(c.tip(&playing, &over(Point::new(x(0.25) + 3.0, y))), Some((x(0.25), 30.0)), "на бегунке — время бегунка");
    assert_eq!(c.tip(&playing, &over(Point::new(track.x0 + 400.0, c.bar().y0 - 5.0))), None, "указатель не над дорожкой");
    assert_eq!(c.tip(&playing, &Session::default()), None, "без указателя и перетаскивания подсказки нет");
    assert_eq!(c.tip(&state(0.0, 0.0), &over(Point::new(x(0.25), y))), None, "длина ещё неизвестна");
}

#[test]
fn a_dragged_thumb_follows_the_finger_and_keeps_its_time_after_the_release() {
    let c = controls();
    let track = c.track();
    let playing = state(30.0, 120.0);
    let mut session = Session::default();
    assert!(!session.shown(true) && session.shown(false), "панель видна на паузе и скрыта при воспроизведении");
    session.seek(std::path::Path::new("нет.mp4"), 0.75);
    assert_eq!(session.scrubbed(), Some(0.75));
    assert_eq!(c.tip(&playing, &session), Some((track.x0 + track.width() * 0.75, 90.0)), "время пальца, а не плеера");
    assert!(session.shown(true), "при перетаскивании панель видна");
    session.release();
    assert_eq!(session.scrubbed(), None);
    assert_eq!(c.tip(&playing, &session), Some((track.x0 + track.width() * 0.75, 90.0)), "после отпускания время ещё видно");
    assert!(session.shown(true) && session.due().is_some(), "панель остаётся на время после касания");
    assert!(!session.settle(), "раньше срока ничего не гаснет");
}

#[test]
fn a_shown_thumb_moves_with_the_time_even_while_the_picture_stands_still() {
    let at = |position: f64, serial: u64, session: &Session| {
        let state = State { playing: true, serial, ..state(position, 10.0) };
        controls().look(&state, session, session.shown(true), 3.0)
    };
    let step = |session: &mut Session, position: f64, serial: u64| {
        let look = at(position, serial, session);
        session.tick(look).0
    };
    let mut session = Session::default();
    session.stir();
    step(&mut session, 1.0, 1);
    assert!(step(&mut session, 1.008, 1), "бегунок ждёт нового кадра видео");
    assert!(!step(&mut session, 1.0081, 1), "ничего не сдвинулось");
    let mut hidden = Session::default();
    step(&mut hidden, 1.0, 1);
    assert!(!step(&mut hidden, 1.008, 1), "панель скрыта, рисовать нечего");
    assert!(step(&mut hidden, 1.008, 2), "новый кадр видео");
}
