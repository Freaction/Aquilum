use super::{cut, onset, pause, polish, SECOND};

fn sound(parts: &[(f32, usize)]) -> Vec<f32> {
    parts.iter().flat_map(|&(level, tenths)| (0..SECOND * tenths / 10).map(move |at| level * (at as f32 * 0.07).sin())).collect()
}

#[test]
fn the_cut_lands_in_the_long_pause_and_not_in_a_shorter_quieter_gap() {
    let audio = sound(&[(0.3, 5), (0.0005, 2), (0.3, 5), (0.001, 8), (0.3, 3)]);
    assert_eq!(pause(&audio), SECOND * 12 / 10..SECOND * 2);
}

#[test]
fn of_equal_pauses_the_later_one_wins_and_steady_sound_is_one_pause() {
    let audio = sound(&[(0.3, 5), (0.0, 4), (0.3, 5), (0.0, 4), (0.3, 2)]);
    assert_eq!(pause(&audio), SECOND * 14 / 10..SECOND * 18 / 10);
    assert_eq!(pause(&[0.1; 100]), 0..100);
    assert_eq!(pause(&[]), 0..0);
}

#[test]
fn a_phrase_is_cut_in_the_pause_after_its_last_word_even_if_an_earlier_gap_is_quieter() {
    let audio = sound(&[(0.3, 10), (0.0, 3), (0.3, 6), (0.001, 7)]);
    assert_eq!(cut(&audio, Some(SECOND * 7 / 10)), Some(SECOND * 225 / 100));
}

#[test]
fn nothing_is_cut_without_a_real_pause_while_the_words_are_fresh_or_not_heard_yet() {
    let audio = sound(&[(0.001, 10), (0.3, 6), (0.001, 3), (0.3, 8)]);
    assert_eq!(cut(&audio, Some(SECOND)), None);
    assert_eq!(cut(&audio, None), None);
    let noisy = sound(&[(0.3, 5), (0.001, 3), (0.3, 9), (0.001, 2), (0.3, 11)]);
    assert_eq!(cut(&noisy, Some(SECOND * 25 / 10)), Some(SECOND * 65 / 100));
}

#[test]
fn silence_is_dropped_but_not_the_speech_the_draft_has_not_reported_yet() {
    let audio = sound(&[(0.001, 30), (0.3, 4)]);
    assert_eq!(cut(&audio, None), Some(SECOND * 235 / 100));
}

#[test]
fn sound_over_the_limit_is_cut_at_a_breath_in_its_last_seconds() {
    let audio = sound(&[(0.3, 110), (0.0, 2), (0.3, 38)]);
    assert_eq!(cut(&audio, Some(0)), Some(SECOND * 111 / 10));
    assert_eq!(pause(&audio[SECOND * 9..]), SECOND * 2..SECOND * 22 / 10);
}

#[test]
fn only_the_silence_before_speech_is_trimmed_and_with_a_margin() {
    assert_eq!(onset(&sound(&[(0.0001, 10), (0.3, 5), (0.0001, 20)])), SECOND / 2);
    assert_eq!(onset(&sound(&[(0.0001, 2), (0.3, 5)])), 0);
    assert_eq!(onset(&[0.0; 16_000]), 0);
}

#[test]
fn light_text_gets_a_capital_and_a_period() {
    assert_eq!(polish("ничьих не требуя похвал"), "Ничьих не требуя похвал.");
    assert_eq!(polish("правда?"), "Правда?");
}
