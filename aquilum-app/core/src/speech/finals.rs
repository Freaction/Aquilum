use super::engine::Fine;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

enum Job {
    Terms(Vec<String>),
    Phrase(u64, usize, Vec<f32>, String),
}

pub(super) struct Finals {
    jobs: Option<Sender<Job>>,
    done: Receiver<(u64, usize, String)>,
    worker: Option<JoinHandle<()>>,
    waiting: usize,
    round: Arc<AtomicU64>,
}

impl Finals {
    pub(super) fn start(open: impl FnOnce() -> Option<Fine> + Send + 'static) -> Result<Finals, String> {
        let (jobs, inbox) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let round = Arc::new(AtomicU64::new(0));
        let current = Arc::clone(&round);
        let worker = crate::threads::background("чистовик диктовки", move || {
            let mut fine = open();
            for job in inbox {
                match job {
                    Job::Terms(terms) => if let Some(fine) = &mut fine { fine.set_terms(&terms) },
                    Job::Phrase(round, ..) if round != current.load(Ordering::Relaxed) => {}
                    Job::Phrase(round, channel, audio, draft) => {
                        let text = match &fine { Some(fine) => kept(fine.transcribe(&audio), draft), None => draft };
                        if finished.send((round, channel, text)).is_err() { return; }
                    }
                }
            }
        }).map_err(|error| error.to_string())?;
        Ok(Finals { jobs: Some(jobs), done, worker: Some(worker), waiting: 0, round })
    }

    pub(super) fn terms(&self, terms: &[String]) {
        if let Some(jobs) = &self.jobs { let _ = jobs.send(Job::Terms(terms.to_vec())); }
    }

    pub(super) fn transcribe(&mut self, channel: usize, audio: Vec<f32>, draft: String) -> bool {
        let round = self.round.load(Ordering::Relaxed);
        let sent = self.jobs.as_ref().is_some_and(|jobs| jobs.send(Job::Phrase(round, channel, audio, draft)).is_ok());
        self.waiting += usize::from(sent);
        sent
    }

    pub(super) fn ready(&mut self) -> Vec<(usize, String)> {
        let ready: Vec<_> = self.done.try_iter().filter_map(|done| self.current(done)).collect();
        self.waiting -= ready.len();
        ready
    }

    pub(super) fn rest(&mut self) -> Vec<(usize, String)> {
        let rest = self.done.iter().filter_map(|done| self.current(done)).take(self.waiting).collect();
        self.waiting = 0;
        rest
    }

    fn current(&self, (round, channel, text): (u64, usize, String)) -> Option<(usize, String)> {
        (round == self.round.load(Ordering::Relaxed)).then_some((channel, text))
    }

    pub(super) fn discard(&mut self) {
        self.round.fetch_add(1, Ordering::Relaxed);
        self.waiting = 0;
    }
}

fn kept(fine: String, draft: String) -> String {
    let words = |text: &str| text.split_whitespace().filter(|word| word.chars().any(char::is_alphanumeric)).count();
    if words(&fine) * 5 < words(&draft) * 3 { draft } else { fine }
}

impl Drop for Finals {
    fn drop(&mut self) {
        drop(self.jobs.take());
        if let Some(worker) = self.worker.take() { let _ = worker.join(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_model_still_loading_is_not_waited_for_and_one_that_fails_gives_the_drafts_back() {
        let started = Instant::now();
        let mut finals = Finals::start(|| {
            std::thread::sleep(Duration::from_millis(300));
            None
        })
        .unwrap();
        assert!(finals.transcribe(0, vec![0.0; 16], "раз".into()));
        assert!(finals.transcribe(1, vec![0.0; 16], "два".into()));
        assert!(started.elapsed() < Duration::from_millis(200));
        assert!(finals.ready().is_empty());
        assert_eq!(finals.rest(), [(0, "раз".to_owned()), (1, "два".to_owned())]);
        finals.discard();
        assert!(finals.transcribe(0, vec![0.0; 16], "три".into()));
        finals.discard();
        assert!(finals.rest().is_empty());
    }

    #[test]
    fn a_draft_stays_when_the_accurate_model_lost_much_of_it() {
        let cases = [
            ("", "Делаю pull request, потом commit и push.", false),
            ("   ", "Нет.", false),
            ("—", "Нет, подожди.", false),
            ("Почему пытаешься текст?", "Почему ты не пытаешься во втором текст?", false),
            ("Почему можно нормально распознать предложение?", "Я говорю с малыми предложениями, почему можно нормально распознать это предложение.", false),
            ("Подожди.", "Нет, подожди.", false),
            ("Что такое несёшь?", "Ты что такое несёшь?", true),
            ("Раз два три", "Раз два три четыре пять", true),
            ("Раз два", "Раз два три четыре пять", false),
            ("Проверяем диктовку.", "Проверяем диктовку.", true),
            ("Добрый день, проверяем диктовку в приложении.", "Добрый день.", true),
            ("Да.", "", true),
            ("", "", true),
            ("Короче, дедлайн в пятницу — митинг в 3 часа.", "Короче, дедлайн в пятницу, митинг, 3 часа.", true),
        ];
        for (fine, draft, accurate) in cases {
            assert_eq!(kept(fine.to_owned(), draft.to_owned()), if accurate { fine } else { draft }, "{fine:?} {draft:?}");
        }
    }
}
