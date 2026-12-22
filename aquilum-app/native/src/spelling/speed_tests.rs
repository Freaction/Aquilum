use std::sync::atomic::AtomicUsize;
use std::time::Instant;

use super::engines::{Answer, Checker};
use super::*;

#[derive(Clone, Default)]
struct Watched {
    checked: Arc<Mutex<Vec<String>>>,
    guessed: Arc<AtomicUsize>,
    delay: Duration,
    cold: Arc<AtomicBool>,
}

impl Checker for Watched {
    fn answers(&mut self, words: &[&str]) -> Vec<Answer> {
        std::thread::sleep(self.delay);
        if self.cold.load(Ordering::Acquire) {
            return Vec::new();
        }
        lock(&self.checked).extend(words.iter().map(|&word| word.to_owned()));
        words.iter().map(|word| (!word.contains("ошибка")).into()).collect()
    }

    fn fixes(&mut self, _: &str) -> Vec<String> {
        self.guessed.fetch_add(1, Ordering::AcqRel);
        vec!["верно".into()]
    }
}

fn watched(delay: Duration) -> (tempfile::TempDir, Arc<Spelling>, Watched, Arc<AtomicUsize>) {
    let data = crate::test_dir::tempdir();
    let (checker, wakes) = (Watched { delay, ..Watched::default() }, Arc::new(AtomicUsize::new(0)));
    let woken = Arc::clone(&wakes);
    let spelling = Spelling::new(Core::open(data.path(), Arc::new(|_| {})), Arc::new(move || {
        woken.fetch_add(1, Ordering::AcqRel);
    }));
    *lock(&spelling.sources) = Some(vec![Source { name: "ru".into(), files: None, judges: vec![languages::script('я')], checker: Some(Box::new(checker.clone())) }]);
    (data, spelling, checker, wakes)
}

fn settled(spelling: &Spelling) {
    let until = Instant::now() + Duration::from_secs(10);
    while lock(&spelling.verdicts).running {
        assert!(Instant::now() < until, "проверка не закончилась");
        std::thread::yield_now();
    }
}

fn many(count: usize) -> Vec<String> {
    let letter = |at: usize| char::from_u32(0x430 + at as u32 % 32).unwrap();
    (0..count).map(|at| format!("слово{}{}{}", letter(at), letter(at / 32), letter(at / 1024))).collect()
}

#[test]
fn a_service_that_is_not_ready_is_asked_again_and_does_not_hold_other_languages() {
    let (_data, spelling, cold, wakes) = watched(Duration::ZERO);
    let ready = Watched::default();
    cold.cold.store(true, Ordering::Release);
    lock(&spelling.sources).as_mut().unwrap().push(Source { name: "en".into(), files: None, judges: vec![languages::script('a')], checker: Some(Box::new(ready.clone())) });
    let ask = |word: &str| {
        spelling.misspelled(word);
        settled(&spelling);
        spelling.misspelled(word)
    };
    assert!(!ask("ошибка") && !ask("error"));
    assert_eq!(wakes.load(Ordering::Acquire), 0, "неготовая служба разбудила окно");
    assert_eq!(lock(&ready.checked).len(), 1, "готовый язык ждёт неготовый");
    settled(&spelling);
    cold.cold.store(false, Ordering::Release);
    assert!(ask("ошибка"), "ответ неготовой службы остался навсегда");
}

#[test]
fn every_word_is_checked_once_and_fixes_wait_for_the_menu() {
    let (_data, spelling, checker, wakes) = watched(Duration::ZERO);
    let words = many(1000);
    for _ in 0..3 {
        assert!(!words.iter().any(|word| spelling.misspelled(word)));
    }
    settled(&spelling);
    assert!(!words.iter().any(|word| spelling.misspelled(word)));
    assert_eq!(lock(&checker.checked).len(), 1000, "слово проверено не один раз");
    assert_eq!(wakes.load(Ordering::Acquire), 0, "верные слова разбудили окно");
    assert!(!spelling.misspelled("ошибка"), "до ответа волны нет");
    settled(&spelling);
    assert!(spelling.misspelled("ошибка") && spelling.take_changed());
    assert_eq!((wakes.load(Ordering::Acquire), checker.guessed.load(Ordering::Acquire)), (1, 0), "замены подбирались до открытия меню");
    for _ in 0..3 {
        assert_eq!(spelling.guesses("ошибка"), ["верно"]);
    }
    assert_eq!(checker.guessed.load(Ordering::Acquire), 1, "второе меню того же слова подбирало замены заново");
}

