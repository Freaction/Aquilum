use super::*;
use crate::app::MenuCommand;
use crate::app::note_page::menu::NoteCommand;

fn loose_book(h: &Harness) -> std::path::PathBuf {
    std::fs::create_dir_all(h.vault.path().join("Files")).unwrap();
    let file = h.vault.path().join("Files").join("Война и мир.fb2");
    std::fs::write(&file, sample_fb2()).unwrap();
    file
}

pub(super) fn read_from_tree(h: &mut Harness, file: &std::path::Path) {
    h.app.open_in(&mut h.root, file.to_path_buf(), false);
    h.deliver();
    let _ = h.root.redraw();
    h.deliver();
}

#[test]
fn a_book_from_the_tree_reads_in_the_current_tab_and_gets_its_note_from_the_menu() {
    let mut h = Harness::new();
    h.open(h.write_note("a.md", "текст"));
    let file = loose_book(&h);
    read_from_tree(&mut h, &file);
    assert_eq!(h.app.tabs.tabs().len(), 1, "книга из дерева открылась не в текущей вкладке");
    assert!(h.reader(), "книга без заметки не открылась");
    assert!(!h.app.reader_has_note());
    let book_tab = h.app.tabs.active_id();
    h.act(h.app.reader.as_ref().unwrap().bar.more.unwrap(), crate::ui::widgets::Pressed);
    let Some(Popup::Menu { layer, commands }) = &h.app.popup else { panic!("меню книги не открылось") };
    let (layer, item) = (*layer, commands.iter().position(|&c| c == MenuCommand::Note(NoteCommand::BookNote)).expect("пункт заметки книги"));
    h.act(layer, crate::ui::menu::MenuChoice::Item(item));
    let note = h.app.tabs.active().path().expect("заметка книги не открылась").to_path_buf();
    assert_eq!(note.file_name().unwrap(), "Война и мир.md");
    assert!(std::fs::read_to_string(&note).unwrap().contains("Путь к файлу: Files/Война и мир.fb2"));
    let book = h.app.tabs.tabs().iter().find(|tab| tab.id == book_tab).and_then(|tab| tab.book()).unwrap();
    assert_eq!(book.page.as_deref(), Some(note.as_path()), "книга не привязалась к новой заметке");
    h.app.tabs.select(book_tab);
    h.app.show_active(&mut h.root);
    assert!(h.app.reader_has_note(), "в меню снова было бы «Создать»");
}

#[test]
fn a_book_from_the_tree_finds_its_note_and_closes_when_its_file_is_gone() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    h.wait_indexed(2);
    read_from_tree(&mut h, &file);
    assert_eq!(h.app.tabs.active().book().and_then(|book| book.page.as_deref()), Some(page.as_path()), "заметка книги не нашлась по пути к файлу");
    std::fs::remove_file(&file).unwrap();
    h.app.close_missing_tabs(&mut h.root, &[file]);
    assert!(h.app.tabs.tabs().iter().all(|tab| tab.book().is_none()), "вкладка удалённой книги осталась");
}
