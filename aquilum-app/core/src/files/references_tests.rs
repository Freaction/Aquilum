use super::plan;
use crate::files::gate;
use crate::markdown::reader_link::{href, parse_href};
use crate::search::paths::{canonical_path, same_path};
use crate::Core;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

struct Vault {
    _directory: tempfile::TempDir,
    core: Arc<Core>,
    root: PathBuf,
}

impl Vault {
    fn new() -> Vault {
        let directory = tempfile::tempdir().unwrap();
        fs::create_dir_all(directory.path().join("data")).unwrap();
        let root = canonical_path(directory.path()).join("База");
        fs::create_dir_all(&root).unwrap();
        let core = Core::open(&directory.path().join("data"), Arc::new(|_| {}));
        core.ui_state.resolve_workspace(&root.to_string_lossy(), 1).unwrap();
        Vault { _directory: directory, core, root }
    }

    fn put(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.root.join(relative)).unwrap()
    }

    fn rename(&self, from: &str, to: &str) -> Vec<PathBuf> {
        let target = self.root.join(to);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        gate::rename(&self.core, &self.root.join(from), &target).unwrap().updated_paths
    }
}

impl Drop for Vault {
    fn drop(&mut self) {
        self.core.shutdown();
    }
}

fn quote(text: &str, book: &str) -> String {
    format!("> [!quote] {text} [1]({})\n", href("epubcfi(/6/4!/4/2/1:0)", Some(book)))
}

fn quoted_books(text: &str) -> Vec<String> {
    text.lines().filter_map(|line| line.rsplit_once('(')).filter_map(|(_, url)| parse_href(url.trim_end_matches(')'))?.1).collect()
}

#[test]
fn a_moved_book_takes_its_note_and_every_quote_along() {
    let vault = Vault::new();
    vault.put("Files/Война и мир.epub", "книга");
    vault.put("Files/обложка.jpg", "картинка");
    let note = format!("---\r\ntype: book\r\nПуть к файлу: Files/Война и мир.epub\r\ncover: \"Files/обложка.jpg\"\r\n---\r\n# Война и мир\r\n{}", quote("Все счастливые семьи", "Files/Война и мир.epub"));
    vault.put("Книги/Война и мир.md", &note);
    vault.put("Выписки.md", &format!("Чужая цитата:\n{}", quote("Всё смешалось", "Files/Война и мир.epub")));
    let other = format!("---\nПуть к файлу: Files/Анна Каренина.epub\n---\n{}", quote("Другая книга", "Files/Анна Каренина.epub"));
    vault.put("Книги/Анна Каренина.md", &other);

    let updated = vault.rename("Files/Война и мир.epub", "Библиотека/Толстой — Война и мир.epub");

    let note = vault.read("Книги/Война и мир.md");
    assert!(note.contains("\nПуть к файлу: Библиотека/Толстой — Война и мир.epub\n"), "{note}");
    assert!(note.contains("cover: \"Files/обложка.jpg\""), "чужой путь не трогается: {note}");
    assert!(note.starts_with("---\ntype: book\n") && note.contains("# Война и мир\n"), "правка не сдвинула текст: {note}");
    assert_eq!(quoted_books(&note), ["Библиотека/Толстой — Война и мир.epub"]);
    assert!(note.contains("epubcfi"), "место в книге остаётся: {note}");
    assert_eq!(quoted_books(&vault.read("Выписки.md")), ["Библиотека/Толстой — Война и мир.epub"], "цитата в другой заметке тоже ведёт к книге");
    assert_eq!(vault.read("Книги/Анна Каренина.md"), other);
    assert_eq!(updated.len(), 2, "{updated:?}");
}

#[test]
fn a_moved_folder_takes_the_paths_inside_it_along_with_the_notes_that_lie_there() {
    let vault = Vault::new();
    vault.put("Files/книга.fb2", "<a/>");
    vault.put("Files/Заметка книги.md", "---\nbook_file: 'Files/книга.fb2'\n---\n");
    vault.put("Обзор.md", "---\nbook_file: Files/книга.fb2\n---\n");
    let trap = "---\nbook_file: Files2/книга.fb2\ncover: Filesystem/a.png\n---\n";
    vault.put("Похожая.md", trap);

    let updated = vault.rename("Files", "Архив/Файлы");

    assert_eq!(vault.read("Архив/Файлы/Заметка книги.md"), "---\nbook_file: 'Архив/Файлы/книга.fb2'\n---\n", "кавычки остаются");
    assert_eq!(vault.read("Обзор.md"), "---\nbook_file: Архив/Файлы/книга.fb2\n---\n");
    assert_eq!(vault.read("Похожая.md"), trap, "имя, которое только начинается так же, — другой путь");
    assert!(updated.iter().any(|path| same_path(path, &vault.root.join("Архив/Файлы/Заметка книги.md"))), "правка записана по новому месту заметки: {updated:?}");
}

#[test]
fn a_rename_that_moves_only_notes_reads_no_other_note() {
    let vault = Vault::new();
    vault.put("Заметки/a.md", "текст");
    let related = "---\nrelated: Заметки/a.md\n---\n";
    vault.put("b.md", related);
    let root = vault.root.as_path();
    assert!(plan(root, &root.join("Заметки"), &root.join("Архив")).is_empty());
    assert!(plan(root, &root.join("Заметки/a.md"), &root.join("c.md")).is_empty());
    vault.rename("Заметки", "Архив");
    assert_eq!(vault.read("b.md"), related);
}

#[test]
fn a_path_written_in_another_case_or_as_an_absolute_path_is_found() {
    let vault = Vault::new();
    let book = vault.put("Files/Книга.pdf", "%PDF");
    vault.put("a.md", &format!("---\nfile: files/книга.PDF\nfull: {}\n---\n", book.display()));
    vault.rename("Files/Книга.pdf", "Files/Новая.pdf");
    let text = vault.read("a.md");
    let expected = if cfg!(any(windows, target_os = "macos")) { "file: Files/Новая.pdf\n" } else { "file: files/книга.PDF\n" };
    assert!(text.contains(expected) && text.contains("full: Files/Новая.pdf\n"), "{text}");
}

#[test]
fn a_note_outside_the_known_vaults_is_moved_without_rewriting() {
    let vault = Vault::new();
    let elsewhere = tempfile::tempdir().unwrap();
    let elsewhere = canonical_path(elsewhere.path());
    let book = elsewhere.join("книга.epub");
    fs::write(&book, "книга").unwrap();
    let note = elsewhere.join("a.md");
    fs::write(&note, "---\nfile: книга.epub\n---\n").unwrap();
    gate::rename(&vault.core, &book, &elsewhere.join("другая.epub")).unwrap();
    assert_eq!(fs::read_to_string(&note).unwrap(), "---\nfile: книга.epub\n---\n");
    assert!(elsewhere.join("другая.epub").exists());
}

#[test]
fn a_note_with_a_link_and_a_field_of_the_same_book_gets_both_in_one_write() {
    let vault = Vault::new();
    vault.put("Files/книга.pdf", "%PDF");
    vault.put("Книга.md", "---\nПуть к файлу: Files/книга.pdf\n---\n[[Files/книга.pdf]]\n");
    vault.core.search.prepare(&vault.root.to_string_lossy()).unwrap();
    vault.rename("Files/книга.pdf", "Files/Книга Толстого.pdf");
    assert_eq!(vault.read("Книга.md"), "---\nПуть к файлу: Files/Книга Толстого.pdf\n---\n[[Files/Книга Толстого.pdf]]\n");
}