#[test]
fn a_hung_checker_never_holds_the_window() {
    let (_data, spelling, _, _) = watched(Duration::from_millis(900));
    let started = Instant::now();
    assert!(!many(500).iter().any(|word| spelling.misspelled(word)));
    assert!(started.elapsed() < Duration::from_millis(200), "отрисовка ждала проверку: {:?}", started.elapsed());
    let started = Instant::now();
    let _ = spelling.fixes("ошибка");
    assert!(started.elapsed() < PATIENCE + Duration::from_millis(200), "меню ждало зависшую проверку: {:?}", started.elapsed());
    let started = Instant::now();
    spelling.skip();
    spelling.rest();
    assert!(started.elapsed() < Duration::from_millis(50), "уход из заметки ждал проверку: {:?}", started.elapsed());
    settled(&spelling);
}

#[test]
fn skipped_words_are_not_checked_until_they_are_seen_again() {
    let (_data, spelling, checker, _) = watched(Duration::from_millis(5));
    let words = many(2000);
    assert!(!words.iter().any(|word| spelling.misspelled(word)));
    spelling.skip();
    settled(&spelling);
    let checked = lock(&checker.checked).len();
    assert!(checked < 200, "слова закрытой заметки проверялись дальше: {checked}");
    assert!(!words.iter().any(|word| spelling.misspelled(word)));
    settled(&spelling);
    assert_eq!(lock(&checker.checked).len(), 2000, "при возврате проверяется только остаток");
}

#[test]
fn a_dictionary_changed_during_the_check_asks_again() {
    let mut verdicts = Verdicts::default();
    assert_eq!(verdicts.ask("слово"), (false, true));
    assert_eq!(verdicts.ask("слово"), (false, false));
    let (epoch, words) = verdicts.take().unwrap();
    verdicts.stale();
    assert!(verdicts.settle(epoch, words.into_iter().map(|word| (word, false.into()))), "ответ прежнего словаря не попросил новой отрисовки");
    assert_eq!(verdicts.ask("слово"), (true, false), "до нового ответа остаётся прежний");
    let (epoch, words) = verdicts.take().unwrap();
    assert_eq!(words, ["слово"]);
    assert!(verdicts.settle(epoch, words.into_iter().map(|word| (word, Answer::Known))));
    assert_eq!(verdicts.ask("слово"), (false, false));
    assert!(verdicts.take().is_none() && !verdicts.running);
}

#[test]
fn the_list_of_checked_words_has_a_limit() {
    let mut verdicts = Verdicts::default();
    for word in many(30_000) {
        verdicts.ask(&word);
        verdicts.ask(&format!("{word}ъ"));
    }
    assert!(verdicts.words.len() <= verdicts::KEPT && verdicts.asked.len() <= verdicts.words.len());
}

#[test]
fn engines_leave_memory_when_hidden_and_come_back_on_demand() {
    let (_data, spelling, _, _) = watched(Duration::ZERO);
    spelling.misspelled("ошибка");
    settled(&spelling);
    spelling.rest();
    let until = Instant::now() + Duration::from_secs(5);
    while lock(&spelling.sources).iter().flatten().any(|source| source.checker.is_some()) {
        assert!(Instant::now() < until, "движок остался в памяти");
        std::thread::yield_now();
    }
    assert!(spelling.misspelled("ошибка"), "после возвращения волны видны сразу, без новой проверки");
}
