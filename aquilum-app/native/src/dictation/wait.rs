use super::capture::Signal;
use super::listen::POLL;
use super::shared::Out;
use super::live::Level;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread::JoinHandle;

pub(super) enum Waited<T> {
    Ready(Result<T, String>, Vec<Signal>),
    Left(JoinHandle<Result<T, String>>),
}

pub(super) fn meanwhile<T>(job: JoinHandle<Result<T, String>>, signals: &Receiver<Signal>, mut heard: impl FnMut(&[Signal]) -> Vec<Level>, out: &Out) -> Waited<T> {
    let mut waiting = Vec::new();
    let mut levels = Vec::new();
    while !job.is_finished() {
        if out.held() {
            return Waited::Left(job);
        }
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
            out.publish(|s| s.levels.clone_from(&levels));
        }
    }
    Waited::Ready(job.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)), waiting)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictation::Wake;
    use crate::dictation::capture::{Feed, Source};
    use crate::dictation::shared::Heard;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn sound(value: f32) -> Signal {
        Signal::Sound(Feed { lane: 0, index: 0 }, vec![value; 160])
    }

    fn loud(fresh: &[Signal]) -> Vec<Level> {
        let value = u8::from(fresh.iter().any(|signal| matches!(signal, Signal::Sound(_, samples) if samples.iter().any(|&sample| sample > 0.0)))) * 6;
        vec![Level { source: Source::Microphone, value, lost: false, devices: vec!["Микрофон".into()] }]
    }

    fn ready<T>(waited: Waited<T>) -> (Result<T, String>, Vec<Signal>) {
        match waited {
            Waited::Ready(result, waiting) => (result, waiting),
            Waited::Left(_) => panic!("загрузка прервана без остановки"),
        }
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
        let job = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if watched.lock().unwrap().levels.iter().any(|level| level.value > 0) {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err("уровня так и не было".to_owned())
        });
        let (seen, waiting) = ready(meanwhile(job, &signals, loud, &Out { shared: &shared, wake: &wake, round: 0 }));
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
        let job = std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(200)); Err::<(), String>("нет модели".into()) });
        let (result, waiting) = ready(meanwhile(job, &signals, loud, &Out { shared: &shared, wake: &wake, round: 0 }));
        assert_eq!(result, Err("нет модели".into()));
        assert_eq!(waiting.len(), 1);
    }

    #[test]
    fn a_stop_while_the_models_load_returns_at_once_and_the_load_finishes_behind() {
        let shared = Mutex::new(Heard::default());
        let wake: Wake = Arc::new(|| {});
        let (_sender, signals) = mpsc::channel();
        let job = std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(300)); Ok::<_, String>(7) });
        let out = Out { shared: &shared, wake: &wake, round: 0 };
        shared.lock().unwrap().round = 1;
        let started = Instant::now();
        let Waited::Left(job) = meanwhile(job, &signals, loud, &out) else { panic!("загрузка не прервалась") };
        assert!(started.elapsed() < Duration::from_millis(150), "остановка ждала загрузку: {:?}", started.elapsed());
        assert_eq!(job.join().unwrap(), Ok(7), "модель догружается в фоне и не теряется");
        out.publish(|s| s.phase = crate::dictation::Phase::Listening);
        assert_eq!(shared.lock().unwrap().phase, crate::dictation::Phase::Off, "старый раунд не меняет состояние после остановки");
    }
}
