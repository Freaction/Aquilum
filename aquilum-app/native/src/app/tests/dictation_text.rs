use super::*;
use crate::ui::editor::TextEditor;

#[test]
fn the_keyboard_cannot_commit_a_dictation_preview() {
    let mut h = Harness::new();
    h.open(h.vault.path().join("a.md"));
    h.focus_editor();
    let body = h.app.note_ids.as_ref().unwrap().body;
    let initial = h.body_text();
    body.edit(&mut h.root, |mut w| {
        TextEditor::dictate_at(&mut w, initial.len()..initial.len());
        TextEditor::preview_dictation(&mut w, "черновик");
        TextEditor::commit_compose(&mut w);
    });
    h.deliver();
    assert_eq!(h.body_text(), initial);
    h.app.persist();
    assert_eq!(std::fs::read_to_string(h.vault.path().join("a.md")).unwrap(), initial);
    body.edit(&mut h.root, |mut w| {
        TextEditor::preview_dictation(&mut w, "");
        TextEditor::insert_text(&mut w, "чистовик");
    });
    h.deliver();
    assert!(h.body_text().contains("чистовик"));
    body.edit(&mut h.root, |mut w| TextEditor::undo(&mut w, false));
    h.deliver();
    assert_eq!(h.body_text(), initial);
}

#[test]
fn closing_flushes_the_editor_and_undo_redo_survive_dictation() {
    let mut h = Harness::new();
    let path = h.vault.path().join("a.md");
    h.open(path.clone());
    let body = h.app.note_ids.as_ref().unwrap().body;
    body.edit(&mut h.root, |mut editor| TextEditor::insert_text(&mut editor, "Готовая фраза. "));
    h.deliver();
    let final_text = h.body_text();
    body.edit(&mut h.root, |mut editor| TextEditor::undo(&mut editor, false));
    h.deliver();
    assert_eq!(h.body_text(), "текст");
    body.edit(&mut h.root, |mut editor| TextEditor::undo(&mut editor, true));
    h.deliver();
    assert_eq!(h.body_text(), final_text);
    body.edit(&mut h.root, |mut editor| {
        TextEditor::dictate_at(&mut editor, final_text.len()..final_text.len());
        TextEditor::preview_dictation(&mut editor, "временный");
    });
    h.app.finish_dictation(&mut h.root);
    h.app.persist();
    assert_eq!(std::fs::read_to_string(path).unwrap(), final_text);
}

#[test]
fn simultaneous_sources_keep_separate_drafts_and_final_labels() {
    use aquilum_core::speech::Update;
    use crate::dictation::Source;
    let mut h = Harness::new();
    h.open(h.vault.path().join("a.md"));
    let body = h.app.note_ids.as_ref().unwrap().body;
    let mut drafts: super::super::dictation::text::Drafts = Default::default();
    body.edit(&mut h.root, |mut editor| {
        let end = editor.widget.len();
        TextEditor::dictate_at(&mut editor, end..end);
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::Microphone), Update::Draft("hello".into()));
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::System), Update::Draft("answer".into()));
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::Microphone), Update::Final("Hello.".into()));
        assert_eq!(drafts[1], (Some(Source::System), "answer".to_owned()));
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::System), Update::Final("Answer.".into()));
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::System), Update::Final("More.".into()));
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::Microphone), Update::Final("Bye.".into()));
    });
    h.deliver();
    let text = h.body_text();
    let (mic, system) = (Source::Microphone.label(), Source::System.label());
    assert!(text.contains(&format!("**{mic}:** Hello.\n\n**{system}:** Answer. More.\n\n**{mic}:** Bye.")), "{text}");
    assert!(drafts.iter().all(|(_, draft)| draft.is_empty()));
}

#[test]
fn a_phrase_joins_the_paragraph_of_its_source_and_a_new_source_opens_a_labeled_one() {
    use super::super::dictation::text::joined;
    use crate::dictation::Source;
    let mic = format!("**{}:** ", Source::Microphone.label());
    let system = format!("**{}:** ", Source::System.label());
    assert_eq!(joined("", Some(Source::Microphone), "Hi."), format!("{mic}Hi."));
    assert_eq!(joined("abc", Some(Source::Microphone), "Hi."), format!("\n\n{mic}Hi."));
    assert_eq!(joined("abc\n", Some(Source::Microphone), "Hi."), format!("\n{mic}Hi."));
    assert_eq!(joined("a\n\n", Some(Source::Microphone), "Hi."), format!("{mic}Hi."));
    assert_eq!(joined(&format!("\n\n{mic}Hi."), Some(Source::Microphone), "Yo."), " Yo.");
    assert_eq!(joined(&format!("\n\n{mic}Hi."), Some(Source::System), "Yo."), format!("\n\n{system}Yo."));
    assert_eq!(joined("abc", None, "Hi."), " Hi.");
    assert_eq!(joined("abc ", None, "Hi."), "Hi.");
    assert_eq!(joined("", None, "Hi."), "Hi.");
}

