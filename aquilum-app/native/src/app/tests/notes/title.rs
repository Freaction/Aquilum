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
