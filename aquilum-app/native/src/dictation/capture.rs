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
    pub const CHOICES: &'static [&'static str] = if crate::system::DESKTOP { &["microphone", "system", "both"] } else { &["microphone"] };
    /// Выход для «звука компьютера» выбирается только на Windows; на macOS и Linux слушается выход по умолчанию.
    pub const PICKS_OUTPUT: bool = cfg!(windows);

    pub fn key(saved: &str) -> &'static str {
        Self::CHOICES.iter().copied().find(|key| *key == saved).unwrap_or("microphone")
    }

    pub fn mode_label(key: &str) -> String {
        crate::i18n::t(&format!("settings.dictation.source.{key}"))
    }

    pub fn chosen(key: &str) -> Vec<Source> {
        match Self::key(key) {
            "system" => vec![Source::System],
            "both" => vec![Source::Microphone, Source::System],
            _ => vec![Source::Microphone],
        }
    }

    pub fn label(self) -> String {
        crate::i18n::t(match self {
            Source::Microphone => "settings.dictation.source.microphone",
            Source::System => "settings.dictation.source.system",
        })
    }
}

/// Устройства, выбранные в настройках; пустая строка — микрофон по умолчанию или все выходы.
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

/// Устройство внутри дорожки: у «звука компьютера» их несколько, по одному на каждый выход.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Feed {
    pub(super) lane: usize,
    pub(super) index: usize,
}

pub(super) enum Signal {
    Sound(Feed, Vec<f32>),
    Broken(Feed),
}