fn draft(h: &mut Harness, text: &str) {
    h.app.dictation.hear(crate::dictation::Phase::Listening, vec![(None, aquilum_core::speech::Update::Draft(text.to_owned()))]);
    h.app.on_dictation(&mut h.root);
}

fn body_top(h: &Harness) -> f64 {
    let body = h.app.note_ids.as_ref().unwrap().body.id();
    h.root.get_widget(body).unwrap().ctx().window_transform().translation().y
}

#[test]
fn editing_elsewhere_during_dictation_does_not_move_where_it_writes() {
    use super::dictation_away::{say, start};
    let mut h = Harness::new();
    let note = h.write_note("a.md", "первая строка\nвторая строка");
    start(&mut h, note);
    say(&mut h, "Раз.");
    let body = h.app.note_ids.as_ref().unwrap().body;
    h.focus_editor();
    body.edit(&mut h.root, |mut editor| TextEditor::select_byte_range(&mut editor, 0, 0));
    h.type_text("Новое ");
    draft(&mut h, "черновик");
    assert_eq!(h.body_text(), "Новое первая строка\nвторая строка Раз.", "черновик попал в текст или набор ушёл к диктовке");
    say(&mut h, "Два.");
    h.type_text("и ");
    assert_eq!(h.body_text(), "Новое и первая строка\nвторая строка Раз. Два.");
    assert_eq!(body.get(&h.root).unwrap().inner().selection(), "Новое и ".len().."Новое и ".len(), "каретка уехала за диктовкой");
    for _ in 0..2 {
        body.edit(&mut h.root, |mut editor| TextEditor::undo(&mut editor, false));
        h.deliver();
    }
    assert_eq!(h.body_text(), "Новое первая строка\nвторая строка Раз.", "отмена убрала не набор и не последнюю фразу");
    say(&mut h, "Три.");
    assert_eq!(h.body_text(), "Новое первая строка\nвторая строка Раз. Три.", "после отмены диктовка пишет не на своё место");
}

#[test]
fn the_title_can_be_edited_while_dictation_writes_into_the_note() {
    use super::dictation_away::{say, start};
    let mut h = Harness::new();
    let note = h.write_note("a.md", "текст");
    start(&mut h, note);
    let title = h.app.note_ids.as_ref().unwrap().title;
    h.root.handle_text_event(TextEvent::WindowFocusChange(true));
    title.focus_all(&mut h.root);
    h.type_text("Новое");
    draft(&mut h, "черновик");
    say(&mut h, "Фраза.");
    h.type_text(" имя");
    assert_eq!(h.root.focused_widget(), Some(title.id()), "диктовка забрала фокус у заголовка");
    assert_eq!(title.get(&h.root).unwrap().inner().text(), "Новое имя");
    assert_eq!(h.body_text(), "текст Фраза.");
}

#[test]
fn dictation_follows_its_text_only_while_it_is_on_screen() {
    use super::dictation_away::{say, start};
    let mut h = Harness::new();
    let text: String = (0..150).map(|i| format!("строка {i}\n")).collect();
    let note = h.write_note("long.md", &text);
    start(&mut h, note);
    let body = h.app.note_ids.as_ref().unwrap().body;
    body.edit(&mut h.root, |mut editor| TextEditor::keep_caret(&mut editor));
    h.settle();
    let watched = body_top(&h);
    for _ in 0..6 {
        say(&mut h, "Длинная фраза, которая займёт на экране целую строку и даже больше.");
        h.settle();
    }
    assert!(body_top(&h) < watched - 20.0, "экран не пошёл за текстом, который видно: {watched} → {}", body_top(&h));
    let area = h.root.get_widget(h.app.note_ids.as_ref().unwrap().scroll.id()).unwrap().ctx().bounding_box().center();
    h.scroll((area.x, area.y), 1.0, (0.0, 1500.0));
    h.settle();
    h.deliver();
    let away = body_top(&h);
    assert!(away > watched, "заметка не прокрутилась вверх");
    for _ in 0..4 {
        draft(&mut h, "черновик, который растёт и растёт");
        say(&mut h, "Ещё одна длинная фраза, которая занимает место внизу заметки.");
        h.settle();
    }
    assert_eq!(body_top(&h), away, "экран уехал к диктовке, хотя её место не видно");
}
