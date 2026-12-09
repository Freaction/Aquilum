use super::*;

#[test]
fn a_dated_title_typed_key_by_key_renames_the_note_whole() {
    let mut h = Harness::new();
    h.open(h.vault.path().join("a.md"));
    assert!(h.app.new_note(&mut h.root));
    h.parked();
    let title = h.app.note_ids.as_ref().unwrap().title;
    h.root.handle_text_event(TextEvent::WindowFocusChange(true));
    title.focus_all(&mut h.root);
    h.type_text("Выгрузка 29.11.2026");
    assert_eq!(title.get(&h.root).unwrap().inner().text(), "Выгрузка 29.11.2026");
    h.key(Key::Named(NamedKey::Enter), Modifiers::empty());
    let renamed = h.vault.path().join("Выгрузка 29.11.2026.md");
    assert!(h.wait_for(|h| h.app.shows(&renamed)), "заметка не переименована в {renamed:?}");
    assert_eq!(h.app.note_ids.as_ref().unwrap().title.get(&h.root).unwrap().inner().text(), "Выгрузка 29.11.2026");
}

#[test]
fn renaming_an_open_note_with_unsaved_text_moves_the_tab_title_and_text() {
    for from_tree in [false, true] {
        let mut h = editing("начало", &[NamedKey::End]);
        let old = h.app.note.as_ref().unwrap().path.clone();
        h.type_text(" и правка");
        let renamed = old.with_file_name("Новое имя.md");
        if from_tree {
            h.app.tree.paths_changed(&mut h.root, std::slice::from_ref(&old));
            h.app.tree.start_rename(&mut h.root, old.clone());
            h.type_text("Новое имя");
            h.key(Key::Named(NamedKey::Enter), Modifiers::empty());
        } else {
            let ids = h.app.note_ids.as_ref().unwrap();
            h.act(ids.title.id(), crate::ui::editor::TextAction::Entered("Новое имя".into()));
        }
        assert!(h.wait_for(|h| h.app.shows(&renamed) && renamed.exists()), "заметка не переименована (из дерева: {from_tree})");
        h.save_now();
        assert_eq!(std::fs::read_to_string(&renamed).unwrap(), "начало и правка", "правка потерялась (из дерева: {from_tree})");
        assert!(!old.exists(), "старый файл остался (из дерева: {from_tree})");
        assert_eq!(h.app.tabs.active().path(), Some(renamed.as_path()));
        assert!(h.app.title().contains("Новое имя"), "заголовок окна: {} (из дерева: {from_tree})", h.app.title());
    }
}

#[test]
fn switching_to_another_vault_keeps_unsaved_text_of_the_open_note() {
    let mut h = editing("начало", &[NamedKey::End]);
    let note = h.app.note.as_ref().unwrap().path.clone();
    h.type_text(" и правка");
    let other = crate::test_dir::tempdir();
    h.app.switch_workspace(&mut h.root, other.path().to_path_buf());
    assert!(aquilum_core::search::paths::same_path(h.app.tree.root().unwrap(), other.path()), "база не переключилась");
    h.save_now();
    crate::disk::wait();
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "начало и правка");
}

#[test]
fn enter_in_the_title_moves_to_the_start_of_the_text_and_keeps_the_keyboard() {
    let mut h = Harness::new();
    let note = h.write_note("a.md", "первая строка\nвторая строка");
    h.open(note);
    let ids = h.app.note_ids.as_ref().unwrap();
    let (title, body) = (ids.title, ids.body);
    body.edit(&mut h.root, |mut editor| crate::ui::editor::TextEditor::select_byte_range(&mut editor, 20, 20));
    h.root.handle_text_event(TextEvent::WindowFocusChange(true));
    title.focus_all(&mut h.root);
    assert!(!h.app.take_keyboard(), "клавиатуру просили ещё до Enter");
    h.type_text("Имя");
    h.key(Key::Named(NamedKey::Enter), Modifiers::empty());
    let body = h.app.note_ids.as_ref().unwrap().body;
    assert_eq!(h.root.focused_widget(), Some(body.id()), "Enter в заголовке не перевёл в текст");
    assert_eq!(body.get(&h.root).unwrap().inner().selection(), 0..0, "каретка не в начале текста");
    assert!(h.app.take_keyboard(), "клавиатура не вызвана для текста");
    h.type_text("Сверху ");
    assert!(h.body_text().starts_with("Сверху первая строка"), "{}", h.body_text());
}
