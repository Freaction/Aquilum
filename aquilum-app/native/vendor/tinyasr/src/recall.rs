use alloc::string::String;
use alloc::vec::Vec;

use crate::merge::{Pick, Rule, dressed, merge};
use crate::text::{W, norm};

const RULE: Rule = Rule { alike: 0.3, letters: 3 };

pub fn recall(open: &[W], heard: &[W], from: f64) -> Vec<W> {
    let picks = merge(&texts(open), &texts(heard), RULE);
    let mut words: Vec<W> = Vec::with_capacity(picks.len());
    for (at, pick) in picks.iter().enumerate() {
        words.push(match *pick {
            Pick::Said(theirs) => open[theirs].clone(),
            Pick::Instead(ours, theirs) => W { w: dressed(&heard[ours].w, &open[theirs].w), t: open[theirs].t, te: open[theirs].te, ..heard[ours].clone() },
            Pick::Heard(ours) => {
                let start = words.last().map_or(from, |word| word.te);
                let next = picks[at..].iter().find_map(|pick| match *pick {
                    Pick::Said(theirs) | Pick::Instead(_, theirs) => Some(open[theirs].t),
                    Pick::Heard(_) => None,
                });
                let end = next.unwrap_or(heard[ours].te).max(start);
                W { t: heard[ours].t.clamp(start, end), te: heard[ours].te.clamp(start, end), ..heard[ours].clone() }
            }
        });
    }
    words
}

pub fn repeated(words: &[W], last: &[String], end: f64) -> usize {
    let (mut count, mut place) = (0, 0);
    while count < words.len() && words[count].t < end + 0.8 {
        let word = norm(&words[count].w);
        let Some(at) = last[place.min(last.len())..].iter().position(|w| {
            *w == word || (!w.is_empty() && word.chars().count() >= 2 && (w.starts_with(&word) || word.starts_with(w.as_str())))
        }) else {
            break;
        };
        place += at + 1;
        count += 1;
    }
    count
}

fn texts(words: &[W]) -> Vec<&str> {
    words.iter().map(|word| word.w.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str, from: f64) -> Vec<W> {
        text.split_whitespace().enumerate().map(|(at, w)| W { w: w.into(), t: from + at as f64, te: from + at as f64 + 0.5, tw: 0.0, lp: 0.0, ts: Vec::new(), join: false }).collect()
    }

    #[test]
    fn words_shown_at_once_survive_the_second_pass() {
        let cases = [
            ("Стоит дорого.", "До 20 долларов в час. стоит дорого", "До 20 долларов в час. Стоит дорого."),
            ("То же самое делается.", "То же самое в AI Assistant делается", "То же самое в AI Assistant делается."),
            ("С интеграцией в Рейкасте. Ну,", "с интеграцией в Raycast ну", "С интеграцией в Raycast. Ну,"),
            ("Можно сделать в клауде.", "можно сделать в Cloud", "Можно сделать в Cloud."),
            ("Плагин «Гитхаб» нужен.", "плагин GitHub нужен", "Плагин «GitHub» нужен."),
            ("Игра про вышла.", "игра про WWL2 вышла", "Игра про WWL2 вышла."),
            ("Одна модель.", "одна модель", "Одна модель."),
            ("Одна модель.", "", "Одна модель."),
            ("Смотрю обзор методов.", "смотрю Absorb методов", "Смотрю обзор методов."),
            ("Там есть kernel модуль.", "там есть Moder модуль", "Там есть kernel модуль."),
            ("Вчера GitHub упал.", "вчера гитхаб упал", "Вчера GitHub упал."),
            ("Потом собака ушла.", "потом ну собака ушла", "Потом собака ушла."),
        ];
        for (open, heard, expected) in cases {
            let words = recall(&said(open, 1.0), &said(heard, 1.0), 1.0);
            assert_eq!(texts(&words).join(" "), expected, "{open:?} {heard:?}");
            assert!(words.iter().all(|word| word.t <= word.te && word.t >= 1.0), "{expected}");
            assert!(words.windows(2).all(|pair| pair[0].t <= pair[1].t), "{expected}: {:?}", words.iter().map(|word| (word.t, word.te)).collect::<Vec<_>>());
        }
    }

    #[test]
    fn the_end_of_the_previous_sentence_is_not_shown_twice() {
        let last = ["мы".into(), "думаешь".into()];
        for (words, count) in [("думаешь потом", 1), ("дума потом", 1), ("мы думаешь потом", 2), ("потом думаешь", 0), ("", 0)] {
            assert_eq!(repeated(&said(words, 1.0), &last, 2.5), count, "{words}");
        }
        assert_eq!(repeated(&said("думаешь", 4.0), &last, 2.5), 0);
    }
}
