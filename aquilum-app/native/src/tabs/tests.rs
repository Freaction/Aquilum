use std::path::Path;

use super::Tabs;

fn paths(tabs: &Tabs) -> Vec<Option<&str>> {
    tabs.tabs().iter().map(|t| t.path().and_then(Path::to_str)).collect()
}

#[test]
fn open_replaces_active_tab_and_selects_existing() {
    let mut tabs = Tabs::default();
    let first = tabs.active_id();
    tabs.open("a.md".into());
    assert_eq!(tabs.active_id(), first);
    assert_eq!(paths(&tabs), [Some("a.md")]);
    tabs.new_tab();
    tabs.open("b.md".into());
    assert_eq!(paths(&tabs), [Some("a.md"), Some("b.md")]);
    tabs.open("a.md".into());
    assert_eq!(tabs.active_id(), first);
    assert_eq!(tabs.tabs().len(), 2);
}

#[test]
fn close_selects_left_neighbour_and_keeps_one_tab() {
    let mut tabs = Tabs::default();
    tabs.open("a.md".into());
    tabs.new_tab();
    tabs.open("b.md".into());
    tabs.new_tab();
    tabs.open("c.md".into());
    let b = tabs.tabs()[1].id;
    tabs.close(tabs.active_id());
    assert_eq!(tabs.active_id(), b);
    let a = tabs.tabs()[0].id;
    tabs.select(a);
    tabs.close(a);
    assert_eq!(tabs.active_id(), b);
    tabs.close(b);
    assert_eq!(tabs.tabs().len(), 1);
    assert!(tabs.active().path().is_none());
}

#[test]
fn open_new_adds_tab_or_selects_existing() {
    let mut tabs = Tabs::default();
    tabs.open("a.md".into());
    tabs.open_new("b.md".into());
    assert_eq!(paths(&tabs), [Some("a.md"), Some("b.md")]);
    let b = tabs.active_id();
    tabs.open("a.md".into());
    tabs.open_new("b.md".into());
    assert_eq!(tabs.active_id(), b);
    assert_eq!(tabs.tabs().len(), 2);
}

#[test]
fn reorder_moves_tab() {
    let mut tabs = Tabs::default();
    tabs.open("a.md".into());
    tabs.new_tab();
    tabs.open("b.md".into());
    tabs.new_tab();
    tabs.open("c.md".into());
    assert!(tabs.reorder(0, 2));
    assert_eq!(paths(&tabs), [Some("b.md"), Some("c.md"), Some("a.md")]);
    assert!(!tabs.reorder(1, 1));
    assert!(!tabs.reorder(0, 9));
}

#[test]
fn rename_follows_moved_note() {
    let mut tabs = Tabs::default();
    tabs.open("a.md".into());
    tabs.new_tab();
    tabs.open("b.md".into());
    assert!(tabs.rename(Path::new("a.md"), Path::new("c.md")));
    assert_eq!(paths(&tabs), [Some("c.md"), Some("b.md")]);
}

fn book(file: &str, quote: Option<&str>) -> super::Book {
    super::Book { file: file.into(), page: Some("Книга.md".into()), target: Some("Книга.md".into()), quote: quote.map(str::to_owned) }
}

#[test]
fn a_book_opens_next_to_its_page_and_once_per_file() {
    let mut tabs = Tabs::default();
    tabs.open("Книга.md".into());
    tabs.open_new("b.md".into());
    tabs.select(tabs.tabs()[0].id);
    tabs.open_book(book("книга.epub", None), true);
    assert_eq!(paths(&tabs), [Some("Книга.md"), None, Some("b.md")]);
    let reading = tabs.active_id();
    tabs.select(tabs.tabs()[2].id);
    tabs.open_book(book("книга.epub", None), true);
    assert_eq!((tabs.active_id(), tabs.tabs().len()), (reading, 3), "вторая вкладка той же книги");
    tabs.open_book(book("книга.epub", Some("epubcfi(/6/2)")), true);
    assert_eq!(tabs.tabs().len(), 4, "цитата открылась поверх чтения и сдвинула бы его позицию");
    assert_eq!(tabs.active().document(), None, "вкладка цитаты попала бы в сессию");
}

