use std::path::PathBuf;
use std::time::{Duration, Instant};

use masonry::app::RenderRoot;
use masonry::core::WidgetId;

mod away;
mod controls;
#[cfg(test)]
pub(super) use controls::Control;
pub(super) mod text;

use super::{App, Popup};
use crate::dictation::{AudioDevices, Chosen, Level, Notice, Phase, Progress, Source};
use crate::ui::editor::TextEditor;
use crate::ui::handle::Handle;
use crate::ui::settings::schema::{DictationState, Section};
use crate::ui::dictation::Signal;
use aquilum_core::speech::Update;

/// Диктовка идёт в заметку `target` и останавливается только кнопкой «Стоп»:
/// с другой заметки на экране фразы дописываются в неё в фоне (`away`).
#[derive(Default)]
pub(super) struct Spoken {
    target: Option<PathBuf>,
    attached: Option<WidgetId>,
    away: Option<away::Away>,
    phase: Phase,
    error: Option<String>,
    dismiss_error: Option<WidgetId>,
    drafts: [String; 2],
    levels: Vec<Level>,
    signal: Option<Handle<Signal>>,
    controls: Vec<(WidgetId, controls::Control)>,
    clock: (Duration, Option<Instant>),
    progress: Progress,
    pub(super) devices: AudioDevices,
}

impl Spoken {
    pub(super) fn track_download(&mut self, progress: Progress) {
        self.progress = progress;
    }

    pub(super) fn notice_shown(&self) -> bool {
        self.dismiss_error.is_some()
    }

    pub(super) fn active(&self) -> bool {
        self.phase != Phase::Off
    }

    fn time(&mut self, phase: Phase) {
        let (run, since) = &mut self.clock;
        match phase {
            Phase::Listening => {
                since.get_or_insert_with(Instant::now);
            }
            Phase::Loading | Phase::Paused => {
                if let Some(start) = since.take() {
                    *run += start.elapsed();
                }
            }
            Phase::Off => self.clock = Default::default(),
        }
    }

    #[cfg(test)]
    pub(super) fn control(&self, which: Control) -> Option<WidgetId> {
        self.controls.iter().find(|(_, control)| *control == which).map(|(id, _)| *id)
    }

    #[cfg(any(target_os = "android", test))]
    pub(super) fn target(&self) -> Option<PathBuf> {
        self.target.clone()
    }
}

impl App {
    pub(crate) fn finish_dictation(&mut self, root: &mut RenderRoot) {
        if self.spoken.target.is_none() { return; }
        let shown = self.dictation_editor().is_some();
        self.dictation.close();
        self.on_dictation(root);
        if shown {
            self.adopt_body(root);
            if let Some(note) = &mut self.note { note.edit(); }
        }
        self.persist();
    }

    pub(super) fn toggle_dictation(&mut self, root: &mut RenderRoot, by: &str) {
        if self.spoken.phase != Phase::Off {
            report!("диктовка: «Стоп» — {by}");
            self.dictation.stop();
            return;
        }
        if !self.dictation.ready() {
            self.show_settings(root, Section::Dictation);
            return;
        }
        let Some(editor) = self.note_ids.as_ref().map(|ids| ids.body).filter(|_| self.note.is_some()) else { return };
        root.focus_on(Some(editor.id()));
        self.spoken.error = None;
        self.attach_dictation(root, editor);
        self.start_dictation(root);
    }

    pub(super) fn attach_dictation(&mut self, root: &mut RenderRoot, editor: Handle<TextEditor>) {
        self.spoken.drafts = Default::default();
        (self.spoken.target, self.spoken.attached) = (self.note.as_ref().map(|note| note.path.clone()), Some(editor.id()));
        editor.edit(root, |mut widget| {
            let at = widget.widget.selection().end;
            TextEditor::dictate_at(&mut widget, at);
        });
    }

    fn start_dictation(&mut self, root: &mut RenderRoot) {
        let source = self.workspace.core.settings.get_config().dictation.source;
        let name = self.note.as_ref().and_then(|note| note.path.file_stem()?.to_str()).unwrap_or_default();
        let terms = self.spoken.away.as_ref().map_or_else(|| text::terms(name, &self.text), away::Away::terms);
        self.dictation.start(Source::chosen(&source), self.chosen_devices(), terms);
        self.on_dictation(root);
    }

