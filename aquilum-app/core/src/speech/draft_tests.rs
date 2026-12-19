use super::{cuts, joined, sample};
use tinyasr::Word;

fn word(text: &str, start: f32, end: f32) -> Word {
    Word { text: text.to_owned(), start, end, join: false }
}

#[test]
fn the_pause_after_a_phrase_lasts_to_the_next_word_or_to_the_end_of_the_heard_sound() {
    let phrase = vec![word("Привет,", 0.5, 0.9), word("мир.", 1.0, 1.5)];
    let cases: &[(&[Word], usize, std::ops::Range<usize>)] = &[
        (&[word("Дальше", 2.5, 2.9)], 48_000, 24_000..40_000),
        (&[], 40_000, 24_000..40_000),
        (&[], 24_000, 24_000..24_000),
        (&[], 30_000, 24_000..30_000),
        (&[word("Наложение", 1.2, 1.8)], 48_000, 24_000..24_000),
        (&[word("Далеко", 9.0, 9.5)], 48_000, 24_000..48_000),
        (&[word("Вплотную", 1.5, 2.0)], 48_000, 24_000..24_000),
        (&[], 0, 0..0),
        (&[], 16_000, 16_000..16_000),
    ];
    for (open, fed, pause) in cases {
        assert_eq!(cuts(&[phrase.clone()], open, *fed), [("Привет, мир.".to_owned(), pause.clone())], "{open:?} {fed}");
    }
}

#[test]
fn several_phrases_at_once_each_end_before_the_next_one() {
    let phrases = vec![vec![word("Раз.", 0.0, 0.5)], vec![word("Два.", 1.5, 2.0)], vec![word("Три.", 3.0, 3.5)]];
    let found: Vec<_> = cuts(&phrases, &[], 64_000).into_iter().map(|(_, pause)| pause).collect();
    assert_eq!(found, [8_000..24_000, 32_000..48_000, 56_000..64_000]);
    assert!(cuts(&[], &[word("Открыто", 0.0, 1.0)], 64_000).is_empty());
}

#[test]
fn words_are_spaced_unless_they_join_and_times_become_samples() {
    let mut glued = word("ки", 0.4, 0.5);
    glued.join = true;
    assert_eq!(joined(&[word("Сло", 0.0, 0.3), glued, word(" дальше ", 0.6, 0.9)]), "Слоки дальше");
    assert_eq!(joined(&[]), "");
    assert_eq!(joined(&[glued_first()]), "Начало");
    assert_eq!([sample(-1.0), sample(0.0), sample(0.5), sample(2.0)], [0, 0, 8_000, 32_000]);
}

fn glued_first() -> Word {
    Word { text: "Начало".to_owned(), start: 0.0, end: 0.4, join: true }
}
