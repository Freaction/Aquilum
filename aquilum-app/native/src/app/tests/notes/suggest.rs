use super::*;

fn suggesting(text: &str, moves: &[NamedKey], typed: &str, what: &str) -> Harness {
    let mut h = editing(text, moves);
    h.type_text(typed);
    h.step();
    assert!(h.app.suggest_layer.is_some(), "{what}: {:?}", h.body_text());
    h
}

fn complete(text: &str, moves: &[NamedKey], typed: &str, what: &str) -> String {
    let mut h = suggesting(text, moves, typed, what);
    h.key(Key::Named(NamedKey::Enter), Modifiers::empty());
    let _ = h.root.redraw();
    h.app.on_core_events(&mut h.root);
    h.body_text()
}

#[test]
fn page_cover_field_suggests_pattern_names() {
    let text = complete("---\nPage_cover:\n---\nтекст", &[NamedKey::ArrowDown, NamedKey::End], " tun", "подсказки обложек не появились");
    assert_eq!(text, "---\nPage_cover: tunnel\n---\nтекст");
    assert_eq!(crate::cover::pattern_id(Some("tunnel")), Some("tunnel"));
    assert_eq!(crate::cover::pattern_id(Some("pattern:Tunnel")), Some("tunnel"));
}

#[test]
fn frontmatter_keys_are_suggested_whatever_the_case() {
    let text = complete("---\n\n---\nтекст", &[NamedKey::ArrowDown], "PAGE_c", "подсказки ключей не появились");
    assert_eq!(text, "---\nPage_cover: \n---\nтекст");
}

#[test]
fn escape_closes_suggestions_without_editing() {
    let mut h = suggesting("---\n\n---\nтекст", &[NamedKey::ArrowDown], "PAGE_c", "подсказки ключей не появились");
    h.escape();
    let _ = h.root.redraw();
    h.app.on_core_events(&mut h.root);
    assert!(h.app.suggest_layer.is_none(), "Esc не закрыл подсказки");
    assert_eq!(h.body_text(), "---\nPAGE_c\n---\nтекст");
}

#[test]
fn a_word_still_being_composed_after_brackets_is_suggested_and_a_tap_links_it_whole() {
    let mut h = editing("", &[]);
    let target = h.vault.path().join("Выгрузка 29.11.2026.md");
    std::fs::write(&target, "x").unwrap();
    h.app.tree.paths_changed(&mut h.root, &[target]);
    h.type_text("[[");
    compose(&mut h, "Выгруз");
    assert!(h.wait_for(|h| h.app.suggest_layer.is_some()), "составляемое слово не дало подсказок");
    tap_suggestion(&mut h, 0);
    assert_eq!(h.body_text(), "[[Выгрузка 29.11.2026]]");
}

