use crate::dictation::Source;
use crate::ui::editor::TextEditor;
use aquilum_core::speech::Update;
use masonry::core::WidgetMut;

const LANES: [Source; 2] = [Source::Microphone, Source::System];

pub(in crate::app) fn write(editor: &mut WidgetMut<'_, TextEditor>, drafts: &mut [String; 2], source: Option<Source>, update: Update) {
    let lane = usize::from(source == Some(Source::System));
    match update {
        Update::Draft(text) => drafts[lane] = text,
        Update::Final(text) => {
            drafts[lane].clear();
            if let Some(before) = before(editor).filter(|_| !text.is_empty()) {
                TextEditor::dictate(editor, &joined(&before, source, &text));
            }
        }
    }
    let Some(mut context) = before(editor) else { return };
    let mut preview = String::new();
    for (lane, text) in drafts.iter().enumerate().filter(|(_, text)| !text.is_empty()) {
        let piece = joined(&context, source.map(|_| LANES[lane]), text);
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
