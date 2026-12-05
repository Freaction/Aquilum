use super::capture::{Chosen, Signal, Source};
use super::live::{Level, Live, Notice};
use super::Wake;
use crate::i18n::{t, t_with};
use aquilum_core::speech::{Session, Update};
use aquilum_core::threads::{self, Work};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const IDLE: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(50);
const MUTED: Duration = Duration::from_secs(4);
const FOLLOW: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Off,
    Loading,
    Listening,
    Paused,
}

#[derive(Default)]
pub struct Heard {
    pub phase: Phase,
    pub updates: Vec<(Option<Source>, Update)>,
    pub error: Option<String>,
    pub notice: Option<Notice>,
    pub levels: Vec<Level>,
}

pub(super) enum Order {
    Start(Vec<Source>, Chosen, Vec<String>, bool),
    Choose(Chosen),
    Stop,
    Pause,
}

fn publish(shared: &Mutex<Heard>, wake: &Wake, change: impl FnOnce(&mut Heard)) {
    change(&mut shared.lock().unwrap_or_else(|e| e.into_inner()));
    wake();
}

fn labelled<'a>(sources: &'a [Source], out: &'a mut Vec<(usize, Update)>) -> impl Iterator<Item = (Option<Source>, Update)> + 'a {
    let many = sources.len() > 1;
    out.drain(..).map(move |(lane, update)| (many.then(|| sources[lane]), update))
}

pub(super) fn run(root: &Path, inbox: &Receiver<Order>, shared: &Mutex<Heard>, wake: &Wake) {
    let mut cached: Option<(bool, Session)> = None;
    let mut paused = false;
    loop {
        let order = if paused || cached.is_none() { inbox.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { inbox.recv_timeout(IDLE) };
        let order = match order {
            Ok(order) => order,
            Err(RecvTimeoutError::Timeout) => {
                cached = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => {
                publish(shared, wake, |s| s.phase = Phase::Off);
                return;
            }
        };
        paused = false;
        if matches!(order, Order::Stop) {
            publish(shared, wake, |s| s.phase = Phase::Off);
        }
        let Order::Start(sources, chosen, terms, english) = order else {
            continue;
        };
        publish(shared, wake, |s| s.phase = Phase::Loading);
        let (sender, signals) = mpsc::channel();
        let prepared = (|| {
            if sources.contains(&Source::Microphone) && !crate::system::microphone_allowed() {
                return Err(t("dictation.microphoneDenied"));
            }
            // Запись открывается раньше моделей: сказанное, пока они грузятся, ждёт в очереди и распознаётся следом.
            let live = Live::open(&sources, chosen, sender)?;
            publish(shared, wake, |s| s.phase = Phase::Listening);
            let mut session = match cached.take() {
                Some((language, session)) if language == english => session,
                _ => Session::open(root, threads::count(Work::Burst), english)?,
            };
            session.set_terms(&terms);
            session.start(&live.rates())?;
            let lane = |wanted: Source| sources.iter().position(|&source| source == wanted);
            if let Some(microphone) = lane(Source::Microphone) {
                session.process_microphone(microphone, lane(Source::System));
            }
            Ok::<_, String>((session, live))
        })();
        let (session, mut live) = match prepared {
            Ok((session, live)) => (&mut cached.insert((english, session)).1, live),
            Err(error) => {
                report!("диктовка не запустилась: {error}");
                publish(shared, wake, |s| (s.phase, s.error) = (Phase::Off, Some(t_with("dictation.failed", &[("message", &error)]))));
                continue;
            }
        };
        report!("диктовка: начата, модели готовы через {} мс после начала записи", live.started.elapsed().as_millis());
        let mut out = Vec::new();
        let ended = listen(session, &mut live, inbox, &signals, &mut out, shared, wake);
        report!("диктовка: {}", match ended { End::Stop => "остановлена", End::Pause => "на паузе", End::Closed => "завершена вместе с окном" });
        let forgotten = live.forget();
        drop(live);
        for signal in signals.try_iter() {
            if let Signal::Sound(feed, samples) = signal { session.push(feed.lane, feed.index, &samples); }
        }
        session.finish(&mut out);
        publish(shared, wake, |s| {
            s.phase = if matches!(ended, End::Pause) { Phase::Paused } else { Phase::Off };
            s.levels.clear();
            s.notice = forgotten.or(s.notice.take());
            s.updates.extend(labelled(&sources, &mut out));
        });
        paused = matches!(ended, End::Pause);
        if matches!(ended, End::Closed) {
            return;
        }
    }
}

#[derive(Clone, Copy)]
enum End { Stop, Pause, Closed }

fn listen(session: &mut Session, live: &mut Live, inbox: &Receiver<Order>, signals: &Receiver<Signal>, out: &mut Vec<(usize, Update)>, shared: &Mutex<Heard>, wake: &Wake) -> End {
    let started = live.started;
    let microphone = live.sources.iter().position(|&source| source == Source::Microphone);
    let mut warned = false;
    let mut followed = Instant::now();
    let mut levels = Vec::new();
    loop {
        match inbox.try_recv() {
            Ok(Order::Stop) => return End::Stop,
            Ok(Order::Pause) => return End::Pause,
            Err(TryRecvError::Disconnected) => return End::Closed,
            Ok(Order::Choose(chosen)) => {
                live.choose(chosen);
                live.follow(session);
            }
            Ok(Order::Start(..)) | Err(TryRecvError::Empty) => {}
        }
        let first = match signals.recv_timeout(POLL) {
            Ok(signal) => Some(signal),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return End::Stop,
        };
        let mut broken = false;
        for signal in first.into_iter().chain(signals.try_iter()) {
            broken |= live.take(signal, session);
        }
        if broken || followed.elapsed() >= FOLLOW {
            followed = Instant::now();
            live.follow(session);
            if let Some(notice) = live.notice() {
                publish(shared, wake, |s| s.notice = Some(notice));
            }
        }
        session.pull(started.elapsed(), out);
        if !warned && started.elapsed() > MUTED && microphone.is_some_and(|lane| !session.heard(lane)) {
            warned = true;
            publish(shared, wake, |s| s.error = Some(t("dictation.muted")));
        }
        let fresh = live.levels();
        let changed = fresh != levels;
        levels = fresh;
        if !out.is_empty() || changed {
            publish(shared, wake, |s| {
                s.updates.extend(labelled(live.sources, out));
                s.levels.clone_from(&levels);
            });
        }
    }
}
