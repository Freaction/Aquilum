use super::{App, Popup, Source};
use crate::app::MenuCommand;
use crate::dictation::{Chosen, Dictation};
use crate::i18n::t;
use crate::ui::menu::Menu;
use crate::ui::settings::schema::DictationState;
use aquilum_core::speech::Tier;
use masonry::app::RenderRoot;
use masonry::core::WidgetId;
use std::thread::JoinHandle;

impl App {
    pub(in crate::app) fn chosen_devices(&self) -> Chosen {
        let config = self.workspace.core.settings.get_config().dictation;
        Chosen { microphone: config.microphone, playback: config.playback }
    }

    fn chosen_model(&self) -> Tier {
        Tier::from_key(&self.workspace.core.settings.get_config().dictation.model)
    }

    pub(in crate::app) fn load_dictation(&mut self, load: fn(&mut Dictation, Tier) -> Option<JoinHandle<()>>) {
        let tier = self.chosen_model();
        let job = load(&mut self.dictation, tier);
        self.own(job);
        self.spoken.track_download(self.dictation.progress());
    }

    pub(in crate::app) fn missing_model(&self) -> Option<String> {
        (self.dictation.missing(self.chosen_model()) > 0).then(|| t("dictation.missingModel"))
    }

    pub(in crate::app) fn dictation_state(&self) -> DictationState {
        DictationState {
            installed: self.dictation.installed(),
            progress: self.dictation.progress(),
            disk: self.dictation.disk(),
            missing: self.dictation.missing(self.chosen_model()),
            devices: self.dictation.audio_devices(),
        }
    }

    pub(super) fn open_dictation_sources(&mut self, root: &mut RenderRoot, id: WidgetId) {
        let Some(trigger) = root.get_widget(id).map(|w| w.ctx().bounding_box()) else { return };
        let selected = self.workspace.core.settings.get_config().dictation.source;
        let labels: Vec<_> = Source::choices().iter().map(|key| Source::mode_label(key)).collect();
        let items: Vec<&str> = labels.iter().map(String::as_str).collect();
        let checked = Source::choices().iter().position(|&key| key == Source::key(&selected)).unwrap_or(0);
        let menu = Menu::list(&t("settings.dictation.source.label"), &items, checked, trigger);
        let commands = Source::choices().iter().map(|key| MenuCommand::DictationSource(key)).collect();
        self.show_menu(root, menu, trigger, |layer| Popup::Menu { layer, commands });
    }

    pub(in crate::app) fn choose_dictation_device(&mut self, microphone: bool, value: crate::ui::settings::schema::Value) -> crate::app::settings::Effect {
        let crate::ui::settings::schema::Value::Text(id) = value else { return crate::app::settings::Effect::None };
        let mut config = self.workspace.core.settings.get_config();
        *if microphone { &mut config.dictation.microphone } else { &mut config.dictation.playback } = id;
        if let Err(error) = self.workspace.core.settings.update_config(config) {
            report!("устройство диктовки не сохранено: {error}");
        }
        self.dictation.choose(self.chosen_devices());
        crate::app::settings::Effect::None
    }

    pub(in crate::app) fn choose_dictation_source(&mut self, root: &mut RenderRoot, key: &str) {
        let mut config = self.workspace.core.settings.get_config();
        config.dictation.source = key.to_owned();
        if let Err(error) = self.workspace.core.settings.update_config(config) {
            report!("источник диктовки не сохранён: {error}");
        }
        self.refresh_dictation_controls(root);
        if let Some(ids) = &self.note_ids { root.focus_on(Some(ids.body.id())); }
    }
}
