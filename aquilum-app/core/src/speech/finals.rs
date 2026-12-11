use super::engine::Fine;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

enum Job {
    Terms(Vec<String>),
    Phrase(u64, usize, Vec<f32>),
}

pub(super) struct Finals {
    jobs: Option<Sender<Job>>,
    done: Receiver<(u64, usize, String)>,
    opened: Receiver<()>,
    worker: Option<JoinHandle<()>>,
    waiting: usize,
    round: Arc<AtomicU64>,
}

impl Finals {
    /// Модель грузится уже в своём потоке — одновременно с черновой.
    pub(super) fn start(open: impl FnOnce() -> Option<Fine> + Send + 'static) -> Result<Finals, String> {
        let (jobs, inbox) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let (ready, opened) = mpsc::channel();
        let round = Arc::new(AtomicU64::new(0));
        let current = Arc::clone(&round);
        let worker = crate::threads::background("чистовик диктовки", move || {
            let Some(mut fine) = open() else { return };
            if ready.send(()).is_err() { return; }
            for job in inbox {
                match job {
                    Job::Terms(terms) => fine.set_terms(&terms),
                    Job::Phrase(round, _, _) if round != current.load(Ordering::Relaxed) => {}
                    Job::Phrase(round, channel, audio) => {
                        if finished.send((round, channel, fine.transcribe(&audio))).is_err() { return; }
                    }
                }
            }
        }).map_err(|error| error.to_string())?;
        Ok(Finals { jobs: Some(jobs), done, opened, worker: Some(worker), waiting: 0, round })
    }

    /// Дожидается загрузки модели; `false` — модель не открылась.
    pub(super) fn opened(&self) -> bool {
        self.opened.recv().is_ok()
    }

    pub(super) fn terms(&self, terms: &[String]) {
        if let Some(jobs) = &self.jobs { let _ = jobs.send(Job::Terms(terms.to_vec())); }
    }

    pub(super) fn transcribe(&mut self, channel: usize, audio: Vec<f32>) -> bool {
        let round = self.round.load(Ordering::Relaxed);
        let sent = self.jobs.as_ref().is_some_and(|jobs| jobs.send(Job::Phrase(round, channel, audio)).is_ok());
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

impl Drop for Finals {
    fn drop(&mut self) {
        drop(self.jobs.take());
        if let Some(worker) = self.worker.take() { let _ = worker.join(); }
    }
}
