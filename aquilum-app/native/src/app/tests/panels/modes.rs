use super::*;
use crate::app::tests::adaptive::{bounds, resize_to};
use crate::interface::Side;
use crate::ui::widgets::BAR_HEIGHT;
use masonry::kurbo::Rect;

fn panel(width: f64) -> (Rect, Vec<Rect>, Option<Rect>, f64) {
    let mut h = Harness::new();
    h.app.interface.set_width(Side::Panel, Some(width));
    resize_to(&mut h, 1400.0, 800);
    let chrome = h.app.chrome.as_ref().unwrap();
    let panel = bounds(&h, chrome.panel.id());
    let buttons = chrome.panel_parts.modes.ids().into_iter().map(|id| bounds(&h, id)).collect();
    let controls = h.app.controls.map(|_| Rect::new(1400.0 - crate::ui::controls_width(), 0.0, 1400.0, BAR_HEIGHT));
    (panel, buttons, controls, bounds(&h, chrome.panel_parts.body.id()).y0)
}

#[test]
fn every_mode_button_stays_in_sight_at_any_panel_width() {
    for width in [100.0, 180.0, 196.0, 220.0, 260.0, 300.0, 320.0, 333.0, 334.0, 335.0, 340.0, 360.0, 480.0] {
        let (panel, buttons, controls, _) = panel(width);
        assert_eq!(buttons.len(), 5);
        for (index, button) in buttons.iter().enumerate() {
            assert!(button.x0 >= panel.x0 && button.x1 <= panel.x1, "{width}: кнопка {index} за краем: {button:?} {panel:?}");
            assert!(controls.is_none_or(|controls| controls.intersect(*button).area() == 0.0), "{width}: кнопка {index} под кнопками окна: {button:?}");
        }
    }
}

#[test]
fn the_buttons_take_a_second_row_only_when_the_window_buttons_leave_no_room() {
    let own = crate::ui::titlebar::OWN_CONTROLS;
    for (width, second) in [(220.0, own), (320.0, own), (360.0, false), (480.0, false)] {
        let (_, buttons, _, body) = panel(width);
        let top = if second { BAR_HEIGHT + crate::ui::tokens::size::BORDER_1 } else { 0.0 };
        assert!(buttons.iter().all(|button| (top..top + BAR_HEIGHT).contains(&button.center().y)), "{width}: {buttons:?}");
        assert!((body - top - BAR_HEIGHT).abs() <= 1.0, "{width}: список начинается с {body}");
    }
}

#[test]
fn the_header_is_painted_like_the_window_buttons_beside_it() {
    for width in [220.0, 480.0] {
        let mut h = Harness::new();
        h.app.interface.set_width(Side::Panel, Some(width));
        resize_to(&mut h, 1400.0, 800);
        let panel = bounds(&h, h.app.chrome.as_ref().unwrap().panel.id());
        let pixels = h.frame(1400, 800, 1.0).frame_pixels().to_vec();
        let at = |x: f64, y: f64| pixels[y as usize * 1400 + x as usize];
        for y in [2.0, BAR_HEIGHT - 2.0, BAR_HEIGHT] {
            assert_eq!(at(panel.x0 + 3.0, y), at(1398.0, y), "{width}: шапка панели отличается от кнопок окна на высоте {y}");
        }
        assert_ne!(at(panel.x0 + 3.0, 2.0), at(panel.x0 + 3.0, 300.0), "{width}: у шапки цвет списка");
    }
}
