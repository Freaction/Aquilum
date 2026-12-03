use cpal::traits::{DeviceTrait, HostTrait};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(2);

use super::Wake;

#[derive(Clone, Debug, PartialEq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
}

/// Микрофоны и выходы для списков в настройках.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct AudioDevices {
    pub inputs: Vec<AudioDevice>,
    pub outputs: Vec<AudioDevice>,
}

fn described(devices: impl Iterator<Item = cpal::Device>) -> Vec<AudioDevice> {
    let found: Vec<(String, cpal::DeviceDescription)> = devices.filter_map(|device| Some((device.id().ok()?.to_string(), device.description().ok()?))).collect();
    let shared = |name: &str| found.iter().filter(|(_, description)| description.name() == name).count() > 1;
    let named = |(id, description): &(String, cpal::DeviceDescription)| {
        let name = description.name();
        let detail = description.extended().next().or(description.driver()).filter(|_| shared(name));
        AudioDevice { id: id.clone(), name: detail.map_or_else(|| name.to_owned(), |detail| format!("{name} — {detail}")) }
    };
    found.iter().map(named).collect()
}

fn present() -> AudioDevices {
    super::capture::with_host(|host| {
        let inputs = host.input_devices().map(described).unwrap_or_default();
        let outputs = if super::Source::PICKS_OUTPUT { host.output_devices().map(described).unwrap_or_default() } else { Vec::new() };
        AudioDevices { inputs, outputs }
    })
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
    list: Arc<Mutex<AudioDevices>>,
    running: Mutex<Running>,
}

impl Watch {
    pub(super) fn list(&self) -> AudioDevices {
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
                let fresh = present();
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
            *running = aquilum_core::threads::background("список звуковых устройств", poll).ok().map(|thread| (stop, thread));
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        halt(self.running.get_mut().unwrap_or_else(|e| e.into_inner()));
    }
}
