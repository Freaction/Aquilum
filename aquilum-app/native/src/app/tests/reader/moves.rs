use super::*;
use super::loose::read_from_tree;
use std::path::Path;

fn shown(h: &Harness) -> String {
    reading(h, |view| view.position()).unwrap().1
}

fn rename(h: &mut Harness, from: &Path, to: &Path) {
    h.app.rename_file(&mut h.root, from.to_path_buf(), to.to_path_buf());
    crate::disk::wait();
    h.deliver();
    let _ = h.root.redraw();
    h.deliver();
}

fn still_reading(h: &Harness, file: &Path) {
    let active = h.app.tabs.active();
    assert_eq!(active.book().map(|book| book.file.as_path()), Some(file), "вкладка не пошла за книгой");
    assert!(h.app.reads(active), "читалка открылась заново или читает старый путь");
}

#[test]
fn renaming_the_book_and_its_note_while_reading_keeps_the_place_the_note_and_the_quotes() {
    let mut h = Harness::new();
    let quote = crate::reader::quotes::format("Цитата", "epubcfi(/6/2)", Some("Files/книга.fb2"), 1);
    let (file, page) = book_note(&h, &quote);
    open_book(&mut h, &file, Some(&page));
    turn_pages(&mut h, 5);
    let book = h.vault.path().join("Files").join("Толстой.fb2");
    rename(&mut h, &file, &book);
    still_reading(&h, &book);
    let text = std::fs::read_to_string(&page).unwrap();
    assert!(text.contains("Путь к файлу: Files/Толстой.fb2"), "заметка потеряла бы книгу: {text}");
    assert!(text.contains(&crate::links::reader::encode("Files/Толстой.fb2")), "цитата вела бы в пустоту: {text}");
    let note = h.vault.path().join("Толстой.md");
    rename(&mut h, &page, &note);
    still_reading(&h, &book);
    assert_eq!(h.app.tabs.active().book().and_then(|book| book.page.as_deref()), Some(note.as_path()));
    turn_pages(&mut h, 3);
    let there = shown(&h);
    close_book(&mut h);
    assert!(!page.exists(), "прогресс записался в заметку по старому пути");
    assert!(std::fs::read_to_string(&note).unwrap().contains("read_percent"), "прогресс не дошёл до заметки после переименования");
    open_book(&mut h, &book, Some(&note));
    assert_eq!(shown(&h), there);
}

#[test]
fn moving_the_folder_of_a_book_keeps_its_tab_open() {
    let mut h = Harness::new();
    let (file, _) = book_note(&h, "");
    read_from_tree(&mut h, &file);
    let (files, folder) = (h.vault.path().join("Files"), h.vault.path().join("Архив"));
    rename(&mut h, &files, &folder);
    still_reading(&h, &folder.join("книга.fb2"));
}

#[test]
fn deleting_the_book_note_leaves_the_book_open_without_it() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page));
    std::fs::remove_file(&page).unwrap();
    h.app.close_missing_tabs(&mut h.root, std::slice::from_ref(&page));
    let book = h.app.tabs.active().book().expect("вкладка книги закрылась вместе с заметкой");
    assert_eq!((book.page.as_deref(), book.target.as_deref()), (None, None));
    assert!(h.app.reads(h.app.tabs.active()));
    turn_pages(&mut h, 2);
    close_book(&mut h);
    assert!(!page.exists(), "удалённая заметка создалась заново");
}

#[test]
fn a_book_moved_outside_the_app_opens_where_it_was_left() {
    let mut h = Harness::new();
    let (file, _) = book_note(&h, "");
    read_from_tree(&mut h, &file);
    turn_pages(&mut h, 6);
    let there = shown(&h);
    close_book(&mut h);
    let moved = h.vault.path().join("Прочитанное").join("Книга.fb2");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::rename(&file, &moved).unwrap();
    read_from_tree(&mut h, &moved);
    assert_eq!(shown(&h), there);
}