    pub(super) fn chosen_devices(&self) -> Chosen {
        let config = self.workspace.core.settings.get_config().dictation;
        Chosen { microphone: config.microphone, playback: config.playback }
    }

    pub(super) fn dictation_state(&self) -> DictationState {
        DictationState {
            english: !crate::i18n::is_russian(),
            installed: self.dictation.installed(),
            progress: self.dictation.progress(),
            disk: self.dictation.disk(),
            devices: self.dictation.audio_devices(),
        }
    }

    /// Редактор заметки с диктовкой, если она сейчас на экране: тот же виджет (заметку могли переименовать)
    /// или та же заметка в новом редакторе (страницу пересобрали или к ней вернулись).
    fn dictation_editor(&self) -> Option<Handle<TextEditor>> {
        let (body, target) = (self.note_ids.as_ref()?.body, self.spoken.target.as_deref()?);
        (Some(body.id()) == self.spoken.attached || self.note.as_ref().is_some_and(|note| note.is(target))).then_some(body)
    }

    pub(super) fn on_dictation(&mut self, root: &mut RenderRoot) {
        let heard = self.dictation.take();
        let editor = self.dictation_editor();
        if editor.is_some() && let Some(note) = &self.note {
            self.spoken.target = Some(note.path.clone());
        }
        if editor.map(|editor| editor.id()) != self.spoken.attached {
            self.spoken.drafts = Default::default();
            self.spoken.attached = editor.map(|editor| editor.id());
        }
        let finals = heard.updates.iter().any(|update| matches!(update, (_, Update::Final(_))));
        if finals && editor.is_none() && self.spoken.away.is_none() {
            self.reopen_dictation_note();
        }
        let finalized = editor.is_some() && finals;
        match (editor, &mut self.spoken.away) {
            (Some(editor), _) => {
                editor.edit(root, |mut widget| {
                    for (source, update) in heard.updates {
                        text::write(&mut widget, &mut self.spoken.drafts, source, update);
                    }
                });
            }
            (None, Some(away)) => away.hear(heard.updates),
            (None, None) => {}
        }
        if finalized {
            let before = self.text.clone();
            self.adopt_body(root);
            if let Some(note) = &mut self.note {
                let change = crate::rope::changed(&before, &self.text);
                note.touch(change.at..change.at + change.removed, change.inserted);
                note.edit();
            }
            self.persist();
        }
        if let Some(notice) = heard.notice {
            match notice {
                Notice::Show(text) => self.spoken.error = Some(text),
                Notice::Hide(text) => { self.spoken.error.take_if(|shown| *shown == text); }
            }
            self.show_dictation_error(root);
        }
        let failed = heard.error.is_some();
        if failed {
            self.spoken.error = heard.error;
        }
        let shape = |levels: &[Level]| levels.iter().map(|level| (level.source, level.lost, level.devices.clone())).collect::<Vec<_>>();
        let reshaped = shape(&heard.levels) != shape(&self.spoken.levels);
        self.spoken.levels = heard.levels;
        if heard.phase != self.spoken.phase || failed {
            self.spoken.phase = heard.phase;
            self.spoken.time(heard.phase);
            crate::system::keep_screen_on(heard.phase != Phase::Off);
            if heard.phase == Phase::Off {
                if let Some(editor) = editor { editor.edit(root, |mut widget| TextEditor::end_dictation(&mut widget)); }
                self.release_dictation();
            }
            self.refresh_dictation_controls(root);
            self.show_dictation_error(root);
        } else if reshaped {
            self.refresh_dictation_controls(root);
        } else if let Some(signal) = self.spoken.signal {
            let level = |source| self.spoken.levels.iter().find(|level| level.source == source).map_or(0, |level| level.value);
            let (voice, sound) = (level(Source::Microphone), level(Source::System));
            signal.edit(root, |mut widget| Signal::hear(&mut widget, voice, sound));
        }
        let (progress, devices) = (self.dictation.progress(), self.dictation.audio_devices());
        if matches!(progress, Progress::Running { .. }) != matches!(self.spoken.progress, Progress::Running { .. }) {
            self.refresh_dictation_controls(root);
        }
        if progress != self.spoken.progress || devices != self.spoken.devices {
            (self.spoken.progress, self.spoken.devices) = (progress, devices);
            self.refresh_section(root, Section::Dictation);
        }
    }
}
