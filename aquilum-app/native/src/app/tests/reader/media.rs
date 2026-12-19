use std::path::{Path, PathBuf};
use std::time::Duration;

use masonry::core::WidgetId;

use super::*;
use crate::ui::editor::resolve::Request;
use crate::ui::viewer::Viewer;

fn picture(h: &Harness, name: &str) -> PathBuf {
    sized(h, name, 64, 48)
}

fn sized(h: &Harness, name: &str, width: u32, height: u32) -> PathBuf {
    let file = h.vault.path().join(name);
    image::RgbaImage::from_pixel(width, height, image::Rgba([200, 30, 30, 255])).save(&file).unwrap();
    file
}

fn tab_viewer(h: &Harness) -> WidgetId {
    h.app.viewer.as_ref().expect("просмотр во вкладке не открылся").view.id()
}

fn seen<R>(h: &Harness, id: WidgetId, read: impl FnOnce(&Viewer) -> R) -> R {
    read(h.root.get_widget(id).and_then(|w| w.downcast::<Viewer>()).expect("виджет просмотра").inner())
}

fn overlay(h: &Harness) -> Option<WidgetId> {
    match h.app.popup {
        Some(Popup::Viewer { layer }) => Some(layer),
        _ => None,
    }
}

fn size(h: &Harness, id: WidgetId) -> Option<(u32, u32)> {
    seen(h, id, |viewer| viewer.shown().map(|image| (image.image.width, image.image.height)))
}

