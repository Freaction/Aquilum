use super::{App, Phase, Popup, Source};
use crate::app::MenuCommand;
use crate::i18n::{t, t_with};
use crate::ui::icons;
use crate::ui::keymap::Command;
use crate::ui::menu::{Entry, Menu};
use crate::ui::handle::Handle;
use crate::ui::widgets::{ControlSize, Label, Meter, Pressed, Scale, Slot, TextButton, Variant};
use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, NewWidget, PropertySet, Widget, WidgetId};
use masonry::layout::Length;
use masonry::properties::{CornerRadius, Gap, Padding};
use crate::ui::tokens::size;
use masonry::widgets::{Flex, SizedBox};

impl App {
    pub(in crate::app) fn dictation_controls(&mut self) -> NewWidget<dyn Widget> {
        self.spoken.controls = None;
        self.spoken.pause_button = None;
        let config = self.workspace.core.settings.get_config().dictation;
        let phase = self.spoken.phase;
        if self.note.is_none() || !aquilum_core::speech::supported() || (!config.show_button && phase == Phase::Off) {
            return NewWidget::new(SizedBox::empty()).erased();
        }

        let label = match phase {
            Phase::Loading => t("dictation.loading"),
            Phase::Listening | Phase::Paused => t("dictation.stop"),
            Phase::Off if !self.dictation.ready() => t("dictation.setup"),
            Phase::Off => t("dictation.start"),
        };
        let hint = format!("{}: {}", t("settings.dictation.source.label"), Source::mode_label(Source::key(&config.source)));
        let variant = if phase == Phase::Off { Variant::Secondary } else { Variant::Primary };
        let main = NewWidget::new(TextButton::new(label, variant).icon_before(icons::MIC).keys(Command::Dictate).hint(hint));
        let id = main.id();
        let (widget, arrow) = if phase == Phase::Off && Source::CHOICES.len() > 1 {
            let arrow = NewWidget::new(TextButton::new(t("settings.dictation.source.label"), variant).icon_only(icons::CHEVRON_DOWN));
            let arrow_id = arrow.id();
            (TextButton::split(main, arrow).erased(), Some(arrow_id))
        } else {
            (main.erased(), None)
        };
        self.spoken.controls = Some((id, arrow));
        let mut row = Flex::row();
        self.spoken.meters.clear();
        if let Some(name) = self.spoken.away.as_ref().map(super::away::Away::name).filter(|_| phase != Phase::Off) {
            let caption = Label::new(&t_with("dictation.writingTo", &[("name", &shorten(&name))]), |t| t.text_secondary).scale(Scale::Small).nowrap();
            row = row.with_fixed(NewWidget::new(caption).with_props(PropertySet::new().with(Padding::from_vh(Length::ZERO, Length::px(size::SPACE_12)))));
        }
        if phase == Phase::Listening && !self.spoken.levels.is_empty() {
            let mut meters = Flex::row();
            for level in &self.spoken.levels {
                let icon = match (level.source, level.lost) {
                    (Source::Microphone, false) => icons::MIC,
                    (Source::Microphone, true) => icons::MIC_OFF,
                    (Source::System, false) => icons::VOLUME,
                    (Source::System, true) => icons::VOLUME_OFF,
                };
                let devices = if level.lost { t("dictation.noDevice") } else { level.devices.join(", ") };
                let meter = Meter::new(icon, level.lost, format!("{}: {devices}", level.source.label()));
                self.spoken.meters.push(Handle::of(&meter));
                meters = meters.with_fixed(meter);
            }
            let spacing = PropertySet::new().with(Gap::new(Length::px(size::SPACE_12))).with(Padding::from_vh(Length::ZERO, Length::px(size::SPACE_12)));
            row = row.with_fixed(NewWidget::new(meters).with_props(spacing));
        }
        row = row.with_fixed(widget);
        if matches!(phase, Phase::Listening | Phase::Paused) {
            let label = t(if phase == Phase::Paused { "dictation.resume" } else { "dictation.pause" });
            let pause = NewWidget::new(TextButton::new(label, Variant::Secondary));
            self.spoken.pause_button = Some(pause.id());
            row = row.with_fixed(pause);
        }
        NewWidget::new(row)
            .with_class(crate::ui::style::DICTATION)
            .with_props(PropertySet::new().with(CornerRadius::all(Length::px(ControlSize::S.fit().radius()))))
            .erased()
    }

    pub(in crate::app) fn refresh_dictation_controls(&mut self, root: &mut RenderRoot) {
        if let Some(slot) = self.note_ids.as_ref().map(|ids| ids.dictation) {
            let widget = self.dictation_controls();
            slot.edit(root, |mut slot| Slot::set_child(&mut slot, widget));
        }
    }

    pub(super) fn open_dictation_sources(&mut self, root: &mut RenderRoot, id: WidgetId) {
        let Some(trigger) = root.get_widget(id).map(|w| w.ctx().bounding_box()) else { return };
        let selected = self.workspace.core.settings.get_config().dictation.source;
        let labels: Vec<_> = Source::CHOICES.iter().map(|key| Source::mode_label(key)).collect();
        let entries: Vec<_> = Source::CHOICES.iter().zip(&labels).map(|(&key, label)| Entry {
            label, icon: (key == Source::key(&selected)).then_some(icons::CHECK), disabled: false, divided: false,
        }).collect();
        let menu = Menu::entries(&t("settings.dictation.source.label"), &entries);
        let commands = Source::CHOICES.iter().map(|key| MenuCommand::DictationSource(key)).collect();
        self.show_menu(root, menu, trigger, |layer| Popup::Menu { layer, commands });
    }

    /// Микрофон или выход из настроек: сохраняется и сразу применяется к идущей диктовке.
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

    pub(super) fn show_dictation_error(&mut self, root: &mut RenderRoot) {
        let Some(chrome) = &self.chrome else { return };
        if let Some(error) = &self.spoken.error {
            let close = NewWidget::new(TextButton::new(t("common.close"), Variant::Secondary));
            self.spoken.dismiss_error = Some(close.id());
            self.update.bar = None;
            let card = crate::ui::notice::notice(error, |row| row.with_fixed(close));
            chrome.notice.edit(root, |mut slot| Slot::set_child(&mut slot, card.erased()));
        } else if self.spoken.dismiss_error.take().is_some() {
            chrome.notice.edit(root, |mut slot| Slot::clear(&mut slot));
            self.show_update_bar(root);
        }
    }

    pub(in crate::app) fn on_dictation_button(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> bool {
        if action.downcast_ref::<Pressed>().is_none() { return false; }
        if self.spoken.dismiss_error == Some(id) {
            self.spoken.error = None;
            self.show_dictation_error(root);
            return true;
        }
        if self.spoken.pause_button == Some(id) {
            if self.spoken.phase == Phase::Paused { self.start_dictation(root); } else { self.dictation.pause(); }
            return true;
        }
        let Some((main, source)) = self.spoken.controls else { return false };
        if id == main {
            self.toggle_dictation(root, "кнопка");
        } else if Some(id) == source {
            self.open_dictation_sources(root, id);
        } else {
            return false;
        }
        true
    }
}

/// Длинное имя заметки в подписи «Пишу в …» укорачивается, чтобы строка диктовки оставалась компактной.
fn shorten(name: &str) -> String {
    const LONGEST: usize = 28;
    match name.char_indices().nth(LONGEST) {
        Some((at, _)) => format!("{}…", name[..at].trim_end()),
        None => name.to_owned(),
    }
}
