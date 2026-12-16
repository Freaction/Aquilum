use super::*;
use crate::app::book::Picked;
use crate::app::embeds::Embeds;
use crate::ui::editor::resolve::{Book, Request};

const PDF: &str = "Договор аренды.pdf";

fn vault() -> (Harness, std::path::PathBuf) {
    let h = Harness::new();
    let files = h.vault.path().join("Files");
    std::fs::create_dir_all(&files).unwrap();
    let pdf = files.join(PDF);
    std::fs::write(&pdf, crate::reader::pdf::tests::sample_pdf()).unwrap();
    std::fs::write(files.join("Смета.docx"), b"docx").unwrap();
    std::fs::write(files.join("битый.pdf"), b"not a PDF").unwrap();
    h.write_note("Простая заметка.md", "текст");
    h.write_note("📖 Книга.md", "---\ntype: book\nauthor: Иван Ефремов\npages: 3/10\n---\n");
    (h, pdf)
}

fn embeds(h: &Harness) -> Embeds {
    h.app.embeds.as_ref().unwrap().clone()
}

fn card(h: &mut Harness, target: &str) -> Book {
    assert!(h.wait_for(|h| embeds(h).cached_book(target).is_some()), "карточка {target} не загрузилась");
    embeds(h).cached_book(target).unwrap()
}

fn note(h: &mut Harness, text: &str) -> std::path::PathBuf {
    let note = h.write_note("Главная.md", text);
    h.open(note.clone());
    note
}

#[test]
fn one_card_shows_documents_notes_and_books() {
    let (mut h, pdf) = vault();
    let targets = [PDF, "Files/Договор аренды.pdf", "Files/Смета.docx", "битый.pdf", "нет такого.pdf", "Простая заметка", "📖 Книга", "Dr. Strange"];
    note(&mut h, &format!("Бумаги\n\n{}\nпосле\n", targets.map(|target| format!("> [!doc] [[{target}]]\n")).concat()));
    let indexed = |h: &Harness| ["Простая заметка", "📖 Книга"].iter().all(|target| embeds(h).cached_book(target).is_some_and(|book| book.linked));
    assert!(h.wait_for(indexed), "заметки не нашлись в индексе");
    for target in [PDF, "Files/Договор аренды.pdf"] {
        let book = card(&mut h, target);
        assert_eq!((book.title.as_str(), book.document.as_deref(), book.pages, book.linked), ("Договор аренды", Some("PDF"), Some((0, 3)), true));
        assert!(book.cover.is_some() && book.page.is_none());
        assert!(aquilum_core::search::paths::same_path(book.file.as_deref().unwrap(), &pdf));
    }
    let office = card(&mut h, "Files/Смета.docx");
    assert_eq!((office.title.as_str(), office.document.as_deref(), office.pages, office.cover.is_some()), ("Смета", Some("DOCX"), None, false));
    let broken = card(&mut h, "битый.pdf");
    assert!(broken.cover.is_none() && broken.pages.is_none() && broken.file.is_some());
    let missing = card(&mut h, "нет такого.pdf");
    assert_eq!((missing.document.as_deref(), missing.file), (Some("PDF"), None));
    let plain = card(&mut h, "Простая заметка");
    assert!(plain.document.is_some() && plain.file.is_some_and(|file| file.ends_with("Простая заметка.md")));
    let book = card(&mut h, "📖 Книга");
    assert_eq!((book.document, book.author.as_str(), book.pages), (None, "Иван Ефремов", Some((3, 10))));
    assert_eq!(card(&mut h, "Dr. Strange").document, None);
    h.step();
    h.snapshot("document-cards.png");
}

