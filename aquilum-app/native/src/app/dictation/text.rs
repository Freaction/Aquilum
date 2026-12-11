use super::App;
use crate::dictation::Source;
use crate::ui::editor::TextEditor;
use aquilum_core::speech::Update;
use masonry::app::RenderRoot;
use masonry::core::WidgetMut;

pub(in crate::app) type Drafts = [(Option<Source>, String); 2];

pub(in crate::app) fn track(drafts: &mut Drafts, source: Option<Source>, update: Update) -> Option<String> {
    let lane = &mut drafts[usize::from(source == Some(Source::System))];
    match update {
        Update::Draft(text) => {
            *lane = (source, text);
            None
        }
        Update::Final(text) => {
            lane.1.clear();
            Some(text)
        }
    }
}

pub(in crate::app) fn write(editor: &mut WidgetMut<'_, TextEditor>, drafts: &mut Drafts, source: Option<Source>, update: Update) {
    if let Some(text) = track(drafts, source, update).filter(|text| !text.is_empty())
        && let Some(before) = before(editor)
    {
        TextEditor::dictate(editor, &joined(&before, source, &text));
    }
    let Some(mut context) = before(editor) else { return };
    let mut preview = String::new();
    for (source, text) in drafts.iter().filter(|(_, text)| !text.is_empty()) {
        let piece = joined(&context, *source, text);
        context.push_str(&piece);
        preview.push_str(&piece);
    }
    TextEditor::preview_dictation(editor, &preview);
}

fn before(editor: &WidgetMut<'_, TextEditor>) -> Option<String> {
    Some(context(&editor.widget.rope(), editor.widget.dictation_place()?.start))
}

/// Строка до `at` и два байта перед ней: по ним `joined` решает, нужна ли подпись источника.
pub(in crate::app) fn context(rope: &crop::Rope, at: usize) -> String {
    let line = rope.byte_of_line(rope.line_of_byte(at));
    rope.byte_slice(crate::rope::floor(rope, line.saturating_sub(2))..at).to_string()
}

pub(in crate::app) fn joined(before: &str, source: Option<Source>, text: &str) -> String {
    let line = before.rsplit('\n').next().unwrap_or_default();
    match source.map(|source| format!("**{}:** ", source.label())) {
        Some(label) if !line.starts_with(&label) => {
            let breaks = if before.is_empty() { 2 } else { before.chars().rev().take_while(|&c| c == '\n').count().min(2) };
            format!("{}{label}{text}", &"\n\n"[breaks..])
        }
        _ if before.chars().next_back().is_some_and(|c| !c.is_whitespace()) => format!(" {text}"),
        _ => text.to_owned(),
    }
}

/// Подсказки распознавателю: слова от 3 букв из имени заметки и её вики-ссылок, латиница вперёд.
pub(in crate::app) fn terms(name: &str, text: &crop::Rope) -> Vec<String> {
    let text = text.byte_slice(..crate::rope::floor(text, text.byte_len().min(128 * 1024))).to_string();
    let links = text.split("[[").skip(1).filter_map(|part| part.split_once("]]")).map(|(target, _)| target.split(['|', '#', '/']).last().unwrap_or_default());
    let mut terms: Vec<String> = Vec::new();
    for word in std::iter::once(name).chain(links).flat_map(|part| part.split(|c: char| !c.is_alphanumeric())) {
        if word.chars().count() >= 3 && !terms.iter().any(|term| term == word) { terms.push(word.to_owned()); }
        if terms.len() >= 32 { break; }
    }
    terms.sort_by_key(|term| !term.chars().any(|c| c.is_ascii_alphabetic()));
    terms
}

impl App {
    pub(super) fn hold_dictation(&mut self, root: &mut RenderRoot, pause: bool) {
        if pause { self.dictation.pause() } else { self.dictation.stop() }
        let drafts = std::mem::take(&mut self.spoken.drafts).into_iter().filter(|(_, said)| !said.is_empty());
        let kept = drafts.map(|(source, said)| (source, Update::Final(said))).collect();
        self.write_heard(root, kept);
        self.on_dictation(root);
    }

    pub(super) fn write_heard(&mut self, root: &mut RenderRoot, updates: Vec<(Option<Source>, Update)>) {
        let editor = self.dictation_editor();
        let finals = updates.iter().any(|update| matches!(update, (_, Update::Final(_))));
        if finals && editor.is_none() && self.spoken.away.is_none() {
            self.reopen_dictation_note();
        }
        match (editor, &mut self.spoken.away) {
            (Some(editor), _) => {
                editor.edit(root, |mut widget| {
                    for (source, update) in updates {
                        write(&mut widget, &mut self.spoken.drafts, source, update);
                    }
                });
            }
            (None, Some(away)) => away.hear(updates, &mut self.spoken.drafts),
            (None, None) => {}
        }
    }
}
