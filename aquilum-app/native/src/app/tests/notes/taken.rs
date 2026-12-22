use super::*;
use crate::i18n::t;
use crate::test_dir::tip_frame;
use crate::ui::editor::TextEditor;
use crate::ui::handle::Handle;

fn vault() -> (Harness, std::path::PathBuf) {
    let mut h = Harness::new();
    let note = h.write_note("Заметка.md", "свой текст");
    let other = h.write_note("Занято.md", "чужой текст");
    for folder in ["Папка.md", "Соседняя"] {
        std::fs::create_dir(h.vault.path().join(folder)).unwrap();
    }
    h.write_note("Соседняя/Далеко.md", "");
    h.app.tree.paths_changed(&mut h.root, &[note.clone(), other]);
    h.open(note.clone());
    h.root.handle_text_event(TextEvent::WindowFocusChange(true));
    (h, note)
}

fn title(h: &Harness) -> Handle<TextEditor> {
    h.app.note_ids.as_ref().unwrap().title
}

fn enter(h: &mut Harness) {
    h.key(Key::Named(NamedKey::Enter), Modifiers::empty());
}

fn typed(h: &mut Harness, field: Handle<TextEditor>, name: &str) {
    field.focus_all(&mut h.root);
    h.type_text(name);
}

fn text(h: &Harness, field: Handle<TextEditor>) -> String {
    field.get(&h.root).expect("поле имени закрылось").inner().text()
}

fn warned(h: &mut Harness) -> Option<String> {
    tip_frame(&mut h.root, &h.signals).0.map(|(text, _)| text)
}

fn untouched(h: &Harness, note: &std::path::Path) {
    crate::disk::wait();
    assert_eq!(std::fs::read_to_string(note).unwrap(), "свой текст");
    assert_eq!(std::fs::read_to_string(h.vault.path().join("Занято.md")).unwrap(), "чужой текст");
}

#[test]
fn a_taken_title_is_reported_while_typing_and_enter_keeps_the_text() {
    let (mut h, note) = vault();
    let field = title(&h);
    typed(&mut h, field, "Занят");
    assert_eq!(warned(&mut h), None, "свободное имя названо занятым");
    h.type_text("о");
    assert_eq!(warned(&mut h), Some(t("common.nameTaken")), "о занятом имени не сказано при вводе");
    enter(&mut h);
    assert_eq!(text(&h, field), "Занято", "Enter сбросил введённое имя");
    assert_eq!(h.root.focused_widget(), Some(field.id()), "Enter увёл из заголовка");
    untouched(&h, &note);

    h.type_text(" 2");
    let (shown, removed) = tip_frame(&mut h.root, &h.signals);
    assert!(shown.is_none() && removed, "предупреждение осталось у свободного имени");
    enter(&mut h);
    let renamed = note.with_file_name("Занято 2.md");
    assert!(h.wait_for(|h| h.app.shows(&renamed) && renamed.exists()), "свободное имя не принято");
}

#[test]
fn every_name_that_lands_on_an_existing_file_is_taken_and_the_own_name_is_not() {
    let (mut h, note) = vault();
    let field = title(&h);
    let same_case = cfg!(any(windows, target_os = "macos"));
    let cases = [
        ("Занято", true),
        ("  Занято  ", true),
        ("Занято.", true),
        ("Занято?", true),
        ("За/нято", false),
        ("занято", same_case),
        ("ЗАНЯТО", same_case),
        ("Папка", true),
        ("Далеко", false),
        ("Заметка", false),
        ("заметка", false),
        ("Заметка ", false),
        ("Занято.md", false),
        ("a", true),
        ("аб", false),
        ("...", false),
    ];
    for (name, taken) in cases {
        typed(&mut h, field, name);
        let shown = warned(&mut h).is_some();
        assert_eq!(shown, taken, "{name:?}");
        typed(&mut h, field, "Свободно");
        tip_frame(&mut h.root, &h.signals);
    }
    untouched(&h, &note);
}

