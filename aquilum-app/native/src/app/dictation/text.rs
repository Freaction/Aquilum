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
            TextEditor::preview_dictation(editor, "");
            if !text.is_empty() {
                TextEditor::insert_text(editor, &joined(&before_caret(editor), source, &text));
            }
        }
    }
    let mut context = before_caret(editor);
    let mut preview = String::new();
    for (lane, text) in drafts.iter().enumerate().filter(|(_, text)| !text.is_empty()) {
        let piece = joined(&context, source.map(|_| LANES[lane]), text);
        context.push_str(&piece);
        preview.push_str(&piece);
    }
    TextEditor::preview_dictation(editor, &preview);
}

fn before_caret(editor: &WidgetMut<'_, TextEditor>) -> String {
    let rope = editor.widget.rope();
    let at = editor.widget.selection().start;
    let line = rope.byte_of_line(rope.line_of_byte(at));
    rope.byte_slice(crate::rope::floor(&rope, line.saturating_sub(2))..at).to_string()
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
