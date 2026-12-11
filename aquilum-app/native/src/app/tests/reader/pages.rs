use super::*;

#[test]
fn reader_turns_pages_and_saves_position() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page));
    assert!(h.reader(), "читалка не открылась");
    let fields = |p: &std::path::Path| std::fs::read_to_string(p).unwrap();
    assert!(fields(&page).contains("pages: 0/"), "{}", fields(&page));
    turn_pages(&mut h, 5);
    let first = saved_place(&h, &file).unwrap();
    assert!(first.starts_with("epubcfi(/6/2!"), "{first}");
    turn_pages(&mut h, 200);
    let saved = saved_place(&h, &file).unwrap();
    assert!(saved.starts_with("epubcfi(/6/4!"), "вторая глава не открылась: {saved}");
    let text = fields(&page);
    assert!(!text.contains("reader_position"), "место в книге дублировалось бы в заметке: {text}");
    let percent: u32 = text.lines().find_map(|l| l.strip_prefix("read_percent: ")).unwrap().trim().parse().unwrap();
    assert!(percent > 50, "{text}");
    h.escape();
    assert!(h.reader(), "Escape закрыл вкладку книги");
    close_book(&mut h);
    assert!(!h.reader(), "закрытие вкладки не закрыло читалку");
    open_book(&mut h, &file, Some(&page));
    assert_eq!(reading(&h, |view| view.position()).unwrap().1, saved, "позиция не восстановилась");
}

#[test]
fn the_page_arrow_stays_while_the_cursor_is_on_it() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page));
    let (x, y) = spot(&h, 0.99, 0.5);
    for _ in 0..2 {
        h.click(x, y);
        let _ = h.root.redraw();
        assert_eq!(h.root.cursor_icon(), masonry::core::CursorIcon::Pointer, "после перелистывания стрелка пропала под курсором");
    }
    settle_position(&mut h);
    assert!(!std::fs::read_to_string(&page).unwrap().contains("pages: 0/"), "щелчок по стрелке не перелистнул");
}

fn reading_settings(h: &mut Harness) {
    use crate::app::MenuCommand;
    use crate::app::note_page::menu::NoteCommand;
    h.act(h.app.reader.as_ref().expect("читалка не открылась").bar.more.unwrap(), crate::ui::widgets::Pressed);
    let Some(Popup::Menu { layer, commands }) = &h.app.popup else { panic!("меню книги не открылось") };
    let wide = commands.iter().position(|&c| c == MenuCommand::Note(NoteCommand::Wide));
    let (layer, reading) = (*layer, commands.iter().position(|&c| c == MenuCommand::Note(NoteCommand::Reading)).expect("пункт настроек чтения"));
    assert!(wide.is_some(), "в меню книги нет пункта на всю ширину");
    h.act(layer, crate::ui::menu::MenuChoice::Item(reading));
    assert_eq!(h.section(), Some(Section::Reader), "меню книги открыло не настройки чтения");
}

#[test]
fn changing_the_font_size_back_and_forth_keeps_the_reading_place() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page));
    turn_pages(&mut h, 7);
    let before = saved_place(&h, &file);
    reading_settings(&mut h);
    let field = h.binding("поле размера шрифта", |b| matches!(b, crate::ui::settings::Binding::Number { number, .. } if number.blank));
    let area = h.root.get_widget(field).unwrap().ctx().bounding_box();
    h.click(area.center().x, area.center().y);
    let size = h.config().reader.font.font_size_base;
    for _ in 0..4 {
        h.app.settings_key(&mut h.root, &Key::Named(NamedKey::ArrowUp), Modifiers::empty());
        let _ = h.root.redraw();
        h.deliver();
    }
    assert_eq!(h.config().reader.font.font_size_base, size + 4);
    for _ in 0..4 {
        h.app.settings_key(&mut h.root, &Key::Named(NamedKey::ArrowDown), Modifiers::empty());
        let _ = h.root.redraw();
        h.deliver();
    }
    assert_eq!(h.config().reader.font.font_size_base, size);
    settle_position(&mut h);
    assert_eq!(saved_place(&h, &file), before, "после возврата размера шрифта читалка открыла другое место");
}

#[test]
fn a_long_swipe_turns_one_page() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page));
    for _ in 0..30 {
        h.scroll((500.0, 300.0), 1.0, (0.0, -40.0));
    }
    let _ = h.root.redraw();
    h.deliver();
    settle_position(&mut h);
    let moved = std::fs::read_to_string(&page).unwrap();
    assert!(!moved.contains("pages: 0/"), "свайп не перелистнул: {moved}");
    h.key(Key::Named(NamedKey::ArrowLeft), Modifiers::empty());
    let _ = h.root.redraw();
    h.deliver();
    settle_position(&mut h);
    let back = std::fs::read_to_string(&page).unwrap();
    assert!(back.contains("pages: 0/"), "свайп с инерцией перелистнул больше одной страницы: {moved}");
}

#[test]
fn a_new_touch_turns_the_next_page_without_moving_the_cursor() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page));
    for _ in 0..2 {
        crate::ui::scroll::touched();
        for _ in 0..30 {
            h.scroll((500.0, 300.0), 1.0, (0.0, -40.0));
        }
    }
    h.key(Key::Named(NamedKey::ArrowLeft), Modifiers::empty());
    let _ = h.root.redraw();
    h.deliver();
    settle_position(&mut h);
    let read = std::fs::read_to_string(&page).unwrap();
    assert!(!read.contains("pages: 0/"), "второе касание тачпада не перелистнуло страницу: {read}");
}

#[test]
fn arrows_and_shift_space_turn_pages_and_the_zoom_keys_change_the_book_font() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page));
    let press = |h: &mut Harness, key: Key, modifiers: Modifiers| {
        h.key(key, modifiers);
        let _ = h.root.redraw();
        h.deliver();
    };
    let place = |h: &Harness| reading(h, crate::ui::reader::ReaderView::position);
    let start = place(&h);
    press(&mut h, Key::Named(NamedKey::ArrowDown), Modifiers::empty());
    let next = place(&h);
    assert_ne!(next, start, "стрелка вниз листает вперёд");
    press(&mut h, Key::Named(NamedKey::ArrowUp), Modifiers::empty());
    assert_eq!(place(&h), start, "стрелка вверх листает назад");
    press(&mut h, Key::Character(" ".into()), Modifiers::empty());
    assert_eq!(place(&h), next);
    press(&mut h, Key::Character(" ".into()), Modifiers::SHIFT);
    assert_eq!(place(&h), start, "Shift и пробел листают назад");
    use crate::ui::keymap::Command;
    let (scale, size) = (h.app.interface.scale(), h.config().reader.font.font_size_base);
    let zoom = |h: &mut Harness, command| {
        h.app.command(&mut h.root, command);
        let _ = h.root.redraw();
    };
    zoom(&mut h, Command::ZoomIn);
    assert_eq!(h.config().reader.font.font_size_base, size + 2, "Ctrl и плюс увеличивают шрифт книги");
    zoom(&mut h, Command::ZoomOut);
    zoom(&mut h, Command::ZoomOut);
    assert_eq!(h.config().reader.font.font_size_base, size - 2);
    zoom(&mut h, Command::ZoomReset);
    assert_eq!(h.config().reader.font.font_size_base, 18, "Ctrl и ноль возвращают обычный размер");
    assert_eq!(h.app.interface.scale(), scale, "в книге эти клавиши не масштабируют интерфейс");
}
