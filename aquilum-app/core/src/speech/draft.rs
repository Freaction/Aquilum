use super::catalog::{Model, DRAFT, VAD};
use flate2::read::GzDecoder;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tinyasr::{Event, Files, Models, Options, Session, Word, SAMPLE_RATE};

pub(super) struct Draft {
    session: Session<'static>,
    models: Arc<Models>,
    language: &'static str,
    open: Vec<Word>,
    fed: usize,
}

impl Draft {
    pub(super) fn open(root: &Path, english: bool) -> Option<Draft> {
        Some(Draft::new(Arc::new(load(root)?), if english { "en" } else { "ru" }))
    }

    fn new(models: Arc<Models>, language: &'static str) -> Draft {
        let shared: &'static Models = unsafe { &*Arc::as_ptr(&models) };
        Draft { session: Session::new(shared, &[language], Options::default()), models, language, open: Vec::new(), fed: 0 }
    }

    pub(super) fn fork(&self) -> Draft {
        Draft::new(Arc::clone(&self.models), self.language)
    }

    pub(super) fn accept(&mut self, samples: &[f32], behind: bool) -> (bool, Vec<(String, usize)>) {
        self.fed += samples.len();
        self.session.set_behind(behind || lean());
        let events = self.session.push(samples);
        self.take(events)
    }

    pub(super) fn finish(&mut self) -> Vec<(String, usize)> {
        let events = self.session.finish();
        let mut phrases = self.take(events).1;
        if let Some(last) = phrases.last_mut() { last.1 = self.fed; }
        phrases
    }

    pub(super) fn restart(&mut self) {
        *self = Draft::new(Arc::clone(&self.models), self.language);
    }

    pub(super) fn idle(&self) -> bool {
        self.open.is_empty() && !self.session.speaking()
    }

    pub(super) fn text(&self) -> String {
        joined(&self.open)
    }

    fn take(&mut self, events: Vec<Event>) -> (bool, Vec<(String, usize)>) {
        let (mut changed, mut phrases) = (false, Vec::new());
        for event in events {
            match event {
                Event::Commit(words) => phrases.push(words),
                Event::Partial { open, tail } => (self.open, changed) = (open.into_iter().chain(tail).collect(), true),
                _ => {}
            }
        }
        (changed || !phrases.is_empty(), cuts(&phrases, &self.open, self.fed))
    }
}

fn cuts(phrases: &[Vec<Word>], open: &[Word], fed: usize) -> Vec<(String, usize)> {
    let starts = phrases.iter().skip(1).map(Vec::as_slice).chain([open]).map(|words| words.first().map_or(fed, |word| sample(word.start)));
    phrases.iter().zip(starts).map(|(words, next)| {
        let end = words.last().map_or(0, |word| sample(word.end)).min(fed);
        (joined(words), end + (next.clamp(end, fed) - end) / 2)
    }).collect()
}

fn load(root: &Path) -> Option<Models> {
    let path = |model: &Model| -> PathBuf { root.join(model.folder).join(model.files[0].name) };
    let mut asr = Vec::new();
    GzDecoder::new(File::open(path(&DRAFT)).ok()?).read_to_end(&mut asr).ok()?;
    Models::load(Files { asr: &asr, vad: &std::fs::read(path(&VAD)).ok()? }).ok()
}

fn lean() -> bool {
    #[cfg(target_arch = "x86_64")]
    return !std::arch::is_x86_feature_detected!("avx");
    #[cfg(target_arch = "aarch64")]
    return !std::arch::is_aarch64_feature_detected!("dotprod");
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    true
}

fn sample(seconds: f32) -> usize {
    (seconds.max(0.0) * SAMPLE_RATE as f32) as usize
}

fn joined(words: &[Word]) -> String {
    let mut text = String::new();
    for word in words {
        if !text.is_empty() && !word.join { text.push(' '); }
        text.push_str(word.text.trim());
    }
    text
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
