use super::*;
use crate::ui::reader::ReaderView;
use masonry::kurbo::Rect;

fn quote_selection(h: &mut Harness, from: (f64, f64), to: (f64, f64)) {
    h.drag(spot(h, from.0, from.1), spot(h, to.0, to.1));
    let _ = h.root.redraw();
    h.deliver();
    let quote = h.app.reader.as_ref().expect("читалка закрылась").ids.quote.unwrap();
    let button = h.root.get_widget(quote).unwrap().ctx().bounding_box();
    assert!(button.width() > 0.0, "нет кнопки цитаты");
    h.click(button.center().x, button.center().y);
    let _ = h.root.redraw();
    h.deliver();
}

fn quote_boxes(h: &mut Harness) -> Vec<(String, Vec<Rect>)> {
    let _ = h.root.redraw();
    let origin: masonry::kurbo::Vec2 = spot(h, 0.0, 0.0).into();
    reading(h, ReaderView::quote_boxes).into_iter().map(|(cfi, rects)| (cfi, rects.into_iter().map(|r| r + origin).collect())).collect()
}

#[test]
fn reader_quotes_round_trip() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "Заметки о книге");
    h.open(page.clone());
    let _ = h.root.redraw();
    open_book(&mut h, &file, Some(&page));
    quote_selection(&mut h, (0.6, 0.37), (0.05, 0.27));
    let text = std::fs::read_to_string(&page).unwrap();
    let found = crate::reader::quotes::find(&text);
    assert_eq!(found.len(), 1, "цитата не дописана в закрытую страницу книги: {text}");
    assert_eq!(found[0].label, "1");
    assert_eq!(found[0].book.as_deref(), Some("Files/книга.fb2"));
    assert!(found[0].cfi.starts_with("epubcfi(/6/2!"), "{}", found[0].cfi);
    assert!(text[found[0].text.clone()].contains("Абзац номер"), "{text}");
    let _ = h.root.redraw();
    let label = reading(&h, ReaderView::label_rects);
    assert_eq!(label.len(), 1, "метка цитаты не нарисована");
    let (x, y) = spot(&h, 0.0, 0.0);
    h.click(label[0].center().x + x, label[0].center().y + y);
    h.deliver();
    let _ = h.root.redraw();
    assert!(!h.reader(), "щелчок по метке не увёл со вкладки книги");
    assert_eq!(h.app.tabs.active().path(), Some(page.as_path()), "щелчок по метке не вернул на страницу книги");
    assert_eq!(h.app.tabs.tabs().len(), 2, "страница книги открылась второй вкладкой");
    let flashed = h.root.get_widget(h.app.editor_id().unwrap()).and_then(|w| w.downcast::<crate::ui::editor::TextEditor>()).unwrap().inner().flashed().unwrap();
    let lit = h.app.text.byte_slice(flashed.start + h.app.hidden..flashed.end + h.app.hidden).to_string();
    assert_eq!(lit, text[found[0].text.clone()], "цитата в заметке не подсвечена");
    let url = format!("aquilum-reader:cfi={}", found[0].cfi.replace('(', "%28").replace(')', "%29"));
    h.app.open_target(&mut h.root, crate::links::Target::Url(url), false);
    h.deliver();
    let _ = h.root.redraw();
    assert!(h.reader(), "ссылка на цитату не открыла книгу");
}

fn two_quotes(h: &mut Harness) {
    let (file, page) = book_note(h, "Заметки о книге");
    h.open(page.clone());
    let _ = h.root.redraw();
    open_book(h, &file, Some(&page));
    quote_selection(h, (0.3, 0.25), (0.5, 0.55));
    quote_selection(h, (0.2, 0.63), (0.6, 0.78));
}

fn distance(shot: &crate::render::Renderer, x: f64, y: f64) -> i32 {
    let p = shot.frame_pixels()[y as usize * W as usize + x as usize];
    let bg = crate::ui::theme::background().to_rgba8();
    [((p >> 16) as u8, bg.r), ((p >> 8) as u8, bg.g), (p as u8, bg.b)].iter().map(|(a, b)| i32::from(*a).abs_diff(i32::from(*b)) as i32).sum()
}

#[test]
fn a_quote_hugs_its_lines_without_gaps_or_trailing_spaces() {
    let mut h = Harness::new();
    two_quotes(&mut h);
    let boxes = quote_boxes(&mut h);
    let (_, rects) = &boxes[0];
    let body = &rects[1..];
    assert!(body.len() >= 4, "{rects:?}");
    let right = body.iter().map(|r| r.x1).fold(f64::MIN, f64::max);
    let full = body.iter().filter(|r| (r.x1 - right).abs() < 0.01).count();
    assert!(full >= 3, "строки на всю ширину колонки не выровнены по правому краю: {body:?}");
    assert!(body.iter().any(|r| r.x1 < right - 20.0), "конец абзаца закрашен до края колонки, а не по тексту: {body:?}");
    assert!(body.windows(2).all(|w| w[1].y0 == w[0].y1), "между строками цитаты зазоры или наложения: {body:?}");
}

#[test]
fn the_quote_you_came_from_is_brightest_and_hovering_deepens_the_others() {
    let mut h = Harness::new();
    two_quotes(&mut h);
    close_book(&mut h);
    let found = crate::reader::quotes::find(&crate::rope::Text(&h.app.text));
    let url = format!("aquilum-reader:cfi={}", found[1].cfi.replace('(', "%28").replace(')', "%29"));
    h.app.open_target(&mut h.root, crate::links::Target::Url(url), false);
    h.deliver();
    h.settle();
    let shot = h.frame(W as u16, H as u16, 1.0);
    let boxes = quote_boxes(&mut h);
    let sample = |boxes: &[(String, Vec<Rect>)], cfi: &str| {
        let r = boxes.iter().find(|(c, _)| c == cfi).map(|(_, rects)| rects[0]).expect("цитата не нарисована");
        (r.x0 + 3.0, r.y0 + 2.0)
    };
    let (ax, ay) = sample(&boxes, &found[0].cfi);
    let (bx, by) = sample(&boxes, &found[1].cfi);
    let (plain, active) = (distance(&shot, ax, ay), distance(&shot, bx, by));
    assert!(active > plain, "цитата, на которую перешли, не ярче остальных: {active} против {plain}");
    let inside = boxes[0].1[1].center();
    h.pointer_move(inside.x, inside.y);
    let hovered = distance(&h.frame(W as u16, H as u16, 1.0), ax, ay);
    assert!(hovered > plain, "при наведении цитата не стала насыщеннее: {hovered} против {plain}");
    assert!(hovered < active, "наведённая цитата ярче той, на которую перешли: {hovered} против {active}");
}


#[test]
fn a_quote_from_a_book_without_a_note_makes_the_note() {
    let mut h = Harness::new();
    let (file, _) = book_note(&h, "");
    std::fs::remove_file(h.vault.path().join("📖 Книга.md")).unwrap();
    super::loose::read_from_tree(&mut h, &file);
    quote_selection(&mut h, (0.6, 0.37), (0.05, 0.27));
    let page = h.app.tabs.active().book().and_then(|book| book.page.clone()).expect("заметка книги не создалась");
    let found = crate::reader::quotes::find(&std::fs::read_to_string(&page).unwrap());
    assert_eq!(found.len(), 1, "цитата не попала в новую заметку");
    assert_eq!(found[0].book.as_deref(), Some("Files/книга.fb2"));
}
