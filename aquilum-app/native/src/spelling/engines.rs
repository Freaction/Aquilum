use super::dictionaries::{self, Files, Listed, Opened};
use super::languages::{script, script_of};
use super::platform;

const SHOWN: usize = 5;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Answer {
    Known,
    Wrong(Vec<String>),
    Unsure,
}

impl From<bool> for Answer {
    fn from(known: bool) -> Self {
        if known { Answer::Known } else { Answer::Wrong(Vec::new()) }
    }
}

pub(super) trait Checker: Send {
    fn answers(&mut self, words: &[&str]) -> Vec<Answer>;

    fn fixes(&mut self, _word: &str) -> Vec<String> {
        Vec::new()
    }
}

pub(super) struct Source {
    pub(super) name: String,
    pub(super) files: Option<Files>,
    pub(super) judges: Vec<u32>,
    pub(super) checker: Option<Box<dyn Checker>>,
}

impl Source {
    fn checker(&mut self) -> Option<&mut Box<dyn Checker>> {
        if self.checker.is_none() {
            self.checker = load(&self.name, self.files.as_ref()).map(|(_, checker)| checker);
        }
        self.checker.as_mut()
    }

    pub(super) fn judge(&self, word: &str) -> bool {
        word.chars().next().is_some_and(|first| self.judges.contains(&script(first)))
    }

    fn offer(&self, fixes: &mut Vec<String>, more: Vec<String>) {
        for fix in more {
            if fixes.len() < SHOWN && self.judge(&fix) && !fixes.contains(&fix) {
                fixes.push(fix);
            }
        }
    }
}

fn ask(sources: &mut [Source], words: &[&str]) -> Vec<Answer> {
    let mut answers: Vec<Answer> = words.iter().map(|word| Answer::from(!sources.iter().any(|source| source.judge(word)))).collect();
    for source in sources {
        let asked: Vec<usize> = (0..words.len()).filter(|&at| answers[at] != Answer::Known && source.judge(words[at])).collect();
        if asked.is_empty() {
            continue;
        }
        let words: Vec<&str> = asked.iter().map(|&at| words[at]).collect();
        let fresh = source.checker().map(|checker| checker.answers(&words)).unwrap_or_default();
        for (at, fresh) in asked.into_iter().zip(fresh.into_iter().chain(std::iter::repeat(Answer::Unsure))) {
            match (&mut answers[at], fresh) {
                (Answer::Wrong(fixes), Answer::Wrong(more)) => source.offer(fixes, more),
                (Answer::Unsure, Answer::Wrong(_)) => {}
                (answer, fresh) => *answer = fresh,
            }
        }
    }
    answers
}

pub(super) fn judged(sources: &mut [Source], words: &[&str]) -> Vec<Answer> {
    let mut answers = ask(sources, words);
    for (word, answer) in words.iter().zip(&mut answers) {
        if matches!(answer, Answer::Wrong(_)) && word.contains('-') {
            let parts: Vec<&str> = word.split('-').filter(|part| part.chars().nth(1).is_some()).collect();
            if !ask(sources, &parts).iter().any(|part| matches!(part, Answer::Wrong(_))) {
                *answer = Answer::Known;
            }
        }
    }
    answers
}

pub(super) fn guess(sources: &mut [Source], word: &str) -> Vec<String> {
    let mut fixes = Vec::new();
    for source in sources.iter_mut().filter(|source| source.judge(word)) {
        let more = source.checker().map(|checker| checker.fixes(word)).unwrap_or_default();
        source.offer(&mut fixes, more);
    }
    fixes
}

fn load(name: &str, files: Option<&Files>) -> Option<Opened> {
    match files {
        None => Some((vec![script_of(name)], platform::open(name)?)),
        Some(files) => dictionaries::open(&files.folder, name).map_err(|error| report!("словарь {name} не открыт: {error}")).ok(),
    }
}

pub(super) fn open(listed: &Listed) -> Option<Source> {
    let (judges, checker) = load(&listed.name, listed.files.as_ref())?;
    Some(Source { name: listed.name.clone(), files: listed.files.clone(), judges, checker: Some(checker) })
}
