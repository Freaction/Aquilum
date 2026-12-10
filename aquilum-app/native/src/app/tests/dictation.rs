use super::*;
use crate::ui::editor::TextEditor;
use crate::ui::settings::schema::Section;

fn placed(widget: masonry::core::WidgetRef<'_, dyn masonry::core::Widget>) -> masonry::kurbo::Rect {
    widget.ctx().window_transform().transform_rect_bbox(widget.ctx().border_box())
}

fn bounds(h: &Harness, id: masonry::core::WidgetId) -> masonry::kurbo::Rect {
    placed(h.root.get_widget(id).unwrap())
}

fn capsule(h: &Harness) -> masonry::kurbo::Rect {
    let slot = h.root.get_widget(h.app.chrome.as_ref().unwrap().dictation.id()).unwrap();
    placed(slot.children()[0].children()[0])
}

fn control(h: &Harness, which: crate::app::dictation::Control) -> masonry::kurbo::Rect {
    bounds(h, h.app.spoken.control(which).unwrap_or_else(|| panic!("{which:?}")))
}

#[test]
fn the_dictation_capsule_floats_in_the_bottom_right_corner_and_setup_opens_model_settings() {
    use crate::app::dictation::Control;
    if !aquilum_core::speech::supported() { return; }
    let mut h = Harness::new();
    h.open(h.vault.path().join("a.md"));
    h.settle();
    let canvas = bounds(&h, h.app.note_ids.as_ref().unwrap().scroll.id());
    let pill = capsule(&h);
    assert!((canvas.x1 - pill.x1 - crate::ui::tokens::size::DICTATION_INSET).abs() <= 1.0, "капсула стоит у правого края: {pill:?} in {canvas:?}");
    assert!((canvas.y1 - pill.y1 - crate::ui::tokens::size::DICTATION_INSET).abs() <= 1.0, "{pill:?} in {canvas:?}");
    assert_eq!(pill.height(), crate::ui::dictation::METRICS.idle);
    let sources = control(&h, Control::Sources);
    assert!((sources.x1 - pill.x1).abs() <= 1.0, "стрелка источника справа в капсуле");
    h.click(sources.center().x, sources.center().y);
    let Some(Popup::Menu { layer, commands }) = &h.app.popup else { panic!("source menu") };
    let pick = commands.iter().position(|item| *item == crate::app::MenuCommand::DictationSource("both")).unwrap();
    h.act(*layer, crate::ui::menu::MenuChoice::Item(pick));
    assert_eq!(h.config().dictation.source, "both");
    let start = control(&h, Control::Toggle);
    h.click(start.center().x, start.center().y);
    assert!(matches!(&h.app.popup, Some(Popup::Settings { dialog, .. }) if dialog.section == Section::Dictation));
}

#[test]
fn the_running_capsule_has_its_buttons_under_the_pointer_and_lets_clicks_through_beside_it() {
    use crate::app::dictation::Control;
    let mut h = Harness::new();
    let note = h.vault.path().join("a.md");
    super::dictation_away::start(&mut h, note);
    h.settle();
    let pill = capsule(&h);
    assert_eq!(pill.height(), crate::ui::dictation::METRICS.height);
    for which in [Control::Pause, Control::Toggle] {
        let id = h.app.spoken.control(which).unwrap();
        let center = bounds(&h, id).center();
        assert!(pill.contains(center), "{which:?} внутри капсулы");
        assert_eq!(h.root.get_layer_root(0).find_widget_under_pointer(center).map(|w| w.id()), Some(id), "{which:?} под указателем");
    }
    let body = h.app.note_ids.as_ref().unwrap().body.id();
    h.root.focus_on(None);
    h.click(pill.x0 - 24.0, pill.center().y);
    assert_eq!(h.root.focused_widget(), Some(body), "клик рядом с капсулой попадает в текст");
    h.app.dictation.hear(crate::dictation::Phase::Paused, Vec::new());
    h.app.on_dictation(&mut h.root);
    assert!(h.app.spoken.control(Control::Resume).is_some() && h.app.spoken.control(Control::Pause).is_none(), "на паузе кнопка «Продолжить»");
}

#[test]
fn a_lost_microphone_shows_a_chip_and_the_other_note_chip_opens_the_dictated_note() {
    use crate::app::dictation::Control;
    use crate::dictation::{Level, Source};
    let mut h = Harness::new();
    let (a, b) = (h.vault.path().join("a.md"), h.write_note("b.md", "другая"));
    super::dictation_away::start(&mut h, a.clone());
    h.app.dictation.level(vec![Level { source: Source::Microphone, value: 0, lost: true, devices: Vec::new() }]);
    h.app.on_dictation(&mut h.root);
    let slot = h.root.get_widget(h.app.chrome.as_ref().unwrap().dictation.id()).unwrap();
    let chips = slot.children()[0].children()[0].children().into_iter().filter(|child| child.downcast::<crate::ui::dictation::Chip>().is_some()).count();
    assert_eq!(chips, 1, "плашка «Нет микрофона»");
    h.open(b);
    h.settle();
    let open = control(&h, Control::Open);
    assert!(capsule(&h).contains(open.center()));
    h.click(open.center().x, open.center().y);
    assert!(h.app.note.as_ref().is_some_and(|note| note.is(&a)), "плашка открывает заметку, в которую идёт диктовка");
}

#[test]
fn the_running_capsule_floats_over_the_graph_and_the_reader_and_leads_back_to_its_note() {
    use crate::app::dictation::Control;
    let mut h = Harness::new();
    let note = h.write_note("a.md", "текст");
    super::dictation_away::start(&mut h, note.clone());
    h.app.open_graph(&mut h.root);
    h.settle();
    assert!(h.app.spoken.control(Control::Toggle).is_some(), "на графе видна капсула со стопом");
    let open = control(&h, Control::Open);
    h.click(open.center().x, open.center().y);
    assert!(h.app.note.as_ref().is_some_and(|shown| shown.is(&note)), "с графа плашка ведёт в заметку");
    let file = h.vault.path().join("книга.fb2");
    std::fs::write(&file, crate::reader::tests::sample_fb2()).unwrap();
    h.app.open_reader(&mut h.root, crate::app::reader::Opening { file, page: None, quote: None });
    h.settle();
    let book = bounds(&h, h.app.reader.as_ref().expect("читалка не открылась").view.id());
    assert!(book.contains(capsule(&h).center()), "капсула лежит поверх книги");
    let open = control(&h, Control::Open);
    h.click(open.center().x, open.center().y);
    assert!(h.app.note.as_ref().is_some_and(|shown| shown.is(&note)), "из читалки плашка ведёт в заметку");
    h.app.dictation.hear(crate::dictation::Phase::Off, Vec::new());
    h.app.on_dictation(&mut h.root);
    h.app.open_graph(&mut h.root);
    assert!(h.app.spoken.control(Control::Toggle).is_none(), "без записи на графе капсулы нет");
}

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
        let end = editor.widget.len();
        TextEditor::dictate_at(&mut editor, end..end);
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