#[test]
fn a_document_opens_beside_the_note_once_and_the_card_follows_the_reading() {
    let (mut h, pdf) = vault();
    let main = note(&mut h, &format!("> [!doc] [[{PDF}]]\n"));
    card(&mut h, PDF);
    let read = |file: &std::path::Path| Request::Read { file: file.to_path_buf(), page: None };
    let tabs = h.app.tabs.tabs().len();
    h.app.on_editor_request(&mut h.root, read(&pdf));
    h.deliver();
    let open = h.app.tabs.active().book().expect("документ не открылся вкладкой").clone();
    assert_eq!((open.file.as_path(), h.app.tabs.tabs().len()), (pdf.as_path(), tabs + 1));
    let view = h.app.reader.as_ref().unwrap().view;
    assert!(h.wait_for(|h| view.get(&h.root).is_some_and(|v| v.inner().pdf_rendered())));
    h.key(Key::Named(NamedKey::ArrowRight), Modifiers::empty());
    h.deliver();
    h.open(main.clone());
    assert!(h.wait_for(|h| embeds(h).cached_book(PDF).is_some_and(|book| book.pages == Some((2, 3)))), "карточка не знает, где остановились");
    h.app.on_editor_request(&mut h.root, read(&pdf));
    assert_eq!(h.app.tabs.tabs().len(), tabs + 1, "документ открылся второй вкладкой");
    h.app.on_editor_request(&mut h.root, read(&h.vault.path().join("Простая заметка.md")));
    assert!(h.app.tabs.active().path().is_some_and(|path| path.ends_with("Простая заметка.md")));
}

#[test]
fn a_plain_link_finds_and_opens_the_same_file_as_the_card() {
    let (mut h, pdf) = vault();
    for target in [PDF, "Files/Договор аренды.pdf"] {
        note(&mut h, &format!("[[{target}]]\n"));
        h.app.on_editor_request(&mut h.root, Request::Open { target: target.into(), wiki: true, new_tab: true });
        assert_eq!(h.app.tabs.active().file(), Some(pdf.as_path()), "{target}");
    }
    assert!(!h.vault.path().join("Договор аренды.pdf.md").exists(), "ссылка на файл создала заметку");
}

#[test]
fn the_ribbon_button_switches_the_reader_and_is_remembered() {
    let (mut h, pdf) = vault();
    note(&mut h, "текст");
    h.app.on_editor_request(&mut h.root, Request::Read { file: pdf, page: None });
    h.deliver();
    let (view, button) = { let reader = h.app.reader.as_ref().unwrap(); (reader.view, *reader.ids.pdf.last().unwrap()) };
    let ready = |h: &mut Harness| assert!(h.wait_for(|h| view.get(&h.root).is_some_and(|v| v.inner().pdf_rendered())));
    ready(&mut h);
    let place = |h: &Harness| view.get(&h.root).and_then(|v| v.inner().position()).unwrap();
    h.act(button, crate::ui::widgets::Pressed);
    assert_eq!(h.config().reader.flow, "scrolled");
    h.step();
    h.scroll((600.0, 400.0), 1.0, (0.0, -900.0));
    h.deliver();
    ready(&mut h);
    h.snapshot("pdf-ribbon.png");
    h.scroll((600.0, 400.0), 1.0, (0.0, -9000.0));
    h.deliver();
    assert_eq!(place(&h).2, 1.0, "лента не доехала до последней страницы");
    h.act(button, crate::ui::widgets::Pressed);
    h.step();
    assert_eq!((h.config().reader.flow.as_str(), place(&h).0), ("paginated", 3));
}

#[test]
fn a_chosen_file_is_copied_into_the_vault_and_becomes_a_card_on_its_own_line() {
    let (mut h, _) = vault();
    let out = crate::test_dir::tempdir();
    let file = out.path().join("Акт.pdf");
    std::fs::write(&file, crate::reader::pdf::tests::sample_pdf()).unwrap();
    for (before, after) in [("", "> [!doc] [[Files/Акт.pdf]]\n"), ("слово", "слово\n> [!doc] [[Files/Акт 1.pdf]]\n"), ("строка\n", "строка\n> [!doc] [[Files/Акт 2.pdf]]\n")] {
        let main = note(&mut h, "");
        let body = h.app.note_ids.as_ref().unwrap().body;
        body.edit(&mut h.root, |mut e| crate::ui::editor::TextEditor::select_everything(&mut e));
        body.edit(&mut h.root, |mut e| crate::ui::editor::TextEditor::insert_text(&mut e, before));
        h.deliver();
        h.app.on_picked(&mut h.root, Picked::Attachment(main, file.clone()));
        h.deliver();
        assert_eq!(h.body_text(), after);
    }
    assert!(h.vault.path().join("Files/Акт.pdf").is_file() && file.is_file());
}
