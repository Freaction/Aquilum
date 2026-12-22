use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::text::norm;

const SOUNDS: [&str; 26] = ["а", "б", "к", "д", "е", "ф", "г", "х", "и", "ж", "к", "л", "м", "н", "о", "п", "к", "р", "с", "т", "у", "в", "в", "кс", "и", "з"];
const NAMES: [&str; 26] = ["эй", "би", "си", "ди", "и", "эф", "джи", "эйч", "ай", "джей", "кей", "эл", "эм", "эн", "оу", "пи", "кью", "ар", "эс", "ти", "ю", "ви", "дабл", "икс", "уай", "зед"];
const DIGITS: [&str; 10] = ["ноль", "один", "два", "три", "четыре", "пять", "шесть", "семь", "восемь", "девять"];
const DIGRAPHS: [(&str, &str); 4] = [("sh", "ш"), ("ch", "ч"), ("ck", "к"), ("ph", "ф")];
const REPLACED: f32 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Heard(usize),
    Instead(usize, usize),
    Said(usize),
}

#[derive(Clone, Copy)]
pub struct Rule {
    pub alike: f32,
    pub letters: usize,
}

struct Word {
    key: String,
    sounds: Vec<Vec<char>>,
}

impl Word {
    fn new(text: &str) -> Word {
        let key = norm(text).replace('ё', "е");
        let mut plain = key.clone();
        for (letters, sound) in DIGRAPHS { plain = plain.replace(letters, sound); }
        let mut sounds = vec![spelled(&plain, &SOUNDS)];
        if !text.contains(|c: char| c.is_ascii_lowercase()) { sounds.push(spelled(&key, &NAMES)); }
        Word { key, sounds }
    }

    fn latin(&self) -> usize {
        self.key.chars().filter(char::is_ascii_alphabetic).count()
    }

    fn apart(&self, sound: &[char]) -> f32 {
        self.sounds.iter().map(|ours| distance(ours, sound)).fold(f32::MAX, f32::min)
    }
}

pub fn dressed(word: &str, like: &str) -> String {
    let bare = |text: &str| {
        let from = text.find(char::is_alphanumeric).unwrap_or(text.len());
        from..text.rfind(char::is_alphanumeric).map_or(from, |at| at + text[at..].chars().next().map_or(0, char::len_utf8))
    };
    let edges = bare(like);
    [&like[..edges.start], &word[bare(word)], &like[edges.end..]].concat()
}

type Pair = (Option<usize>, Option<usize>);

pub fn merge(said: &[&str], heard: &[&str], rule: Rule) -> Vec<Pick> {
    let (said, heard): (Vec<Word>, Vec<Word>) = (said.iter().map(|text| Word::new(text)).collect(), heard.iter().map(|text| Word::new(text)).collect());
    let (mut picks, mut run) = (Vec::new(), Vec::new());
    for pair in aligned(&heard, &said) {
        match pair {
            (Some(ours), Some(theirs)) if heard[ours].key == said[theirs].key => {
                settle(&mut run, &heard, &said, rule, &mut picks);
                picks.push(Pick::Said(theirs));
            }
            _ => run.push(pair),
        }
    }
    settle(&mut run, &heard, &said, rule, &mut picks);
    picks
}

