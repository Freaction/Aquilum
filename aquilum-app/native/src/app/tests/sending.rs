use masonry::kurbo::{Point, Rect, Vec2};

use super::*;
use crate::app::MenuCommand;
use crate::app::book::{BookCommand, Picked};
use crate::app::confirm::Confirmed;
use crate::app::file_menu::{FileCommand, FileMenu, SENDING};
use crate::app::note_page::menu::NoteCommand;
use crate::native_dialog::Destination;

fn picture(h: &Harness, name: &str) -> std::path::PathBuf {
    let file = h.vault.path().join(name);
    image::RgbaImage::from_pixel(1200, 600, image::Rgba([200, 60, 60, 255])).save(&file).unwrap();
    file
}

fn page_menu(h: &mut Harness) -> Vec<MenuCommand> {
    h.app.open_page_menu(&mut h.root, Rect::new(900.0, 10.0, 932.0, 42.0));
    let Some(Popup::Menu { commands, .. }) = &h.app.popup else { panic!("меню страницы не открыто") };
    let commands = commands.clone();
    h.escape();
    commands
}

fn sending_menu(h: &mut Harness) -> Option<std::path::PathBuf> {
    h.step();
    let Some(Popup::FileMenu(FileMenu { clicked, commands, .. })) = &h.app.popup else { return None };
    let useful = [FileCommand::OpenTab, FileCommand::CopyLink, FileCommand::Pin(true), FileCommand::Reveal];
    assert_eq!(commands[..], [&useful[..], &SENDING].concat(), "меню вставки");
    let clicked = clicked.clone();
    h.escape();
    Some(clicked)
}

fn block(h: &Harness, offset: usize) -> (Point, f64) {
    let editor = h.app.note_ids.as_ref().unwrap().body.get(&h.root).unwrap();
    (editor.ctx().window_transform() * Point::new(0.0, editor.inner().top_of(offset).unwrap()), editor.ctx().bounding_box().width())
}

#[test]
fn every_page_menu_offers_sending_and_saving_as_one_group() {
    let mut h = Harness::new();
    let note = h.write_note("Заметка.md", "текст");
    let photo = picture(&h, "Фото.png");
    let (video, pdf, book) = (h.vault.path().join("Клип.mp4"), h.vault.path().join("Акт.pdf"), h.vault.path().join("Книга.fb2"));
    std::fs::write(&video, "кадры").unwrap();
    std::fs::write(&pdf, crate::reader::pdf::tests::sample_pdf()).unwrap();
    std::fs::write(&book, crate::reader::tests::sample_fb2()).unwrap();
    for file in [note, photo, video, pdf, book] {
        assert!(h.app.open_in(&mut h.root, file.clone(), true), "{} не открылся", file.display());
        h.settle();
        let commands = page_menu(&mut h);
        let sending = SENDING.map(|command| MenuCommand::Note(NoteCommand::File(command)));
        assert_eq!(commands.windows(2).filter(|pair| *pair == sending).count(), 1, "{}: пунктов нет или они не рядом", file.display());
    }
}

#[test]
fn the_dots_on_a_picture_and_on_a_video_open_the_menu_of_that_file() {
    let mut h = Harness::new();
    let photo = picture(&h, "Фото.png");
    let video = h.vault.path().join("Клип.mp4");
    std::fs::write(&video, "кадры").unwrap();
    for (name, file) in [("Фото.png", photo), ("Клип.mp4", video)] {
        let note = h.write_note(&format!("{name}.md"), &format!("начало\n\n![]({name})\n"));
        h.open(note);
        assert!(h.wait_for(|h| h.app.embeds.as_ref().is_some_and(|embeds| embeds.cached_media() > 0 && !embeds.busy())), "{name} не загрузилась");
        let (top, width) = block(&h, "начало\n\n".len());
        let dots = top + Vec2::new(width - 27.0, 31.0);
        h.pointer_move(dots.x, dots.y);
        h.snapshot(&format!("sending-{name}.png"));
        h.click(dots.x, dots.y);
        assert_eq!(sending_menu(&mut h), Some(file), "{name}");
    }
}

#[test]
fn a_picture_without_a_file_has_no_dots() {
    use base64::Engine;
    let mut h = Harness::new();
    let mut png = Vec::new();
    image::RgbaImage::new(1200, 600).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let source = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png));
    h.open(h.write_note("Главная.md", &format!("начало\n\n![]({source})\n")));
    assert!(h.wait_for(|h| h.app.embeds.as_ref().is_some_and(|embeds| embeds.cached_media() > 0 && !embeds.busy())));
    let (top, width) = block(&h, "начало\n\n".len());
    h.click(top.x + width - 27.0, top.y + 31.0);
    assert_eq!(sending_menu(&mut h), None);
}

