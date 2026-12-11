use super::*;

#[test]
fn back_returns_to_a_picture_from_history_instead_of_reading_it_as_a_note() {
    let mut h = Harness::new();
    let photo = h.vault.path().join("Фото.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255])).save(&photo).unwrap();
    let note = h.write_note("Б.md", "текст");
    assert!(h.app.open_in(&mut h.root, photo, false));
    assert!(h.open(note));
    h.app.navigate(&mut h.root, -1);
    h.deliver();
    assert!(h.app.open_error.is_none(), "картинка из истории открылась как заметка");
    assert!(h.app.viewer.is_some(), "«Назад» не показал картинку");
}

fn bar(h: &Harness) -> &crate::ui::note::bar::Bar {
    let (note, failed) = (h.app.note_ids.as_ref().map(|ids| &ids.bar), h.app.open_error_ids.as_ref().map(|ids| &ids.bar));
    let reader = h.app.reader.as_ref().map(|state| &state.bar);
    note.or(failed).or(reader).or(h.app.viewer.as_ref().map(|shown| &shown.bar)).expect("у страницы нет шапки")
}

fn step(h: &mut Harness, back: bool) {
    let (button, label) = if back { (bar(h).back, "назад") } else { (bar(h).forward, "вперёд") };
    assert!(!h.root.get_widget(button).unwrap().ctx().is_disabled(), "кнопка «{label}» в шапке выключена");
    h.act(button, crate::ui::widgets::Pressed);
    h.deliver();
}

fn shown(h: &Harness) -> &'static str {
    match (h.app.note.is_some(), h.app.viewer.is_some(), h.reader()) {
        (true, false, false) => "заметка",
        (false, true, false) => "картинка",
        (false, false, true) => "книга",
        _ => "непонятно что",
    }
}

#[test]
fn one_header_walks_back_and_forward_through_notes_pictures_and_books() {
    let mut h = Harness::new();
    let note = h.write_note("А.md", "первая");
    let photo = h.vault.path().join("Фото.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255])).save(&photo).unwrap();
    let (book, page) = book_note(&h, "");
    assert!(h.open(note));
    assert!(h.app.open_in(&mut h.root, photo, false));
    open_book(&mut h, &book, Some(&page));
    assert_eq!(shown(&h), "книга");
    assert!(h.root.get_widget(bar(&h).forward).unwrap().ctx().is_disabled(), "в конце истории «вперёд» в шапке книги включена");
    for (back, expected) in [(true, "картинка"), (true, "заметка"), (false, "картинка"), (false, "книга")] {
        step(&mut h, back);
        assert_eq!(shown(&h), expected, "шаг {} привёл не туда", if back { "назад" } else { "вперёд" });
        assert!(h.app.open_error.is_none(), "{expected}: открылась ошибка");
    }
    h.app.open_graph(&mut h.root);
    h.app.command(&mut h.root, crate::ui::keymap::Command::Back).expect("«Назад» обработан");
    h.deliver();
    assert_eq!(shown(&h), "книга", "«Назад» с графа перескочил через последнюю страницу");
}

#[test]
fn a_note_that_failed_to_open_keeps_the_header_and_steps_back() {
    let mut h = Harness::new();
    let note = h.write_note("А.md", "первая");
    let broken = h.vault.path().join("Сломанная.md");
    std::fs::create_dir(&broken).unwrap();
    assert!(h.open(note.clone()));
    assert!(h.open(broken));
    assert!(h.app.open_error.is_some() && h.app.open_error_ids.is_some(), "ошибка открытия не показана");
    step(&mut h, true);
    assert!(h.app.shows(&note), "«Назад» с экрана ошибки не вернул к заметке");
}
