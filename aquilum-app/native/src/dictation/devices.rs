use cpal::traits::{DeviceTrait, HostTrait};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(2);

use super::Wake;

#[derive(Clone, Debug, PartialEq)]
pub struct Microphone {
    pub id: String,
    pub name: String,
}

fn microphones() -> Vec<Microphone> {
    let Ok(devices) = cpal::default_host().input_devices() else {
        return Vec::new();
    };
    devices.filter_map(|device| Some(Microphone { id: device.id().ok()?.to_string(), name: device.description().ok()?.name().to_owned() })).collect()
}

type Running = Option<(Sender<()>, JoinHandle<()>)>;

fn halt(running: &mut Running) {
    if let Some((stop, thread)) = running.take() {
        drop(stop);
        let _ = thread.join();
    }
}

#[derive(Default)]
pub(super) struct Watch {
    list: Arc<Mutex<Vec<Microphone>>>,
    running: Mutex<Running>,
}

impl Watch {
    pub(super) fn list(&self) -> Vec<Microphone> {
        self.list.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(super) fn set(&self, on: bool, wake: &Wake) {
        let mut running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        if on == running.as_ref().is_some_and(|(_, thread)| !thread.is_finished()) {
            return;
        }
        halt(&mut running);
        if on {
            let (stop, wait) = mpsc::channel::<()>();
            let (list, wake) = (Arc::clone(&self.list), Arc::clone(wake));
            let poll = move || loop {
                let fresh = microphones();
                {
                    let mut known = list.lock().unwrap_or_else(|e| e.into_inner());
                    if *known != fresh {
                        *known = fresh;
                        drop(known);
                        wake();
                    }
                }
                if !matches!(wait.recv_timeout(EVERY), Err(RecvTimeoutError::Timeout)) {
                    return;
                }
            };
            *running = aquilum_core::threads::background("список микрофонов", poll).ok().map(|thread| (stop, thread));
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        halt(self.running.get_mut().unwrap_or_else(|e| e.into_inner()));
    }
}
