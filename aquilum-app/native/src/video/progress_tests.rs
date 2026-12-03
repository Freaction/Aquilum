use std::sync::mpsc::{Sender, channel};

use super::*;

fn at(position: f64, duration: f64, playing: bool) -> State {
    State { frame: None, playing, position, duration, muted: false }
}

fn asking() -> (Sender<f64>, Progress) {
    let (tx, rx) = channel();
    (tx, Progress::new(rx))
}

fn from(start: f64) -> Progress {
    let (tx, progress) = asking();
    tx.send(start).unwrap();
    progress
}

#[test]
fn nothing_is_kept_until_the_saved_spot_is_known_and_reached() {
    let (tx, mut progress) = asking();
    assert_eq!(progress.seek(&at(3.0, 3600.0, true)), None, "позиция ещё читается с диска");
    assert_eq!(progress.due(&at(40.0, 3600.0, false)), None);
    assert_eq!(progress.last(&at(40.0, 3600.0, false)), None, "закрыли до ответа — ничего не пишется");
    tx.send(812.0).unwrap();
    assert_eq!(progress.seek(&at(0.0, 0.0, true)), None, "длительность ещё неизвестна");
    assert_eq!(progress.seek(&at(0.0, 3600.0, true)), Some(812.0 / 3600.0));
    for stale in [at(0.0, 3600.0, true), at(0.4, 3600.0, false)] {
        assert_eq!(progress.seek(&stale), None);
        assert_eq!(progress.due(&stale), None, "старая позиция до перемотки не пишется");
        assert_eq!(progress.last(&stale), None);
    }
    let landed = at(805.0, 3600.0, true);
    assert_eq!(progress.seek(&landed), None);
    assert_eq!(progress.due(&landed), None, "ключевой кадр чуть раньше — сдвиг меньше шага");
    assert_eq!(progress.due(&at(841.0, 3600.0, true)), None);
    assert_eq!(progress.due(&at(842.0, 3600.0, true)), Some(842.0));
    assert_eq!(progress.due(&at(850.0, 3600.0, true)), None);
    assert_eq!(progress.due(&at(850.5, 3600.0, false)), Some(850.5), "пауза пишется сразу");
    assert_eq!(progress.due(&at(850.5, 3600.0, false)), None);
    assert_eq!(progress.due(&at(853.0, 3600.0, true)), None);
    assert_eq!(progress.last(&at(853.0, 3600.0, true)), Some(853.0), "при закрытии пишется и малый сдвиг");
    assert_eq!(progress.last(&at(853.0, 3600.0, true)), None);
}

#[test]
fn a_seek_that_never_lands_gives_way_to_what_is_on_screen() {
    let mut progress = from(812.0);
    assert!(progress.seek(&at(0.0, 3600.0, true)).is_some());
    assert_eq!(progress.seek(&at(29.0, 3600.0, true)), None);
    assert_eq!(progress.due(&at(29.0, 3600.0, false)), None);
    assert_eq!(progress.seek(&at(31.0, 3600.0, true)), None);
    assert_eq!(progress.due(&at(31.0, 3600.0, false)), Some(31.0));
}

#[test]
fn seeking_by_hand_wins_over_the_saved_spot() {
    let (tx, mut progress) = asking();
    progress.moved_by_hand();
    assert!(tx.send(812.0).is_err(), "ответ больше никто не ждёт");
    assert_eq!(progress.seek(&at(30.0, 3600.0, false)), None, "ответ пришёл после ручной перемотки — не прыгаем");
    assert_eq!(progress.due(&at(30.0, 3600.0, false)), Some(30.0));
    let mut early = from(812.0);
    assert!(early.seek(&at(0.0, 3600.0, false)).is_some());
    early.moved_by_hand();
    assert_eq!(early.due(&at(30.0, 3600.0, false)), Some(30.0));
}

#[test]
fn a_finished_video_starts_over_and_a_fresh_one_needs_no_seek() {
    let mut finished = from(3599.0);
    assert_eq!(finished.seek(&at(0.0, 3600.0, true)), None);
    assert_eq!(finished.due(&at(0.2, 3600.0, true)), Some(0.2), "заново с начала — это и есть новое место");
    let mut fresh = from(0.0);
    assert_eq!(fresh.seek(&at(0.0, 3600.0, true)), None);
    assert_eq!(fresh.due(&at(29.0, 3600.0, true)), None);
    assert_eq!(fresh.due(&at(30.0, 3600.0, true)), Some(30.0));
}

#[test]
fn a_lost_answer_does_not_block_keeping() {
    let (tx, mut progress) = asking();
    drop(tx);
    assert_eq!(progress.seek(&at(5.0, 3600.0, true)), None);
    assert_eq!(progress.due(&at(5.0, 3600.0, false)), None);
    assert_eq!(progress.due(&at(9.0, 3600.0, false)), Some(9.0));
}
