#[cfg(target_os = "android")]
#[path = "capture/android.rs"]
mod platform;
#[cfg(not(target_os = "android"))]
#[path = "capture/desktop.rs"]
mod platform;

pub(super) use platform::{Capture, DeviceId, devices, id, missing, open, present};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Microphone,
    System,
}

impl Source {
    pub fn choices() -> &'static [&'static str] {
        if platform::playable() { &["microphone", "system", "both"] } else { &["microphone"] }
    }

    pub const PICKS_OUTPUT: bool = cfg!(windows);

    pub fn key(saved: &str) -> &'static str {
        Self::choices().iter().copied().find(|key| *key == saved).unwrap_or("microphone")
    }

    pub fn mode_label(key: &str) -> String {
        let phone = !crate::system::DESKTOP && key != "microphone";
        crate::i18n::t(&format!("settings.dictation.source.{key}{}", if phone { "Phone" } else { "" }))
    }

    pub fn chosen(key: &str) -> Vec<Source> {
        match Self::key(key) {
            "system" => vec![Source::System],
            "both" => vec![Source::Microphone, Source::System],
            _ => vec![Source::Microphone],
        }
    }

    pub fn label(self) -> String {
        Self::mode_label(match self {
            Source::Microphone => "microphone",
            Source::System => "system",
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Chosen {
    pub microphone: String,
    pub playback: String,
}

impl Chosen {
    pub(super) fn of(&self, source: Source) -> &str {
        match source {
            Source::Microphone => &self.microphone,
            Source::System => &self.playback,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Feed {
    pub(super) lane: usize,
    pub(super) index: usize,
}

pub(super) enum Signal {
    Sound(Feed, Vec<f32>),
    Broken(Feed),
}
