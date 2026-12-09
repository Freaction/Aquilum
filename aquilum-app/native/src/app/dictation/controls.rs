use super::away::Away;
use super::{App, Phase, Popup, Source};
use crate::app::MenuCommand;
use crate::dictation::Level;
use crate::i18n::{t, t_with};
use crate::system::DESKTOP;
use crate::ui::Page;
use crate::ui::dictation::{Capsule, Chip, Clock, Dock, Glyph, Lanes, METRICS, Mode, RoundButton, Segment, Signal};
use crate::ui::handle::Handle;
use crate::ui::icons;
use crate::ui::keymap::{self, Command, Scope};
use crate::ui::menu::{Entry, Menu};
use crate::ui::widgets::{Label, Leading, Paint, Pressed, Scale, Slot, TextButton, Variant};
use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, NewWidget, Widget, WidgetId};
use masonry::widgets::SizedBox;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum Control {
    Toggle,
    Sources,
    Pause,
    Resume,
    Open,
}

impl App {
    pub(in crate::app) fn dictation_controls(&mut self, note_page: bool) -> NewWidget<dyn Widget> {
        self.spoken.controls.clear();
        self.spoken.signal = None;
        let config = self.workspace.core.settings.get_config().dictation;
        let phase = self.spoken.phase;
        if !aquilum_core::speech::supported() || (phase == Phase::Off && (!note_page || self.note.is_none() || !config.show_button)) {
            return NewWidget::new(SizedBox::empty()).erased();
        }
        let capsule = match phase {
            Phase::Off => self.idle_capsule(&config.source),
            Phase::Loading => self.loading_capsule(),
            Phase::Listening | Phase::Paused => self.running_capsule(phase == Phase::Paused, &config.source),
        };
        Dock::new(NewWidget::new(capsule)).erased()
    }

    fn control<W: Widget + ?Sized>(&mut self, widget: NewWidget<W>, control: Control) -> NewWidget<W> {
        self.spoken.controls.push((widget.id(), control));
        widget
    }

    fn idle_capsule(&mut self, source: &str) -> Capsule {
        let label = t(if self.dictation.ready() { "dictation.start" } else { "dictation.setup" });
        let hint = format!("{}: {}", t("settings.dictation.source.label"), Source::mode_label(Source::key(source)));
        let keys = if DESKTOP { keys(&keymap::label(Scope::Global, Command::Dictate)) } else { Vec::new() };
        let choices = Source::CHOICES.len() > 1;
        let start = self.control(Segment::start(label, keys, hint, choices), Control::Toggle);
        let capsule = Capsule::idle().with(start);
        if !choices {
            return capsule;
        }
        let menu = self.control(Segment::menu(t("settings.dictation.source.label")), Control::Sources);
        capsule.divider().with(menu)
    }

    fn loading_capsule(&mut self) -> Capsule {
        let label = Label::new(&t("dictation.loading"), |t| t.text_secondary)
            .scale(Scale::Px(METRICS.font))
            .weight(METRICS.text().weight)
            .leading(Leading::Px(METRICS.text().line_height as f32))
            .nowrap();
        let cancel = self.control(NewWidget::new(RoundButton::new(Glyph::Cancel, t("common.cancel"))), Control::Toggle);
        Capsule::active().with(Signal::new(Mode::Loading, t("dictation.loading"))).with(NewWidget::new(label)).with(cancel)
    }

    fn running_capsule(&mut self, paused: bool, source: &str) -> Capsule {
        let lost: Vec<Source> = self.spoken.levels.iter().filter(|level| level.lost && !paused).map(|level| level.source).collect();
        let sources = Source::chosen(source);
        let lanes = match (sources.contains(&Source::Microphone), sources.contains(&Source::System)) {
            (true, true) => Lanes::Both,
            (false, true) => Lanes::Sound,
            _ => Lanes::Voice,
        };
        let mode = if paused { Mode::Paused } else if lost.is_empty() { Mode::Live(lanes) } else { Mode::Lost };
        let signal = Signal::new(mode, heard(&self.spoken.levels));
        self.spoken.signal = Some(Handle::of(&signal));
        let mut capsule = Capsule::active().with(signal);
        for source in lost {
            let (icon, text) = match source {
                Source::Microphone => (icons::MIC_OFF, "dictation.noMicrophone"),
                Source::System => (icons::VOLUME_OFF, "dictation.noSound"),
            };
            capsule = capsule.with(Chip::warning(icon, t(text)));
        }
        let ink: Paint = if paused { |t| t.text_tertiary } else { |t| t.text_primary };
        let (run, since) = self.spoken.clock;
        capsule = capsule.with(Clock::new(run, since, ink));
        if let Some(name) = self.spoken.away.as_ref().map(Away::name) {
            let open = self.control(Chip::link(t_with("dictation.writingTo", &[("name", &shorten(&name))])), Control::Open);
            capsule = capsule.shrinking(open);
        }
        let (glyph, label, control) = if paused { (Glyph::Resume, "dictation.resume", Control::Resume) } else { (Glyph::Pause, "dictation.pause", Control::Pause) };
        let pause = self.control(NewWidget::new(RoundButton::new(glyph, t(label))), control);
        let stop = self.control(NewWidget::new(RoundButton::new(Glyph::Stop, t("dictation.stop")).keys(Command::Dictate)), Control::Toggle);
        capsule.divider().with(pause).close(stop)
    }

    pub(in crate::app) fn refresh_dictation_controls(&mut self, root: &mut RenderRoot) {
        let Some((slot, pages)) = self.chrome.as_ref().map(|chrome| (chrome.dictation, chrome.pages)) else { return };
        let note_page = pages.get(root).is_some_and(|pages| pages.inner().active_child() == Page::Note as usize);
        let widget = self.dictation_controls(note_page);
        slot.edit(root, |mut slot| Slot::set_child(&mut slot, widget));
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
        let Some(&(_, control)) = self.spoken.controls.iter().find(|(control, _)| *control == id) else { return false };
        match control {
            Control::Toggle => self.toggle_dictation(root, "кнопка"),
            Control::Sources => self.open_dictation_sources(root, id),
            Control::Pause => self.dictation.pause(),
            Control::Resume => self.start_dictation(root),
            Control::Open => {
                if let Some(target) = self.spoken.target.clone() {
                    self.open_in(root, target, false);
                }
            }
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

fn keys(label: &str) -> Vec<String> {
    let chord = label.split(" / ").next().unwrap_or_default();
    chord.split(" + ").filter(|key| !key.is_empty()).map(|key| if key == "Shift" { "⇧".to_owned() } else { key.to_owned() }).collect()
}

fn heard(levels: &[Level]) -> String {
    levels.iter().map(|level| {
        let devices = if level.lost { t("dictation.noDevice") } else { level.devices.join(", ") };
        format!("{}: {devices}", level.source.label())
    }).collect::<Vec<_>>().join(" · ")
}
