#[cfg(target_os = "android")]
#[path = "android.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod platform;
#[cfg(not(any(target_os = "windows", target_os = "android", target_os = "macos")))]
#[path = "linux.rs"]
mod platform;

mod dictionaries;
mod engines;
mod languages;
mod learned;
mod shelf;
#[cfg(test)]
mod shelf_tests;
#[cfg(test)]
mod speed_tests;
#[cfg(test)]
mod tests;
#[cfg(any(target_os = "android", test))]
mod trust;
mod verdicts;
mod words;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use aquilum_core::Core;
use aquilum_core::marks::{Mark, Marks};
use aquilum_core::spelling::Word;
use aquilum_core::threads::Work;

use crate::app::jobs::Queue;
use engines::{Source, guess, judged};
use learned::Learned;
use verdicts::Verdicts;

#[cfg(test)]
pub use dictionaries::Files;
pub use dictionaries::{EXTENSIONS, Listed};
pub use words::{listed, words};

static TURN: Queue = Queue::new("орфография", Work::Serial);

const PATIENCE: Duration = Duration::from_millis(100);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Spelling {
    core: Arc<Core>,
    wake: Arc<dyn Fn() + Send + Sync>,
    changed: AtomicBool,
    sources: Mutex<Option<Vec<Source>>>,
    learned: Mutex<Learned>,
    verdicts: Mutex<Verdicts>,
}

impl Spelling {
    pub fn new(core: Arc<Core>, wake: Arc<dyn Fn() + Send + Sync>) -> Arc<Self> {
        Arc::new(Spelling { core, wake, changed: AtomicBool::default(), sources: Mutex::default(), learned: Mutex::default(), verdicts: Mutex::default() })
    }

    pub fn words(&self) -> Vec<String> {
        let mut words: Vec<String> = lock(&self.learned).known().cloned().collect();
        words.sort_by_cached_key(|word| word.to_lowercase().replace('ё', "е"));
        words
    }

    pub fn learned(&self, word: &str) -> bool {
        lock(&self.learned).words.contains(&word.to_lowercase())
    }

    pub fn learn(&self, root: &Path, before: Vec<String>, after: Vec<String>) {
        let [before, after] = [before, after].map(BTreeSet::from_iter);
        let mut learned = lock(&self.learned);
        let decide = |word: &String| (word.clone(), Mark::now(Word { known: after.contains(word) }).after(learned.marks.get(word)));
        let fresh: Marks<Word> = before.symmetric_difference(&after).map(decide).collect();
        learned.take(fresh.clone());
        let (core, root) = (Arc::clone(&self.core), root.to_owned());
        crate::disk::run(move || {
            if let Err(error) = core.keep_marks(&root, fresh) {
                report!("свои слова не сохранены: {error}");
            }
        });
    }

    fn ask<T>(&self, question: impl FnOnce(&mut [Source]) -> T) -> T {
        let mut sources = lock(&self.sources);
        if sources.is_none() {
            self.reconcile(&mut sources);
        }
        question(sources.get_or_insert_default())
    }

    pub fn misspelled(self: &Arc<Self>, word: &str) -> bool {
        let (wrong, start) = lock(&self.verdicts).ask(word);
        if start {
            Arc::clone(self).judge();
        }
        wrong && !self.learned(word)
    }

    fn judge(self: Arc<Self>) {
        TURN.push(move || {
            let Some((epoch, words)) = lock(&self.verdicts).take() else { return };
            Arc::clone(&self).judge();
            let answers = self.ask(|sources| judged(sources, &words.iter().map(String::as_str).collect::<Vec<_>>()));
            if lock(&self.verdicts).settle(epoch, words.into_iter().zip(answers)) {
                self.touch();
            }
        });
    }

    pub fn touch(&self) {
        self.changed.store(true, Ordering::Release);
        (self.wake)();
    }

    pub fn take_changed(&self) -> bool {
        self.changed.swap(false, Ordering::AcqRel)
    }

    pub fn skip(&self) {
        lock(&self.verdicts).skip();
    }

    pub fn guessed(&self, word: &str) -> bool {
        !lock(&self.verdicts).fixes(word).is_empty()
    }

    pub fn fixes(self: &Arc<Self>, word: &str) -> Vec<String> {
        let ready = lock(&self.verdicts).fixes(word).to_vec();
        if !ready.is_empty() {
            return ready;
        }
        let (done, fixes) = channel();
        let (spelling, word) = (Arc::clone(self), word.to_owned());
        TURN.push(move || {
            let fixes = spelling.ask(|sources| guess(sources, &word));
            lock(&spelling.verdicts).keep(&word, &fixes);
            if done.send(fixes).is_err() {
                spelling.touch();
            }
        });
        fixes.recv_timeout(PATIENCE).unwrap_or_default()
    }
}
