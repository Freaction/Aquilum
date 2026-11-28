use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, PoisonError};

use jni::jni_str;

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
