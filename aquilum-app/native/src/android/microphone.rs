use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, PoisonError};

use jni::{jni_sig, jni_str};

use super::java;

static WAITING: Mutex<Option<Sender<bool>>> = Mutex::new(None);

pub fn deliver(granted: bool) {
    if let Some(sender) = WAITING.lock().unwrap_or_else(PoisonError::into_inner).take() {
        let _ = sender.send(granted);
    }
}

pub fn allowed() -> bool {
    let (sender, receiver) = channel();
    *WAITING.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
    java::run(jni_str!("askMicrophone")) && receiver.recv().unwrap_or(false)
}

type Sink = Box<dyn Fn(Option<Vec<f32>>) + Send>;

static SINK: Mutex<Option<Sink>> = Mutex::new(None);

pub fn start(sink: impl Fn(Option<Vec<f32>>) + Send + 'static) -> Option<u32> {
    *SINK.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(sink));
    let rate = java::call(|env, activity| env.call_method(activity, jni_str!("microphoneStart"), jni_sig!("()I"), &[])?.i()).and_then(|rate| u32::try_from(rate).ok()).filter(|&rate| rate > 0);
    if rate.is_none() {
        SINK.lock().unwrap_or_else(PoisonError::into_inner).take();
    }
    rate
}

pub fn stop() {
    SINK.lock().unwrap_or_else(PoisonError::into_inner).take();
    java::run(jni_str!("microphoneStop"));
}

pub fn heard(samples: Option<&[i16]>) {
    if let Some(sink) = SINK.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        sink(samples.map(|samples| samples.iter().map(|&sample| f32::from(sample) / 32768.0).collect()));
    }
}
