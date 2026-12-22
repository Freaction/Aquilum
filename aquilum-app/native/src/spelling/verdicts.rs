use std::collections::HashMap;

use super::engines::Answer;

pub(super) const KEPT: usize = 20_000;
const AT_ONCE: usize = 32;

#[derive(Default)]
pub(super) struct Verdict {
    wrong: Option<Vec<String>>,
    judged: Option<u64>,
    asked: bool,
}

#[derive(Default)]
pub(super) struct Verdicts {
    pub(super) words: HashMap<String, Verdict>,
    pub(super) asked: Vec<String>,
    pub(super) running: bool,
    epoch: u64,
}

impl Verdicts {
    pub(super) fn ask(&mut self, word: &str) -> (bool, bool) {
        if let Some(verdict) = self.words.get_mut(word) {
            if verdict.asked || verdict.judged == Some(self.epoch) {
                return (verdict.wrong.is_some(), false);
            }
            verdict.asked = true;
            self.asked.push(word.to_owned());
            return (verdict.wrong.is_some(), !std::mem::replace(&mut self.running, true));
        }
        if self.words.len() >= KEPT {
            self.words.clear();
            self.asked.clear();
        }
        self.words.insert(word.to_owned(), Verdict { asked: true, ..Verdict::default() });
        self.asked.push(word.to_owned());
        (false, !std::mem::replace(&mut self.running, true))
    }

    pub(super) fn take(&mut self) -> Option<(u64, Vec<String>)> {
        let taken = self.asked.split_off(self.asked.len().saturating_sub(AT_ONCE));
        self.running = !taken.is_empty();
        self.running.then_some((self.epoch, taken))
    }

    pub(super) fn settle(&mut self, epoch: u64, judged: impl Iterator<Item = (String, Answer)>) -> bool {
        let mut changed = epoch != self.epoch;
        for (word, answer) in judged {
            let verdict = self.words.entry(word).or_default();
            verdict.asked = false;
            let wrong = match answer {
                Answer::Known => None,
                Answer::Wrong(fixes) => Some(fixes),
                Answer::Unsure => continue,
            };
            changed |= verdict.wrong.is_some() != wrong.is_some();
            (verdict.wrong, verdict.judged) = (wrong, Some(epoch));
        }
        changed
    }

    pub(super) fn fixes(&self, word: &str) -> &[String] {
        self.words.get(word).and_then(|verdict| verdict.wrong.as_deref()).unwrap_or_default()
    }

    pub(super) fn keep(&mut self, word: &str, fixes: &[String]) {
        if let Some(wrong) = self.words.get_mut(word).and_then(|verdict| verdict.wrong.as_mut()) {
            *wrong = fixes.to_vec();
        }
    }

    pub(super) fn skip(&mut self) {
        for word in self.asked.drain(..) {
            if let Some(verdict) = self.words.get_mut(&word) {
                verdict.asked = false;
            }
        }
    }

    pub(super) fn stale(&mut self) {
        self.epoch += 1;
    }
}
