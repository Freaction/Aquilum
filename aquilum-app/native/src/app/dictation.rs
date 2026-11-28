use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, NewWidget, WidgetId};

mod controls;
pub(super) mod text;

use super::{App, Popup};
use crate::dictation::{Level, Microphone, Phase, Progress, Source};
use crate::i18n::t;
use crate::ui::editor::TextEditor;
use crate::ui::handle::Handle;
use crate::ui::settings::schema::{DictationState, Section};
use crate::ui::widgets::{Meter, Pressed, Slot, TextButton, Variant};
use aquilum_core::speech::Update;

#[derive(Default)]
pub(super) struct Spoken {
    editor: Option<Handle<TextEditor>>,
    phase: Phase,
    error: Option<String>,
    dismiss_error: Option<WidgetId>,
    pause_button: Option<WidgetId>,
    drafts: [String; 2],
    levels: Vec<Level>,
    meters: Vec<Handle<Meter>>,
    controls: Option<(WidgetId, Option<WidgetId>)>,
    progress: Progress,
    pub(super) microphones: Vec<Microphone>,
}

impl Spoken {
    pub(super) fn track_download(&mut self, progress: Progress) {
        self.progress = progress;
    }

    pub(super) fn notice_shown(&self) -> bool {
        self.dismiss_error.is_some()
    }
}

impl App {
    pub(crate) fn finish_dictation(&mut self, root: &mut RenderRoot) {
        if self.spoken.editor.is_none() { return; }
        self.dictation.close();
        self.on_dictation(root);
        self.adopt_body(root);
        if let Some(note) = &mut self.note { note.edit(); }
        self.persist();
    }

    pub(super) fn toggle_dictation(&mut self, root: &mut RenderRoot) {
        if self.spoken.phase != Phase::Off {
            self.dictation.stop();
            return;
        }
        if !self.dictation.ready() {
            self.show_settings(root, Section::Dictation);
            return;
        }
        let Some(editor) = self.note_ids.as_ref().map(|ids| ids.body) else { return };
        if self.note.is_none() { return; }
        root.focus_on(Some(editor.id()));
        self.spoken.drafts = Default::default();
        self.spoken.editor = Some(editor);
        self.spoken.error = None;
        self.start_dictation(root);
    }

    fn start_dictation(&mut self, root: &mut RenderRoot) {
        let config = self.workspace.core.settings.get_config().dictation;
        self.dictation.start(Source::chosen(&config.source), config.microphone, self.dictation_terms());
        self.on_dictation(root);
    }

    fn dictation_terms(&self) -> Vec<String> {
        let name = self.note.as_ref().and_then(|note| note.path.file_stem()?.to_str()).unwrap_or_default();
        let text = self.text.byte_slice(..crate::rope::floor(&self.text, self.text.byte_len().min(128 * 1024))).to_string();
        let links = text.split("[[").skip(1).filter_map(|part| part.split_once("]]")).map(|(target, _)| target.split(['|', '#', '/']).last().unwrap_or_default());
        let mut terms: Vec<String> = Vec::new();
        for word in std::iter::once(name).chain(links).flat_map(|part| part.split(|c: char| !c.is_alphanumeric())) {
            if word.chars().count() >= 3 && !terms.iter().any(|term| term == word) { terms.push(word.to_owned()); }
            if terms.len() >= 32 { break; }
        }
        terms.sort_by_key(|term| !term.chars().any(|c| c.is_ascii_alphabetic()));
        terms
    }

    pub(super) fn dictation_state(&self) -> DictationState {
        DictationState {
            english: !crate::i18n::is_russian(),
            installed: self.dictation.installed(),
            progress: self.dictation.progress(),
            disk: self.dictation.disk(),
            microphones: self.dictation.microphones(),
        }
    }

    pub(super) fn on_dictation(&mut self, root: &mut RenderRoot) {
        let heard = self.dictation.take();
        let finalized = heard.updates.iter().any(|update| matches!(update, (_, Update::Final(_))));
        if let Some(editor) = self.spoken.editor {
            if self.note_ids.as_ref().is_some_and(|ids| ids.body.id() == editor.id()) {
                editor.edit(root, |mut widget| {
                    for (source, update) in heard.updates {
                        text::write(&mut widget, &mut self.spoken.drafts, source, update);
                    }
                });
            } else {
                self.dictation.stop();
            }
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
        let failed = heard.error.is_some();
        if failed {
            self.spoken.error = heard.error;
        }
        let shape = |levels: &[Level]| levels.iter().map(|level| (level.source, level.lost)).collect::<Vec<_>>();
        let reshaped = shape(&heard.levels) != shape(&self.spoken.levels);
        self.spoken.levels = heard.levels;
        if heard.phase != self.spoken.phase || failed {
            self.spoken.phase = heard.phase;
            if heard.phase == Phase::Off
                && let Some(editor) = self.spoken.editor.take()
            {
                editor.edit(root, |mut widget| TextEditor::preview_dictation(&mut widget, ""));
            }
            self.refresh_dictation_controls(root);
            self.show_dictation_error(root);
        } else if reshaped {
            self.refresh_dictation_controls(root);
        } else {
            for (meter, level) in self.spoken.meters.iter().zip(&self.spoken.levels) {
                meter.edit(root, |mut widget| Meter::set_lit(&mut widget, level.value));
            }
        }
        let (progress, microphones) = (self.dictation.progress(), self.dictation.microphones());
        if matches!(progress, Progress::Running { .. }) != matches!(self.spoken.progress, Progress::Running { .. }) {
            self.refresh_dictation_controls(root);
        }
        if progress != self.spoken.progress || microphones != self.spoken.microphones {
            (self.spoken.progress, self.spoken.microphones) = (progress, microphones);
            self.refresh_section(root, Section::Dictation);
        }
    }

    fn show_dictation_error(&mut self, root: &mut RenderRoot) {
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

    pub(super) fn on_dictation_button(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> bool {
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
            self.toggle_dictation(root);
        } else if Some(id) == source {
            self.open_dictation_sources(root, id);
        } else {
            return false;
        }
        true
    }
}