fn wait(h: &mut Harness, id: WidgetId, done: impl Fn((u32, u32)) -> bool) -> Option<(u32, u32)> {
    for _ in 0..200 {
        let _ = h.root.redraw();
        crate::ui::timer::fire(&mut h.root, std::time::Instant::now());
        h.anim(Duration::from_millis(16));
        if size(h, id).is_some_and(&done) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    size(h, id)
}

fn sharp(h: &mut Harness, id: WidgetId) -> Option<(u32, u32)> {
    wait(h, id, |size| size == (64, 48))
}

fn press_full(h: &mut Harness, id: WidgetId) {
    let button = seen(h, id, Viewer::full_button);
    let origin = h.root.get_widget(id).unwrap().ctx().bounding_box().origin().to_vec2();
    let at = button.center() + origin;
    h.click(at.x, at.y);
}

fn open_from_sidebar(h: &mut Harness, file: &Path) {
    assert!(h.app.open_in(&mut h.root, file.to_path_buf(), true), "клик в сайдбаре по {} ничего не открыл", file.display());
    h.deliver();
}

#[test]
fn a_picture_from_the_sidebar_opens_in_its_own_tab() {
    let mut h = Harness::new();
    let note = h.write_note("Заметка.md", "текст\n");
    h.open(note);
    let file = picture(&h, "Фото.png");
    open_from_sidebar(&mut h, &file);
    assert_eq!((h.app.tabs.tabs().len(), h.app.tabs.active().label()), (2, "Фото".to_owned()), "картинка не открылась своей вкладкой");
    assert!(overlay(&h).is_none(), "картинка из сайдбара легла поверх заметки, а не во вкладку");
    let id = tab_viewer(&h);
    assert_eq!(sharp(&mut h, id), Some((64, 48)), "картинка во вкладке не показалась");
    open_from_sidebar(&mut h, &file);
    assert_eq!(h.app.tabs.tabs().len(), 2, "повторный клик открыл вторую вкладку той же картинки");
    let note_tab = h.app.tabs.tabs()[0].id;
    h.app.tabs.select(note_tab);
    h.app.show_active(&mut h.root);
    h.deliver();
    assert!(h.app.viewer.is_none(), "картинка осталась в памяти за другой вкладкой");
    let mut h = h.restarted(1.0);
    let media_tab = h.app.tabs.tabs()[1].id;
    h.app.tabs.select(media_tab);
    h.app.show_active(&mut h.root);
    assert_eq!(h.app.tabs.active().label(), "Фото", "вкладка картинки не пережила перезапуск");
    let id = tab_viewer(&h);
    assert_eq!(sharp(&mut h, id), Some((64, 48)));
    h.app.back(&mut h.root);
    h.deliver();
    assert!(h.app.viewer.is_none() && h.app.tabs.active().path().is_some(), "«Назад» не вернул от картинки к заметке");
}

#[test]
fn a_video_from_the_sidebar_opens_in_its_tab_and_its_full_screen_button_lifts_it_over() {
    let mut h = Harness::new();
    let video = h.vault.path().join("Клип.mp4");
    std::fs::write(&video, "кадры").unwrap();
    open_from_sidebar(&mut h, &video);
    assert_eq!(h.app.tabs.active().label(), "Клип");
    let id = tab_viewer(&h);
    press_full(&mut h, id);
    assert!(overlay(&h).is_some(), "кнопка не развернула видео на весь экран");
    h.escape();
    assert!(overlay(&h).is_none() && h.app.viewer.is_some(), "Escape закрыл не полный экран, а вкладку видео");
}

#[test]
fn a_picture_opened_in_a_note_lies_over_it_at_once_and_sharpens_in_the_background() {
    let mut h = Harness::new();
    let note = h.write_note("Заметка.md", "![](Фото.png)\n");
    h.open(note);
    let file = picture(&h, "Фото.png");
    let preview = crate::render::from_rgba(vec![0, 0, 0, 255], 1, 1, masonry::peniko::ImageAlphaType::Alpha).unwrap();
    h.app.on_editor_request(&mut h.root, Request::View(preview, Some(file)));
    let layer = overlay(&h).expect("картинка из заметки не легла поверх неё");
    assert_eq!(size(&h, layer), Some((1, 1)), "открытие ждало декодирования вместо превью");
    assert_eq!(sharp(&mut h, layer), Some((64, 48)), "чёткая картинка не подтянулась в фоне");
    assert_eq!(h.app.tabs.tabs().len(), 1, "картинка из заметки открыла вкладку");
}

#[test]
fn a_preview_sharp_enough_for_the_screen_is_not_decoded_again() {
    let mut h = Harness::new();
    let note = h.write_note("Заметка.md", "![](Фото.png)\n");
    h.open(note);
    let file = picture(&h, "Фото.png");
    let preview = crate::images::decode(&std::fs::read(&file).unwrap()).unwrap();
    let pixels = preview.image.data.id();
    h.app.on_editor_request(&mut h.root, Request::View(preview, Some(file)));
    let layer = overlay(&h).unwrap();
    for _ in 0..8 {
        wait(&mut h, layer, |_| true);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(seen(&h, layer, |viewer| viewer.shown().map(|image| image.image.data.id())), Some(pixels), "чёткое превью декодировалось второй раз");
}

#[test]
fn a_picture_is_decoded_for_the_room_it_has_and_sharpens_when_the_room_grows() {
    let mut h = Harness::new();
    let file = sized(&h, "Панорама.png", 640, 480);
    crate::app::tests::adaptive::resize_to(&mut h, 420.0, 320);
    open_from_sidebar(&mut h, &file);
    let id = tab_viewer(&h);
    let (width, height) = wait(&mut h, id, |_| true).expect("картинка не показалась");
    let room = h.root.get_widget(id).unwrap().ctx().bounding_box().size();
    assert!(width < 640 && f64::from(width) <= room.width && f64::from(height) <= room.height, "в окне {room:?} декодировано {width}x{height}: больше, чем видно");
    crate::app::tests::adaptive::resize_to(&mut h, 1400.0, 900);
    assert_eq!(wait(&mut h, id, |size| size == (640, 480)), Some((640, 480)), "после роста окна картинка осталась мутной");
}

#[test]
fn a_picture_in_a_tab_zooms_under_the_pointer_moves_and_drops_the_large_buffer_on_the_way_back() {
    use crate::ui::keymap::Command;
    let mut h = Harness::new();
    let file = sized(&h, "Фото.png", 2400, 300);
    open_from_sidebar(&mut h, &file);
    let id = tab_viewer(&h);
    let usual = wait(&mut h, id, |_| true).unwrap();
    assert!(usual.0 <= 1600);
    let fitted = seen(&h, id, Viewer::place);
    for _ in 0..14 {
        assert!(h.app.reader_zoom(&mut h.root, Command::ZoomIn));
    }
    let zoomed = seen(&h, id, Viewer::place);
    assert!((zoomed.width() / fitted.width() - 1.2f64.powi(14)).abs() < 1e-6 && (zoomed.center() - fitted.center()).hypot() < 1e-6);
    assert_eq!(wait(&mut h, id, |size| size == (2400, 300)), Some((2400, 300)), "увеличенная картинка осталась мутной при ширине {zoomed:?}");
    let large = seen(&h, id, |viewer| viewer.shown().unwrap().image.data.id());
    let at = h.root.get_widget(id).unwrap().ctx().bounding_box().center();
    h.pointer_move(at.x, at.y);
    assert!(!crate::ui::keymap::pointer::drags(h.root.cursor_icon()), "палец берёт картинку как ползунок, без инерции");
    h.scroll((at.x, at.y), 1.0, (-40.0, 0.0));
    h.deliver();
    let moved = seen(&h, id, Viewer::place);
    assert!((moved.x0 - zoomed.x0 + 40.0).abs() < 1e-6, "{zoomed:?} {moved:?}");
    h.scroll((at.x, at.y), 1.0, (-100_000.0, 0.0));
    h.deliver();
    let edge = seen(&h, id, Viewer::place);
    let room = h.root.get_widget(id).unwrap().ctx().bounding_box().size();
    assert!((edge.x1 - room.width).abs() < 1e-6, "картинка уехала за край: {edge:?} в {room:?}");
    let press = |h: &mut Harness, index: usize| {
        let id = h.app.viewer.as_ref().unwrap().controls[index];
        let at = h.root.get_widget(id).unwrap().ctx().bounding_box().center();
        h.click(at.x, at.y);
        h.deliver();
    };
    press(&mut h, 0);
    assert!((seen(&h, id, Viewer::place).width() - zoomed.width() / 1.2).abs() < 1e-6, "кнопка «Уменьшить» не сработала");
    press(&mut h, 1);
    assert!((seen(&h, id, Viewer::place).width() - zoomed.width()).abs() < 1e-6, "кнопка «Увеличить» не сработала");
    h.snapshot("picture-zoomed.png");
    press(&mut h, 2);
    h.snapshot("picture-tab.png");
    assert_eq!(seen(&h, id, Viewer::place), fitted);
    assert!(wait(&mut h, id, |size| size.0 <= 1600).unwrap().0 <= 1600, "крупный буфер остался после возврата к обычному размеру");
    let _ = h.root.redraw();
    assert!(!crate::render::pixels_alive(large), "крупный буфер не освободился");
}
