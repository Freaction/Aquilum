use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DictationSettings {
    pub model: String,
    pub source: String,
    pub microphone: String,
    /// Выход для «звука компьютера»; пусто — все выходы сразу.
    pub playback: String,
    pub show_button: bool,
}

impl Default for DictationSettings {
    fn default() -> Self {
        Self { model: crate::speech::Tier::Accurate.key().to_owned(), source: "microphone".to_owned(), microphone: String::new(), playback: String::new(), show_button: true }
    }
}