#[test]
fn leaving_a_taken_title_brings_the_old_name_back_and_hides_the_warning() {
    let (mut h, note) = vault();
    let field = title(&h);
    typed(&mut h, field, "Занято");
    let (_, layer) = tip_frame(&mut h.root, &h.signals).0.expect("о занятом имени не сказано");
    h.focus_editor();
    h.deliver();
    assert_eq!(text(&h, field), "Заметка");
    assert!(!h.root.has_widget(layer), "предупреждение осталось без поля ввода");
    assert!(h.app.shows(&note));
    untouched(&h, &note);
}

#[test]
fn only_the_letter_case_of_a_title_can_be_changed() {
    let (mut h, note) = vault();
    let field = title(&h);
    typed(&mut h, field, "ЗАМЕТКА");
    assert_eq!(warned(&mut h), None);
    enter(&mut h);
    crate::disk::wait();
    let names: Vec<String> = std::fs::read_dir(note.parent().unwrap()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(names.contains(&"ЗАМЕТКА.md".to_owned()), "{names:?}");
}

#[test]
fn a_name_taken_after_typing_is_still_caught_by_enter() {
    let (mut h, note) = vault();
    let field = title(&h);
    typed(&mut h, field, "Новое");
    assert_eq!(warned(&mut h), None);
    h.write_note("Новое.md", "пришло из синхронизации");
    enter(&mut h);
    assert_eq!(text(&h, field), "Новое");
    assert!(warned(&mut h).is_some());
    untouched(&h, &note);
}

#[test]
fn a_taken_name_keeps_the_tab_field_open_until_it_is_fixed_or_left() {
    let (mut h, note) = vault();
    h.app.start_tab_rename(&mut h.root, &note);
    let field = h.app.rename_field.unwrap();
    typed(&mut h, field, "Занято");
    assert_eq!(warned(&mut h), Some(t("common.nameTaken")));
    enter(&mut h);
    assert_eq!(text(&h, field), "Занято", "Enter закрыл поле во вкладке");
    let new_tab = h.app.chrome.as_ref().unwrap().tab_strip.id();
    let active = h.app.tabs.active_id();
    h.act(new_tab, crate::ui::titlebar::TitlebarAction::Select(active));
    assert!(h.app.rename_field.is_none(), "нажатие мимо не закрыло поле");
    assert_eq!(h.app.tabs.active().path(), Some(note.as_path()));
    untouched(&h, &note);

    h.app.start_tab_rename(&mut h.root, &note);
    let field = h.app.rename_field.unwrap();
    typed(&mut h, field, "Свободно");
    enter(&mut h);
    let renamed = note.with_file_name("Свободно.md");
    assert!(h.wait_for(|_| renamed.exists()));
}

#[test]
fn a_taken_name_keeps_the_tree_field_open_until_it_is_fixed_or_left() {
    let (mut h, note) = vault();
    h.app.tree.start_rename(&mut h.root, note.clone());
    let field = h.app.tree.rename_field().unwrap();
    typed(&mut h, field, "Занято");
    assert_eq!(warned(&mut h), Some(t("common.nameTaken")));
    enter(&mut h);
    assert_eq!(text(&h, field), "Занято", "Enter закрыл поле в дереве");
    let row = h.app.tree.row_id("Занято").unwrap();
    let at = h.root.get_widget(row).unwrap().ctx().bounding_box().center();
    h.click(at.x, at.y);
    assert_eq!(h.app.tree.renaming(), None, "нажатие мимо не закрыло поле");
    assert!(h.app.tree.row_id("Заметка").is_some(), "в дереве осталось несуществующее имя");
    untouched(&h, &note);

    h.app.tree.start_rename(&mut h.root, note.clone());
    let field = h.app.tree.rename_field().unwrap();
    typed(&mut h, field, "Свободно");
    enter(&mut h);
    let renamed = note.with_file_name("Свободно.md");
    assert!(h.wait_for(|_| renamed.exists()));
}