#[test]
fn typing_suggests_notes_and_enter_links_them() {
    let mut h = Harness::new();
    let vault = h.vault.path().to_path_buf();
    std::fs::write(vault.join("Проектирование.md"), "x").unwrap();
    let note = vault.join("Черновик.md");
    std::fs::write(&note, "").unwrap();
    h.app.tree.paths_changed(&mut h.root, &[vault.join("Проектирование.md"), note.clone()]);
    h.open(note);
    let _ = h.root.redraw();
    let editor = h.app.editor_id().unwrap();
    h.root.handle_text_event(TextEvent::WindowFocusChange(true));
    h.root.focus_on(Some(editor));
    let text = |h: &Harness| h.root.get_widget(editor).and_then(|w| w.downcast::<crate::ui::editor::TextEditor>()).unwrap().inner().text();
    for round in ["", "[["] {
        for ch in round.chars().chain("Прое".chars()) {
            h.key(Key::Character(ch.to_string().into()), Modifiers::empty());
        }
        let mut shown = false;
        for _ in 0..200 {
            h.app.on_core_events(&mut h.root);
            let _ = h.root.redraw();
            if h.app.suggest_layer.is_some() {
                shown = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(shown, "список подсказок не появился ({round:?}): {:?}", text(&h));
        if let Ok(out) = std::env::var("AQ_OUT") {
            let (layers, _) = h.root.redraw();
            let mut r = crate::render::Renderer::new(2);
            r.render(&layers, W as u16, H as u16, 1.0, theme::background()).unwrap();
            std::fs::write(std::path::Path::new(&out).join(format!("suggest-{}.png", round.len())), r.png()).unwrap();
        }
        h.key(Key::Named(NamedKey::Enter), Modifiers::empty());
        let _ = h.root.redraw();
        h.app.on_core_events(&mut h.root);
        assert!(text(&h).ends_with("[[Проектирование]]"), "{:?}", text(&h));
        assert!(h.app.suggest_layer.is_none(), "список не закрылся");
        h.key(Key::Character(" ".into()), Modifiers::empty());
    }
    assert_eq!(text(&h), "[[Проектирование]] [[Проектирование]] ");
}

fn items(widget: masonry::core::WidgetRef<'_, dyn masonry::core::Widget>, out: &mut Vec<masonry::kurbo::Rect>) {
    if widget.short_type_name() == "MenuItem" {
        out.push(widget.ctx().bounding_box());
    }
    for child in widget.children() {
        items(child, out);
    }
}

#[test]
fn suggestions_are_the_common_menu_and_a_click_links_the_note_and_keeps_the_caret() {
    let mut h = editing("", &[]);
    let vault = h.vault.path().to_path_buf();
    let paths: Vec<_> = ["Проект Альфа", "Проект Бета", "Проект Гамма"].iter().map(|name| vault.join(format!("{name}.md"))).collect();
    for path in &paths {
        std::fs::write(path, "x").unwrap();
    }
    h.app.tree.paths_changed(&mut h.root, &paths);
    let editor = h.app.editor_id().unwrap();
    h.type_text("[[Проект");
    assert!(h.wait_for(|h| h.app.suggest_layer.as_ref().is_some_and(|(_, view)| view.items.len() == 3)), "подсказки не появились: {:?}", h.body_text());
    h.key(Key::Named(NamedKey::ArrowDown), Modifiers::empty());
    h.step();
    let (layer, view) = h.app.suggest_layer.clone().unwrap();
    assert_eq!(view.selected, 1);
    assert!(h.root.get_widget(layer).is_some_and(|menu| menu.downcast::<crate::ui::menu::Menu>().is_some()), "подсказки не на общем меню");
    let mut rows = Vec::new();
    items(h.root.get_widget(layer).unwrap(), &mut rows);
    assert_eq!(rows.len(), 3);
    let picked = view.items[2].clone();
    let at = rows[2].center();
    h.click(at.x, at.y);
    h.step();
    assert_eq!(h.body_text(), format!("[[{picked}]]"));
    assert!(h.app.suggest_layer.is_none(), "список не закрылся");
    assert_eq!(h.root.focused_widget(), Some(editor), "каретка ушла из заметки");
    h.type_text(" дальше");
    assert_eq!(h.body_text(), format!("[[{picked}]] дальше"));
}

#[test]
fn suggestions_stay_under_the_line_when_their_capped_height_fits_there() {
    let mut tight = 0;
    for lines in [4, 6, 8, 10] {
        let text: String = (0..lines).map(|i| format!("строка {i}\n")).collect();
        let mut h = editing(&text, &[NamedKey::End]);
        h.root.edit_widget(h.app.editor_id().unwrap(), |mut w| {
            let mut editor = w.downcast::<crate::ui::editor::TextEditor>();
            let end = editor.widget.text().len();
            crate::ui::editor::TextEditor::select_byte_range(&mut editor, end, end);
        });
        let paths: Vec<_> = (0..15).map(|i| h.vault.path().join(format!("Проект {i:02}.md"))).collect();
        for path in &paths {
            std::fs::write(path, "x").unwrap();
        }
        h.app.tree.paths_changed(&mut h.root, &paths);
        h.type_text("[[Проект");
        assert!(h.wait_for(|h| h.app.suggest_layer.as_ref().is_some_and(|(_, view)| view.items.len() >= 12)), "{lines}: подсказки не появились");
        let (layer, view) = h.app.suggest_layer.clone().unwrap();
        let caret = h.root.get_widget(view.editor).unwrap().ctx().window_transform().transform_rect_bbox(view.caret);
        let menu = h.root.get_widget(layer).unwrap().ctx().bounding_box();
        let below = f64::from(H) - caret.y1;
        if below < 360.0 {
            tight += 1;
        }
        if below >= crate::ui::tokens::size::SUGGEST_MAX_HEIGHT + 16.0 {
            assert!(menu.y0 >= caret.y1 - 1.0, "{lines}: список ушёл наверх, хотя внизу {below} px: меню {menu:?}, каретка {caret:?}");
        }
    }
    assert!(tight > 0, "ни разу не проверен случай, когда полная высота списка внизу не помещается");
}

#[test]
fn suggestions_follow_their_line_when_the_note_scrolls() {
    let text: String = (0..80).map(|i| format!("строка {i}\n")).collect();
    let mut h = editing(&text, &[NamedKey::ArrowDown; 6]);
    let paths: Vec<_> = (0..3).map(|i| h.vault.path().join(format!("Проект {i:02}.md"))).collect();
    for path in &paths {
        std::fs::write(path, "x").unwrap();
    }
    h.app.tree.paths_changed(&mut h.root, &paths);
    h.type_text("[[Проект");
    assert!(h.wait_for(|h| h.app.suggest_layer.as_ref().is_some_and(|(_, view)| view.items.len() == 3)), "подсказки не появились");
    let placed = |h: &Harness| {
        let (layer, view) = h.app.suggest_layer.clone().unwrap();
        let caret = h.root.get_widget(view.editor).unwrap().ctx().window_transform().transform_rect_bbox(view.caret);
        (caret.y1, h.root.get_widget(layer).unwrap().ctx().bounding_box().y0)
    };
    let (line, list) = placed(&h);
    let area = h.root.get_widget(h.app.note_ids.as_ref().unwrap().scroll.id()).unwrap().ctx().bounding_box().center();
    h.scroll((area.x, area.y), 1.0, (0.0, -60.0));
    h.settle();
    h.deliver();
    let (moved, follows) = placed(&h);
    assert!((line - moved - 60.0).abs() < 1.0, "заметка не прокрутилась: {line} → {moved}");
    assert_eq!(follows - moved, list - line, "список остался на старом месте окна и закрывает текст");
}