#[test]
fn rename_follows_the_book_and_its_page() {
    let mut tabs = Tabs::default();
    tabs.open_book(book("книга.epub", None), true);
    assert!(tabs.rename(Path::new("Книга.md"), Path::new("Война и мир.md")));
    assert!(tabs.rename(Path::new("книга.epub"), Path::new("war.epub")));
    let opened = tabs.active().book().unwrap();
    assert_eq!((opened.file.as_path(), opened.page.as_deref(), opened.target.as_deref()), (Path::new("war.epub"), Some(Path::new("Война и мир.md")), Some(Path::new("Война и мир.md"))));
}

#[test]
fn a_book_from_the_tree_takes_the_current_tab_like_a_note() {
    let mut tabs = Tabs::default();
    tabs.open("a.md".into());
    let id = tabs.active_id();
    tabs.open_book(super::Book { file: "книга.pdf".into(), page: None, target: None, quote: None }, false);
    assert_eq!((tabs.tabs().len(), tabs.active_id()), (1, id));
    assert_eq!(tabs.find_book(Path::new("книга.pdf")), Some(id));
    assert_eq!(tabs.active().document(), Some(Path::new("книга.pdf")), "книга без заметки помнится в сессии по своему файлу");
}

#[test]
fn a_moved_folder_takes_every_tab_inside_along_and_leaves_a_lookalike_alone() {
    let mut tabs = Tabs::default();
    tabs.open("Files/a.md".into());
    tabs.open_book(super::Book { file: "Files/книга.epub".into(), page: Some("Files/Книга.md".into()), target: Some("b.md".into()), quote: None }, true);
    tabs.open_new("Files2/c.md".into());
    assert!(tabs.rename(Path::new("Files"), Path::new("Архив/Files")));
    assert!(!tabs.rename(Path::new("Files"), Path::new("Архив/Files")), "повторное событие о том же переносе ничего не меняет");
    let notes: Vec<_> = tabs.tabs().iter().map(super::Tab::path).collect();
    assert_eq!(notes, [Some(Path::new("Архив/Files/a.md")), None, Some(Path::new("Files2/c.md"))]);
    let opened = tabs.tabs()[1].book().unwrap();
    assert_eq!((opened.file.as_path(), opened.page.as_deref(), opened.target.as_deref()), (Path::new("Архив/Files/книга.epub"), Some(Path::new("Архив/Files/Книга.md")), Some(Path::new("b.md"))));
}

#[test]
fn a_deleted_note_comes_off_its_book_and_the_book_stays() {
    let mut tabs = Tabs::default();
    tabs.open_book(book("книга.epub", None), true);
    tabs.open_book(super::Book { file: "другая.epub".into(), page: Some("Другая.md".into()), target: Some("Выписки.md".into()), quote: None }, true);
    tabs.tabs.iter_mut().for_each(|tab| tab.document_id = Some(uuid::Uuid::new_v4()));
    tabs.forget(|note| note == Path::new("Книга.md") || note == Path::new("Выписки.md"));
    let books: Vec<_> = tabs.tabs().iter().filter_map(|tab| tab.book().map(|book| (book.page.as_deref(), book.target.as_deref()))).collect();
    assert_eq!(books, [(None, None), (Some(Path::new("Другая.md")), None)]);
    assert!(tabs.tabs().iter().filter(|tab| tab.book().is_some()).all(|tab| tab.document_id.is_none()), "сессия связала бы вкладку с удалённой заметкой");
    assert_eq!(tabs.tabs()[0].document(), None, "пустая вкладка не трогается");
}
