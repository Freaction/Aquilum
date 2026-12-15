use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, PoisonError};

use jni::{jni_sig, jni_str};

use super::java;
use crate::dictation::Source;

static ASKED: Mutex<Option<Sender<bool>>> = Mutex::new(None);
static PLAYBACK: Mutex<Option<Sender<u32>>> = Mutex::new(None);

pub fn deliver(granted: bool) {
    if let Some(sender) = ASKED.lock().unwrap_or_else(PoisonError::into_inner).take() {
        let _ = sender.send(granted);
    }
}

pub fn allowed() -> bool {
    let (sender, receiver) = channel();
    *ASKED.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
    java::run(jni_str!("askMicrophone")) && receiver.recv().unwrap_or(false)
}

pub fn playing(rate: i32) {
    if let Some(sender) = PLAYBACK.lock().unwrap_or_else(PoisonError::into_inner).take() {
        let _ = sender.send(u32::try_from(rate).unwrap_or(0));
    }
}

type Sink = Box<dyn Fn(Option<Vec<f32>>) + Send>;

static SINKS: Mutex<[Option<Sink>; 2]> = Mutex::new([None, None]);

pub fn start(source: Source, sink: impl Fn(Option<Vec<f32>>) + Send + 'static) -> Option<u32> {
    SINKS.lock().unwrap_or_else(PoisonError::into_inner)[source as usize] = Some(Box::new(sink));
    let rate = match source {
        Source::Microphone => java::call(|env, activity| env.call_method(activity, jni_str!("microphoneStart"), jni_sig!("()I"), &[])?.i()).and_then(|rate| u32::try_from(rate).ok()),
        Source::System => {
            let (sender, receiver) = channel();
            *PLAYBACK.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
            java::run(jni_str!("playbackStart")).then(|| receiver.recv().ok()).flatten()
        }
    };
    let rate = rate.filter(|&rate| rate > 0);
    if rate.is_none() {
        SINKS.lock().unwrap_or_else(PoisonError::into_inner)[source as usize].take();
    }
    rate
}

pub fn stop(source: Source) {
    SINKS.lock().unwrap_or_else(PoisonError::into_inner)[source as usize].take();
    java::run(match source {
        Source::Microphone => jni_str!("microphoneStop"),
        Source::System => jni_str!("playbackStop"),
    });
}

pub fn heard(lane: i32, samples: Option<&[i16]>) {
    let sinks = SINKS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(sink) = usize::try_from(lane).ok().and_then(|lane| sinks.get(lane)).and_then(Option::as_ref) {
        sink(samples.map(|samples| samples.iter().map(|&sample| f32::from(sample) / 32768.0).collect()));
    }
}
