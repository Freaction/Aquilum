use masonry::core::{PointerGesture, PointerGestureEvent, WidgetId};
use masonry::kurbo::Rect;

use super::media::{open_from_sidebar, overlay, press_full, seen, sized, tab_viewer};
use super::*;
use crate::ui::editor::resolve::Request;
use crate::ui::keymap::Command;
use crate::ui::viewer::Viewer;

const CENTER: (f64, f64) = (500.0, 300.0);

fn full(h: &mut Harness, file: &std::path::Path) -> WidgetId {
    let preview = crate::images::decode(&std::fs::read(file).unwrap()).unwrap();
    show(h, Request::View(preview, Some(file.to_path_buf())))
}

fn remember_frame(h: &Harness, video: &std::path::Path) {
    let frame = crate::images::decode(&std::fs::read(sized(h, "Кадр.png", 1200, 600)).unwrap()).unwrap();
    crate::images::remember(video, &crate::images::Picture { natural: (1200, 600), vector: false, image: frame });
}

fn full_video(h: &mut Harness) -> WidgetId {
    let note = h.write_note("Заметка.md", "текст");
    h.open(note);
    let video = h.vault.path().join("Клип.mp4");
    std::fs::write(&video, "кадры").unwrap();
    remember_frame(h, &video);
    let editor = h.app.editor_id().unwrap();
    show(h, Request::Watch { video, editor })
}

fn show(h: &mut Harness, request: Request) -> WidgetId {
    h.app.on_editor_request(&mut h.root, request);
    h.settle();
    overlay(h).expect("просмотр не открылся на весь экран")
}

fn place(h: &Harness, layer: WidgetId) -> Rect {
    seen(h, layer, Viewer::place)
}

fn pinch(h: &mut Harness, at: (f64, f64), delta: f32) {
    let event = PointerGestureEvent { pointer: TOUCH, gesture: PointerGesture::Pinch(delta), state: pointer_at(at.0, at.1, 1.0) };
    h.root.handle_pointer_event(PointerEvent::Gesture(event));
    h.deliver();
}

fn zooms_and_moves(h: &mut Harness, layer: WidgetId) {
    let fitted = place(h, layer);
    pinch(h, CENTER, 1.0);
    let zoomed = place(h, layer);
    assert!((zoomed.width() / fitted.width() - 2.0).abs() < 1e-6 && (zoomed.center() - fitted.center()).hypot() < 1e-6, "{fitted:?} {zoomed:?}");
    h.scroll(CENTER, 1.0, (-60.0, 0.0));
    h.deliver();
    assert!((place(h, layer).x0 - zoomed.x0 + 60.0).abs() < 1e-6, "кадр не сдвинулся за пальцем");
    h.drag(CENTER, (CENTER.0 + 40.0, CENTER.1));
    assert!((place(h, layer).x0 - zoomed.x0 + 20.0).abs() < 1e-6, "мышь не сдвинула кадр");
    pinch(h, CENTER, -0.9);
    assert_eq!(place(h, layer), fitted, "кадр стал меньше экрана");
    h.drag(CENTER, (CENTER.0 + 40.0, CENTER.1));
    assert!(h.root.has_widget(layer), "протяжка закрыла просмотр");
    for (command, factor) in [(Command::ZoomIn, 1.2), (Command::ZoomReset, 1.0)] {
        h.app.command(&mut h.root, command);
        h.deliver();
        assert!((place(h, layer).width() / fitted.width() - factor).abs() < 1e-6, "{command:?} с клавиатуры не сработал");
    }
    pinch(h, CENTER, 1.0);
    h.click(CENTER.0, CENTER.1);
}

#[test]
fn a_full_screen_picture_zooms_by_pinch_moves_under_the_finger_and_closes_by_a_tap_only() {
    let mut h = Harness::new();
    let file = sized(&h, "Фото.png", 1200, 600);
    let layer = full(&mut h, &file);
    zooms_and_moves(&mut h, layer);
    assert!(!h.root.has_widget(layer) && h.app.popup.is_none(), "тап не закрыл просмотр");
}

