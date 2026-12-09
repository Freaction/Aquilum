use super::*;

#[test]
fn note_reopens_at_saved_scroll_position() {
    use masonry::core::{PointerScrollEvent, ScrollDelta};
    let mut h = Harness::new();
    let long = h.vault.path().join("Длинная.md");
    let body: String = (0..300).map(|i| format!("Абзац {i}\n\n")).collect();
    std::fs::write(&long, &body).unwrap();
    let other = h.vault.path().join("Другая.md");
    std::fs::write(&other, "текст").unwrap();
    h.open(long.clone());
    let _ = h.root.redraw();
    let state = pointer_at(600.0, 300.0, 1.0);
    h.root.handle_pointer_event(PointerEvent::Scroll(PointerScrollEvent { pointer: MOUSE, delta: ScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -2500.0)), state }));
    h.deliver();
    let saved = note_offset(&h);
    assert!(saved > 2000.0, "прокрутка не сработала: {saved}");
    h.open(other);
    let _ = h.root.redraw();
    h.open(long);
    let _ = h.root.redraw();
    assert!(h.app.restore_view(&mut h.root), "позиция не восстановлена");
    let _ = h.root.redraw();
    let restored = note_offset(&h);
    assert!((restored - saved).abs() < 1.0, "сохранено {saved}, восстановлено {restored}");
}

fn long_note(h: &Harness) -> std::path::PathBuf {
    let path = h.vault.path().join("Длинная.md");
    let body: String = (0..400)
        .map(|i| match i % 4 {
            0 => format!("Абзац {i}: {}

", "длинный текст абзаца, который переносится на несколько строк, ".repeat(6)),
            1 => format!("## Заголовок {i}

"),
            _ => format!("Абзац {i}

"),
        })
        .collect();
    std::fs::write(&path, body).unwrap();
    path
}

#[test]
fn a_restarted_app_reopens_a_long_note_at_the_place_it_was_left() {
    use masonry::core::{PointerScrollEvent, ScrollDelta};
    let mut h = Harness::new();
    let long = long_note(&h);
    h.open(long);
    let _ = h.root.redraw();
    let state = pointer_at(600.0, 300.0, 1.0);
    h.root.handle_pointer_event(PointerEvent::Scroll(PointerScrollEvent { pointer: MOUSE, delta: ScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -9000.0)), state }));
    h.settle();
    h.deliver();
    h.app.capture_view(&h.root);
    let saved = h.app.view.expect("позиция запомнена");
    let mut h = h.restarted(1.0);
    h.app.restore(&mut h.root);
    h.parked();
    for _ in 0..3 {
        h.app.restore_view(&mut h.root);
        let _ = h.root.redraw();
    }
    h.app.capture_view(&h.root);
    let reopened = h.app.view.expect("позиция после перезапуска");
    assert_eq!(reopened.0, saved.0, "после перезапуска открылась другая часть заметки");
    assert!((reopened.1 - saved.1).abs() < 1.0, "сдвиг внутри абзаца: было {}, стало {}", saved.1, reopened.1);
}

fn varied_note(h: &Harness) -> std::path::PathBuf {
    let path = h.vault.path().join("Разная.md");
    let line = "длинный текст абзаца, который переносится на несколько строк, ".repeat(5);
    image::RgbaImage::from_pixel(300, 700, image::Rgba([40, 160, 210, 255])).save(h.vault.path().join("tall.png")).unwrap();
    let body: String = (0..240)
        .map(|i| match i % 7 {
            0 => format!("# Раздел {i}\n\n"),
            5 => "![[tall.png]]\n\n".to_owned(),
            1 => format!("```rust\n{}```\n\n", (0..12).map(|k| format!("let value_{k} = {i};\n")).collect::<String>()),
            2 => format!("> [!note] Выноска {i}\n> {line}\n> {line}\n\n"),
            3 => format!("| a | b |\n|---|---|\n{}\n", (0..6).map(|k| format!("| {k} | {line} |\n")).collect::<String>()),
            _ => format!("Абзац {i}: {line}\n\n"),
        })
        .collect();
    std::fs::write(&path, body).unwrap();
    path
}

fn frames(h: &mut Harness) {
    for _ in 0..60 {
        h.step();
        h.root.run_rewrite_passes();
        h.app.restore_view(&mut h.root);
        let _ = h.root.redraw();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    h.settle();
}

fn reopened(h: Harness) -> (usize, f64) {
    let mut h = h.restarted(1.0);
    h.app.restore(&mut h.root);
    h.parked();
    frames(&mut h);
    h.deliver();
    h.app.capture_view(&h.root);
    h.app.view.expect("позиция после перезапуска")
}

#[test]
fn code_callouts_tables_and_images_above_the_place_do_not_move_it_after_a_restart() {
    use masonry::core::{PointerScrollEvent, ScrollDelta};
    for shift in [-6000.0, -9000.0, -14000.0] {
        let mut h = Harness::new();
        let note = varied_note(&h);
        h.open(note);
        frames(&mut h);
        let state = pointer_at(600.0, 300.0, 1.0);
        h.root.handle_pointer_event(PointerEvent::Scroll(PointerScrollEvent { pointer: MOUSE, delta: ScrollDelta::PixelDelta(PhysicalPosition::new(0.0, shift)), state }));
        frames(&mut h);
        h.deliver();
        h.app.capture_view(&h.root);
        let saved = h.app.view.expect("позиция запомнена");
        let again = reopened(h);
        assert_eq!(again.0, saved.0, "{shift}: открылась другая часть заметки");
        assert!((again.1 - saved.1).abs() < 1.0, "{shift}: было {}, стало {}", saved.1, again.1);
    }
}

#[test]
fn a_place_reached_with_the_keyboard_is_remembered_too() {
    let mut h = Harness::new();
    let note = long_note(&h);
    h.open(note);
    let _ = h.root.redraw();
    h.focus_editor();
    for _ in 0..6 {
        h.key(Key::Named(NamedKey::PageDown), Modifiers::empty());
    }
    h.settle();
    h.deliver();
    let kept = h.app.view.expect("место после прокрутки клавишами не запомнено");
    assert!(kept.0 > 0);
    h.app.capture_view(&h.root);
    assert_eq!(h.app.view.map(|view| view.0), Some(kept.0), "запомнено не то место, что на экране");
    let again = reopened(h);
    assert_eq!(again.0, kept.0, "после перезапуска открылась другая часть заметки");
    assert!((again.1 - kept.1).abs() < 1.0, "сдвиг внутри абзаца: было {}, стало {}", kept.1, again.1);
}


