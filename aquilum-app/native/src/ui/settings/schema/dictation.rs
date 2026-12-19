use super::*;
use crate::dictation::{AudioDevice, AudioDevices, Progress, Source};
use crate::ui::keymap::{self, Command, Scope};
use aquilum_core::speech::Tier;

pub struct DictationState {
    pub installed: Option<Tier>,
    pub progress: Progress,
    pub disk: u64,
    pub missing: u64,
    pub devices: AudioDevices,
}

pub(super) fn dictation(config: &AppConfig, ctx: &Context) -> Vec<Block> {
    let title = t("settings.dictation.title");
    let Some(state) = &ctx.dictation else {
        return vec![Block { title, rows: vec![info(t("settings.dictation.models"), Some(t("settings.dictation.unsupported")), Control::Locked(false))] }];
    };
    let tier = Tier::from_key(&config.dictation.model);
    let model = row(
        t("settings.dictation.model"),
        Some(t("settings.dictation.modelHint")),
        Control::Segmented { options: Tier::ALL.iter().map(|tier| t(&format!("settings.dictation.tier.{}", tier.key()))).collect(), selected: position(&Tier::ALL, &tier) },
        |c, v| c.dictation.model = pick(&Tier::ALL, v).key().to_owned(),
    );
    let source = row(
        t("settings.dictation.source.label"),
        Some(t(if crate::system::DESKTOP { "settings.dictation.sourceHint" } else { "settings.dictation.sourceHintPhone" })),
        Control::Dropdown {
            options: Source::choices().iter().map(|key| Source::mode_label(key)).collect(),
            selected: position(Source::choices(), &Source::key(&config.dictation.source)),
        },
        |c, v| c.dictation.source = pick(Source::choices(), v).to_owned(),
    );
    let microphone = device("microphone", "systemDefault", &state.devices.inputs, &config.dictation.microphone, Setter::Microphone);
    let playback = device("playback", "allOutputs", &state.devices.outputs, &config.dictation.playback, Setter::Playback);
    let button = row(t("settings.dictation.showButton"), None, Control::Switch(config.dictation.show_button), |c, value| c.dictation.show_button = flag(value));
    let mut rows = vec![model, files(state, tier)];
    if Source::choices().len() > 1 { rows.push(source); }
    rows.push(microphone);
    if Source::PICKS_OUTPUT { rows.push(playback); }
    rows.push(button);
    vec![Block { title, rows }]
}

#[cfg(test)]
#[path = "dictation_tests.rs"]
mod tests;

fn device(key: &str, default: &str, devices: &[AudioDevice], saved: &str, setter: Setter) -> Row {
    let selected = devices.iter().position(|device| device.id == saved).map_or(0, |at| at + 1);
    let options = std::iter::once(t(&format!("settings.dictation.{default}"))).chain(devices.iter().map(|device| device.name.clone())).collect();
    bound(t(&format!("settings.dictation.{key}")), Some(t(&format!("settings.dictation.{key}Hint"))), Control::Dropdown { options, selected }, setter)
}

fn files(state: &DictationState, tier: Tier) -> Row {
    let target = format_size(tier.installed_bytes());
    let disk = format_size(state.disk);
    let download = |label: &str| Button::new(t(label), Action::DictationDownload);
    let remove = || Button::new(t("settings.dictation.remove"), Action::DictationRemove);
    let (description, buttons) = match &state.progress {
        Progress::Running { done, total } => {
            let percent = (done.saturating_mul(100) / total.max(&1)).min(100).to_string();
            let text = t_with("settings.dictation.downloading", &[("done", &format_size(*done)), ("total", &format_size(*total)), ("percent", &percent)]);
            (text, vec![Button::new(t("common.cancel"), Action::DictationCancel)])
        }
        Progress::Failed(message) => (message.clone(), vec![download("settings.dictation.retry")]),
        Progress::Idle => match state.installed {
            None => (fetch(t_with("settings.dictation.notInstalled", &[("target", &target)]), state.missing), vec![download("settings.dictation.download")]),
            Some(installed) if installed == tier => (installed_text(&disk), vec![remove()]),
            Some(_) => (fetch(t_with("settings.dictation.other", &[("size", &disk), ("target", &target)]), state.missing), vec![download("settings.dictation.apply"), remove()]),
        },
    };
    info(t("settings.dictation.models"), Some(description), Control::Buttons(buttons))
}

fn fetch(text: String, missing: u64) -> String {
    if missing == 0 {
        return text;
    }
    format!("{text} {}", t_with("settings.dictation.toDownload", &[("size", &format_size(missing))]))
}

fn installed_text(disk: &str) -> String {
    let text = t_with("settings.dictation.installed", &[("size", disk)]);
    if !crate::system::DESKTOP {
        return text;
    }
    format!("{text} {}", t_with("settings.dictation.start", &[("key", &keymap::label(Scope::Global, Command::Dictate))]))
}
