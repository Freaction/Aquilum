use super::*;
use crate::ui::editor::TextEditor;
use crate::ui::settings::schema::Section;

#[test]
fn dictation_control_is_inside_the_canvas_and_setup_opens_model_settings() {
    if !aquilum_core::speech::supported() { return; }
    let mut h = Harness::new();
    h.open(h.vault.path().join("a.md"));
    h.settle();
    let ids = h.app.note_ids.as_ref().unwrap();
    let bounds = |id| h.root.get_widget(id).unwrap().ctx().bounding_box();
    let (button, canvas) = (bounds(ids.dictation.id()), bounds(ids.scroll.id()));
    assert!(button.width() < canvas.width() && button.height() < 90.0, "{button:?} in {canvas:?}");
    assert!((canvas.x1 - button.x1).abs() <= 1.0 && (canvas.y1 - button.y1).abs() <= 1.0);
    let mid = button.center();
    h.click(button.x1 - 28.0, mid.y);
    let Some(Popup::Menu { layer, commands }) = &h.app.popup else { panic!("source menu") };
    let pick = commands.iter().position(|item| *item == crate::app::MenuCommand::DictationSource("both")).unwrap();
    h.act(*layer, crate::ui::menu::MenuChoice::Item(pick));
    assert_eq!(h.config().dictation.source, "both");
    h.click(mid.x, mid.y);
    assert!(matches!(&h.app.popup, Some(Popup::Settings { dialog, .. }) if dialog.section == Section::Dictation));
}

#[test]
fn the_keyboard_cannot_commit_a_dictation_preview() {
    let mut h = Harness::new();
    h.open(h.vault.path().join("a.md"));
    h.focus_editor();
    let body = h.app.note_ids.as_ref().unwrap().body;
    let initial = h.body_text();
    body.edit(&mut h.root, |mut w| {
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
    body.edit(&mut h.root, |mut editor| TextEditor::preview_dictation(&mut editor, "временный"));
    h.app.finish_dictation(&mut h.root);
    h.app.persist();
    assert_eq!(std::fs::read_to_string(path).unwrap(), final_text);
}

#[test]
fn refreshing_dictation_settings_keeps_an_open_microphone_menu_valid() {
    use crate::ui::settings::{Binding, controls::Changed};
    let mut h = Harness::new();
    h.app.show_settings(&mut h.root, Section::Dictation);
    h.settle();
    let button = h.binding("microphone", |binding| matches!(binding, Binding::Dropdown { .. }));
    h.act(button, Changed::OpenMenu(masonry::kurbo::Rect::new(500.0, 200.0, 700.0, 240.0)));
    let Some(Popup::Settings { menu: Some(menu), .. }) = &h.app.popup else { panic!("menu not open") };
    let layer = menu.layer;
    h.app.refresh_section(&mut h.root, Section::Dictation);
    assert!(h.root.has_widget(button), "refresh removed the open menu's button");
    h.act(layer, crate::ui::menu::MenuChoice::Item(0));
    assert!(matches!(h.app.popup, Some(Popup::Settings { menu: None, .. })));
}

#[test]
fn simultaneous_sources_keep_separate_drafts_and_final_labels() {
    use aquilum_core::speech::Update;
    use crate::dictation::Source;
    let mut h = Harness::new();
    h.open(h.vault.path().join("a.md"));
    let body = h.app.note_ids.as_ref().unwrap().body;
    let mut drafts = Default::default();
    body.edit(&mut h.root, |mut editor| {
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::Microphone), Update::Draft("hello".into()));
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::System), Update::Draft("answer".into()));
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::Microphone), Update::Final("Hello.".into()));
        assert_eq!(drafts[1], "answer");
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::System), Update::Final("Answer.".into()));
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::System), Update::Final("More.".into()));
        super::super::dictation::text::write(&mut editor, &mut drafts, Some(Source::Microphone), Update::Final("Bye.".into()));
    });
    h.deliver();
    let text = h.body_text();
    let (mic, system) = (Source::Microphone.label(), Source::System.label());
    assert!(text.contains(&format!("**{mic}:** Hello.\n\n**{system}:** Answer. More.\n\n**{mic}:** Bye.")), "{text}");
    assert!(drafts.iter().all(String::is_empty));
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

#[test]
fn quick_dictation_without_a_model_offers_the_download_instead_of_an_empty_note() {
    let mut h = Harness::new();
    let a = h.vault.path().join("a.md");
    h.open(a.clone());
    h.quick_note(true);
    assert!(h.app.note.as_ref().is_some_and(|note| note.is(&a)));
    assert!(!h.vault.path().join("Без названия.md").exists(), "пустая заметка создана без модели");
    if aquilum_core::speech::supported() {
        assert!(matches!(&h.app.popup, Some(Popup::Settings { dialog, .. }) if dialog.section == Section::Dictation));
    }
}
