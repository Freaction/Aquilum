use super::{App, Phase, Popup, Source};
use crate::app::MenuCommand;
use crate::i18n::t;
use crate::ui::icons;
use crate::ui::keymap::Command;
use crate::ui::menu::{Entry, Menu};
use crate::ui::handle::Handle;
use crate::ui::widgets::{ControlSize, Meter, Slot, TextButton, Variant};
use masonry::app::RenderRoot;
use masonry::core::{NewWidget, PropertySet, Widget, WidgetId};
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
        if phase == Phase::Listening && !self.spoken.levels.is_empty() {
            let mut meters = Flex::row();
            for level in &self.spoken.levels {
                let icon = match (level.source, level.lost) {
                    (Source::Microphone, false) => icons::MIC,
                    (Source::Microphone, true) => icons::MIC_OFF,
                    (Source::System, false) => icons::VOLUME,
                    (Source::System, true) => icons::VOLUME_OFF,
                };
                let meter = Meter::new(icon, level.lost, level.source.label());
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