#[test]
fn the_dots_on_a_document_and_a_note_card_open_the_menu_of_that_file() {
    let mut h = Harness::new();
    let pdf = h.vault.path().join("Акт.pdf");
    std::fs::write(&pdf, crate::reader::pdf::tests::sample_pdf()).unwrap();
    let plain = h.write_note("Простая.md", "текст");
    for (target, file) in [("Акт.pdf", Some(pdf)), ("Простая", Some(plain)), ("нет такого.pdf", None)] {
        h.open(h.write_note(&format!("Карточка {target}.md"), &format!("начало\n\n> [!doc] [[{target}]]\n")));
        let loaded = |h: &Harness| h.app.embeds.as_ref().unwrap().cached_book(target).is_some_and(|book| book.file.is_some() == file.is_some());
        assert!(h.wait_for(loaded), "карточка {target} не загрузилась");
        h.step();
        let (top, width) = block(&h, "начало\n\n".len());
        let dots = top + Vec2::new(width - 24.0, 28.0);
        h.pointer_move(dots.x, dots.y);
        h.snapshot(&format!("sending-card-{}.png", target.replace(' ', "-")));
        h.click(dots.x, dots.y);
        let found = sending_menu(&mut h);
        assert_eq!(found.is_some(), file.is_some(), "{target}");
        assert!(found.zip(file).is_none_or(|(found, file)| aquilum_core::search::paths::same_path(&found, &file)), "{target}");
    }
}

#[test]
fn the_menu_of_a_book_file_sends_the_book_and_not_its_note() {
    let mut h = Harness::new();
    let field = crate::frontmatter::BOOK_FILE;
    std::fs::write(h.vault.path().join("old.fb2"), crate::reader::tests::sample_fb2()).unwrap();
    for (name, value, expected) in [("Есть.md", "old.fb2", 4), ("Пропала.md", "нет.fb2", 2)] {
        h.open(h.write_note(name, &format!("---\ntype: book\n{field}: {value}\n---\n")));
        h.settle();
        let button = h.app.note_ids.as_ref().unwrap().hero.1.book_menu.unwrap();
        h.act(button, crate::ui::widgets::Pressed);
        let Some(Popup::Menu { commands, .. }) = &h.app.popup else { panic!("меню книги не открылось") };
        let sending = SENDING.map(|command| MenuCommand::Book(BookCommand::File(command)));
        assert_eq!((commands.len(), commands[1..].starts_with(&sending)), (expected, expected == 4), "{name}");
        h.snapshot(&format!("sending-book-{expected}.png"));
        h.escape();
    }
}

#[test]
fn a_saved_copy_replaces_a_longer_file_and_survives_saving_over_itself() {
    let folder = crate::test_dir::tempdir();
    let file = |name: &str| folder.path().join(name);
    let long = "длинный файл\n".repeat(10_000);
    let save = |from: &str, to: &str| Destination::file(file(to)).write(std::fs::File::open(file(from)).unwrap());
    let read = |name: &str| std::fs::read_to_string(file(name)).unwrap();
    std::fs::write(file("Длинный.txt"), &long).unwrap();
    std::fs::write(file("Короткий.txt"), "коротко").unwrap();
    std::fs::write(file("Пустой.txt"), "").unwrap();
    for name in ["Длинный.txt", "Короткий.txt", "Пустой.txt"] {
        let before = read(name);
        save(name, name).unwrap();
        assert_eq!(read(name), before, "{name} испорчен сохранением поверх себя");
        std::fs::write(file("Копия.txt"), &long).unwrap();
        save(name, "Копия.txt").unwrap();
        assert_eq!(read("Копия.txt"), before, "в копии {name} остался хвост прежнего файла");
        save(name, &format!("Новый {name}")).unwrap();
        assert_eq!(read(&format!("Новый {name}")), before);
    }
    assert!(save("Короткий.txt", "нет папки/Копия.txt").is_err());
}

#[test]
fn a_failed_save_says_why_and_offers_to_try_again() {
    let mut h = Harness::new();
    let file = h.vault.path().join("a.md");
    h.app.on_picked(&mut h.root, Picked::Unsaved(file.clone(), "нет места".into()));
    h.deliver();
    assert!(matches!(&h.app.popup, Some(Popup::Confirm(_, Confirmed::SaveAs(again))) if *again == file));
    h.escape();
    assert!(h.app.popup.is_none());
}