fn settle(run: &mut Vec<Pair>, heard: &[Word], said: &[Word], rule: Rule, picks: &mut Vec<Pick>) {
    let written: Vec<&str> = run.iter().filter_map(|pair| pair.1).map(|at| &said[at]).filter(|word| word.latin() > 0).map(|word| word.key.as_str()).collect();
    let missing = |word: &Word| !written.iter().any(|key| key.contains(&word.key) || word.key.contains(key));
    let better = |ours: &Word, theirs: &Word| ours.latin() >= rule.letters && theirs.latin() == 0 && ours.apart(&theirs.sounds[0]) < rule.alike && missing(ours);
    let dropped = run.len() > 1 && run.iter().all(|pair| pair.1.is_none());
    let half = |at: Option<usize>, extra: usize| match at.and_then(|at| run.get(at)) {
        Some(&(Some(ours), Some(theirs))) if better(&heard[ours], &said[theirs]) => {
            let whole = [said[extra.min(theirs)].sounds[0].as_slice(), &said[extra.max(theirs)].sounds[0]].concat();
            heard[ours].apart(&whole) < heard[ours].apart(&said[theirs].sounds[0])
        }
        _ => false,
    };
    picks.extend(run.iter().enumerate().filter_map(|(at, &pair)| match pair {
        (Some(ours), Some(theirs)) if better(&heard[ours], &said[theirs]) => Some(Pick::Instead(ours, theirs)),
        (Some(ours), None) => (dropped || heard[ours].latin() > 1 && missing(&heard[ours])).then_some(Pick::Heard(ours)),
        (None, Some(theirs)) if half(Some(at + 1), theirs) || half(at.checked_sub(1), theirs) => None,
        (_, theirs) => theirs.map(Pick::Said),
    }));
    run.clear();
}

fn spelled(key: &str, letters: &[&str; 26]) -> Vec<char> {
    let mut sound = Vec::with_capacity(key.len());
    for c in key.chars() {
        match c {
            'a'..='z' => sound.extend(letters[c as usize - 'a' as usize].chars()),
            '0'..='9' => sound.extend(DIGITS[c as usize - '0' as usize].chars()),
            _ => sound.push(c),
        }
    }
    sound
}

fn aligned(heard: &[Word], said: &[Word]) -> Vec<Pair> {
    let apart: Vec<Vec<f32>> = heard.iter().map(|ours| said.iter().map(|theirs| REPLACED * ours.apart(&theirs.sounds[0])).collect()).collect();
    let mut cost = vec![vec![0.0_f32; said.len() + 1]; heard.len() + 1];
    for i in 0..=heard.len() {
        for j in 0..=said.len() {
            cost[i][j] = match (i, j) {
                (0, _) => j as f32,
                (_, 0) => i as f32,
                _ => (cost[i - 1][j - 1] + apart[i - 1][j - 1]).min(cost[i - 1][j] + 1.0).min(cost[i][j - 1] + 1.0),
            };
        }
    }
    let (mut i, mut j, mut pairs) = (heard.len(), said.len(), Vec::new());
    while i > 0 || j > 0 {
        let both = i > 0 && j > 0 && cost[i][j] == cost[i - 1][j - 1] + apart[i - 1][j - 1];
        let ours = both || j == 0 || i > 0 && cost[i][j] == cost[i - 1][j] + 1.0;
        let theirs = both || !ours;
        i -= usize::from(ours);
        j -= usize::from(theirs);
        pairs.push((ours.then_some(i), theirs.then_some(j)));
    }
    pairs.reverse();
    pairs
}

fn distance(a: &[char], b: &[char]) -> f32 {
    let vowel = |c: char| matches!(c, 'а' | 'е' | 'и' | 'о' | 'у' | 'ы' | 'э' | 'ю' | 'я' | 'й' | 'ь' | 'ъ');
    let weight = |c: char| if vowel(c) { 0.4 } else { 1.0 };
    let swap = |x: char, y: char| match (vowel(x), vowel(y)) {
        _ if x == y => 0.0,
        (true, true) => 0.2,
        (false, false) => 1.0,
        _ => 1.4,
    };
    let mut row = vec![0.0_f32];
    row.extend(b.iter().scan(0.0, |sum, &c| { *sum += weight(c); Some(*sum) }));
    let whole = row[b.len()];
    for &x in a {
        let mut corner = row[0];
        row[0] += weight(x);
        for (j, &y) in b.iter().enumerate() {
            let next = (row[j + 1] + weight(x)).min(row[j] + weight(y)).min(corner + swap(x, y));
            corner = core::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()] / row[0].max(whole).max(1.0)
}
