use super::{Feed, Signal, Source};
use crate::dictation::devices::AudioDevices;
use std::sync::mpsc::Sender;

pub(in crate::dictation) type DeviceId = Device;

#[derive(Clone, PartialEq)]
pub(in crate::dictation) struct Device;

pub(in crate::dictation) struct Capture {
    pub(in crate::dictation) rate: u32,
    pub(in crate::dictation) device: DeviceId,
    pub(in crate::dictation) name: String,
    source: Source,
}

impl Drop for Capture {
    fn drop(&mut self) {
        crate::android::recording::stop(self.source);
    }
}

pub(in crate::dictation) fn devices(_: Source, _: &str) -> Vec<Device> {
    vec![Device]
}

pub(in crate::dictation) fn id(_: &Device) -> Option<DeviceId> {
    Some(Device)
}

pub(in crate::dictation) fn missing(_: &str) -> bool {
    false
}

pub(in crate::dictation) fn playable() -> bool {
    winit::platform::android::activity::AndroidApp::sdk_version() >= 29
}

pub(in crate::dictation) fn present() -> AudioDevices {
    AudioDevices::default()
}

pub(in crate::dictation) fn open(_: &Device, source: Source, feed: Feed, samples: Sender<Signal>) -> Result<Capture, String> {
    let sink = move |sound: Option<Vec<f32>>| {
        let _ = samples.send(sound.map_or(Signal::Broken(feed), |sound| Signal::Sound(feed, sound)));
    };
    let missing = match source {
        Source::Microphone => "dictation.noDevice",
        Source::System => "dictation.noPlayback",
    };
    let rate = crate::android::recording::start(source, sink).ok_or_else(|| crate::i18n::t(missing))?;
    Ok(Capture { rate, device: Device, name: source.label(), source })
}
