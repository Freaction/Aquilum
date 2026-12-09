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
            let mut live = Live::open(&sources, chosen, sender)?;
            publish(shared, wake, |s| s.phase = Phase::Listening);
            let (session, waiting) = match cached.take() {
                Some((language, session)) if language == english => (Ok(session), Vec::new()),
                _ => {
                    let root = root.to_path_buf();
                    meanwhile(move || Session::open(&root, threads::count(Work::Burst), english), &signals, |fresh| {
                        fresh.iter().for_each(|signal| live.hear(signal));
                        live.levels()
                    }, shared, wake)
                }
            };
            let mut session = session?;
            session.set_terms(&terms);
            session.start(&live.rates())?;
            let lane = |wanted: Source| sources.iter().position(|&source| source == wanted);
            if let Some(microphone) = lane(Source::Microphone) {
                session.process_microphone(microphone, lane(Source::System));
            }
            for signal in waiting {
                live.feed(signal, &mut session);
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

fn meanwhile<T: Send + 'static>(job: impl FnOnce() -> Result<T, String> + Send + 'static, signals: &Receiver<Signal>, mut heard: impl FnMut(&[Signal]) -> Vec<Level>, shared: &Mutex<Heard>, wake: &Wake) -> (Result<T, String>, Vec<Signal>) {
    let mut waiting = Vec::new();
    let job = match threads::spawn("модели диктовки", job) {
        Ok(job) => job,
        Err(error) => return (Err(error.to_string()), waiting),
    };
    let mut levels = Vec::new();
    while !job.is_finished() {
        let from = waiting.len();
        match signals.recv_timeout(POLL) {
            Ok(signal) => {
                waiting.push(signal);
                waiting.extend(signals.try_iter());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        let fresh = heard(&waiting[from..]);
        if fresh != levels {
            levels = fresh;
            publish(shared, wake, |s| s.levels.clone_from(&levels));
        }
    }
    (job.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)), waiting)
}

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
            live.hear(&signal);
            broken |= live.feed(signal, session);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictation::capture::Feed;
    use std::sync::Arc;

    fn sound(value: f32) -> Signal {
        Signal::Sound(Feed { lane: 0, index: 0 }, vec![value; 160])
    }

    fn loud(fresh: &[Signal]) -> Vec<Level> {
        let value = u8::from(fresh.iter().any(|signal| matches!(signal, Signal::Sound(_, samples) if samples.iter().any(|&sample| sample > 0.0)))) * 6;
        vec![Level { source: Source::Microphone, value, lost: false, devices: vec!["Микрофон".into()] }]
    }

    #[test]
    fn the_wave_moves_while_the_models_are_still_loading_and_no_sound_is_lost() {
        let shared = Arc::new(Mutex::new(Heard::default()));
        let watched = Arc::clone(&shared);
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&wakes);
        let wake: Wake = Arc::new(move || { counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed); });
        let (sender, signals) = mpsc::channel();
        for value in [0.25, 0.5, 0.75] {
            sender.send(sound(value)).unwrap();
        }
        let (seen, waiting) = meanwhile(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if watched.lock().unwrap().levels.iter().any(|level| level.value > 0) {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err("уровня так и не было".to_owned())
        }, &signals, loud, &shared, &wake);
        assert_eq!(seen, Ok(()), "уровень звука дошёл до капсулы, пока модели грузились");
        assert!(wakes.load(std::sync::atomic::Ordering::Relaxed) > 0, "интерфейс разбужен");
        let order: Vec<f32> = waiting.iter().map(|signal| match signal { Signal::Sound(_, samples) => samples[0], Signal::Broken(_) => -1.0 }).collect();
        assert_eq!(order, vec![0.25, 0.5, 0.75], "звук, записанный во время загрузки, уходит в распознавание целиком и по порядку");
    }

    #[test]
    fn a_failed_load_still_returns_the_recorded_sound_and_a_closed_microphone_does_not_spin() {
        let shared = Mutex::new(Heard::default());
        let wake: Wake = Arc::new(|| {});
        let (sender, signals) = mpsc::channel();
        sender.send(sound(0.5)).unwrap();
        drop(sender);
        let (result, waiting) = meanwhile(|| { std::thread::sleep(Duration::from_millis(200)); Err::<(), String>("нет модели".into()) }, &signals, loud, &shared, &wake);
        assert_eq!(result, Err("нет модели".into()));
        assert_eq!(waiting.len(), 1);
    }
}
