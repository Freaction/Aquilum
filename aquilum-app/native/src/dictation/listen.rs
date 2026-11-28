use super::capture::{Signal, Source};
use super::live::{Level, Live};
use super::Wake;
use crate::i18n::{t, t_with};
use aquilum_core::speech::{Session, Update};
use aquilum_core::threads::{self, Work};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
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
    pub levels: Vec<Level>,
}

pub(super) enum Order {
    Start(Vec<Source>, String, Vec<String>, bool),
    Stop,
    Pause,
}

pub(super) struct Worker {
    orders: Sender<Order>,
    thread: JoinHandle<()>,
}

impl Worker {
    pub(super) fn spawn(root: PathBuf, shared: Arc<Mutex<Heard>>, wake: Wake) -> Option<Worker> {
        let (orders, inbox) = mpsc::channel();
        let thread = threads::spawn("диктовка", move || run(&root, &inbox, &shared, &wake)).map_err(|error| report!("диктовка не запущена: {error}")).ok()?;
        Some(Worker { orders, thread })
    }

    pub(super) fn alive(&self) -> bool {
        !self.thread.is_finished()
    }

    pub(super) fn send(&self, order: Order) -> bool {
        self.orders.send(order).is_ok()
    }

    pub(super) fn close(self) {
        drop(self.orders);
        let _ = self.thread.join();
    }
}

fn publish(shared: &Mutex<Heard>, wake: &Wake, change: impl FnOnce(&mut Heard)) {
    change(&mut shared.lock().unwrap_or_else(|e| e.into_inner()));
    wake();
}

fn labelled<'a>(sources: &'a [Source], out: &'a mut Vec<(usize, Update)>) -> impl Iterator<Item = (Option<Source>, Update)> + 'a {
    let many = sources.len() > 1;
    out.drain(..).map(move |(lane, update)| (many.then(|| sources[lane]), update))
}

fn run(root: &Path, inbox: &Receiver<Order>, shared: &Mutex<Heard>, wake: &Wake) {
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
        let Order::Start(sources, microphone, terms, english) = order else {
            continue;
        };
        publish(shared, wake, |s| s.phase = Phase::Loading);
        let (sender, signals) = mpsc::channel();
        let prepared = (|| {
            let mut session = match cached.take() {
                Some((language, session)) if language == english => session,
                _ => Session::open(root, threads::count(Work::Background), english)?,
            };
            session.set_terms(&terms);
            if sources.contains(&Source::Microphone) && !crate::system::microphone_allowed() {
                return Err(t("dictation.microphoneDenied"));
            }
            let live = Live::open(&sources, &microphone, sender)?;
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
                publish(shared, wake, |s| (s.phase, s.error) = (Phase::Off, Some(t_with("dictation.failed", &[("message", &error)]))));
                continue;
            }
        };
        publish(shared, wake, |s| s.phase = Phase::Listening);
        let mut out = Vec::new();
        let ended = listen(session, &mut live, inbox, &signals, &mut out, shared, wake);
        drop(live);
        for signal in signals.try_iter() {
            if let Signal::Sound(lane, samples) = signal { session.push(lane, &samples); }
        }
        session.finish(&mut out);
        publish(shared, wake, |s| {
            s.phase = if matches!(ended, End::Pause) { Phase::Paused } else { Phase::Off };
            s.levels.clear();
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
    let started = Instant::now();
    let microphone = live.sources.iter().position(|&source| source == Source::Microphone);
    let mut warned = false;
    let mut followed = Instant::now();
    let mut levels = Vec::new();
    loop {
        match inbox.try_recv() {
            Ok(Order::Stop) => return End::Stop,
            Ok(Order::Pause) => return End::Pause,
            Err(TryRecvError::Disconnected) => return End::Closed,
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