#[test]
fn a_full_screen_video_zooms_and_moves_the_same_way_and_a_tap_leaves_it_open() {
    let mut h = Harness::new();
    let layer = full_video(&mut h);
    zooms_and_moves(&mut h, layer);
    assert!(h.root.has_widget(layer), "тап закрыл видео вместо паузы");
    press_full(&mut h, layer);
    assert!(!h.root.has_widget(layer), "кнопка полного экрана не сработала на увеличенном видео");
}

#[test]
fn dragging_the_track_of_a_zoomed_video_seeks_and_does_not_move_the_frame() {
    let mut h = Harness::new();
    let layer = full_video(&mut h);
    pinch(&mut h, CENTER, 1.0);
    let zoomed = place(&h, layer);
    let track = seen(&h, layer, |viewer| viewer.controls().track().center());
    h.drag((track.x, track.y), (track.x + 80.0, track.y));
    assert_eq!(place(&h, layer), zoomed, "перемотка сдвинула кадр");
}

#[test]
fn releasing_the_press_that_opened_the_picture_does_not_close_it() {
    let mut h = Harness::new();
    let file = sized(&h, "Фото.png", 1200, 600);
    let layer = full(&mut h, &file);
    h.root.handle_pointer_event(PointerEvent::Up(primary(pointer_at(CENTER.0, CENTER.1, 1.0))));
    h.deliver();
    assert!(h.root.has_widget(layer));
}

#[test]
fn a_video_in_a_tab_zooms_and_moves_and_keeps_its_zoom() {
    let mut h = Harness::new();
    let video = h.vault.path().join("Клип.mp4");
    std::fs::write(&video, "кадры").unwrap();
    remember_frame(&h, &video);
    open_from_sidebar(&mut h, &video);
    let id = tab_viewer(&h);
    wait_until(3000, 5, || {
        h.anim(std::time::Duration::from_millis(16));
        seen(&h, id, |viewer| viewer.shown().is_some())
    });
    let fitted = place(&h, id);
    pinch(&mut h, CENTER, 1.0);
    let zoomed = place(&h, id);
    assert!((zoomed.width() / fitted.width() - 2.0).abs() < 1e-6, "{fitted:?} {zoomed:?}");
    h.scroll(CENTER, 1.0, (-60.0, 0.0));
    h.settle();
    assert!((place(&h, id).x0 - zoomed.x0 + 60.0).abs() < 1e-6, "сдвиг сбросил масштаб видео во вкладке");
}

#[test]
#[ignore]
fn a_video_shows_its_length_before_it_starts_and_plays_on_the_full_screen_and_goes_on_in_its_tab() {
    let mut h = Harness::new();
    let video = h.vault.path().join("Клип.mp4");
    std::fs::copy(std::env::var("AQ_VIDEO").unwrap(), &video).unwrap();
    open_from_sidebar(&mut h, &video);
    let id = tab_viewer(&h);
    let measured = wait_until(300, 10, || {
        h.anim(std::time::Duration::from_millis(16));
        crate::video::state(&video).is_some_and(|state| state.duration > 0.0)
    });
    assert!(measured, "длительность не видна до запуска");
    press_full(&mut h, id);
    let layer = overlay(&h).expect("видео не развернулось");
    assert!(crate::video::state(&video).is_some_and(|state| !state.playing && state.position == 0.0), "видео запустилось само");
    h.click(CENTER.0, CENTER.1);
    assert!(crate::video::state(&video).is_some_and(|state| state.playing), "нажатие в полном экране не запустило видео");
    press_full(&mut h, layer);
    assert!(overlay(&h).is_none() && crate::video::state(&video).is_some(), "видео оборвалось при возврате во вкладку");
    h.app.command(&mut h.root, Command::CloseTab);
    h.deliver();
    assert!(crate::video::state(&video).is_none(), "видео закрытой вкладки продолжает играть");
}
