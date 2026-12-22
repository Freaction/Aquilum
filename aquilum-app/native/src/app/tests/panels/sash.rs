use masonry::core::{CursorIcon, WidgetId};
use masonry::kurbo::Point;

use super::*;
use crate::app::tests::adaptive::{bounds, resize_to};
use crate::interface::Side;
use crate::ui::keymap::gesture::SASH_REACH;

const PHONE: (f64, u32) = (883.0, 412);

fn phone() -> Harness {
    let mut h = Harness::new();
    h.app.interface.set_width(Side::Sidebar, Some(200.0));
    h.app.interface.set_width(Side::Panel, Some(200.0));
    resize_to(&mut h, PHONE.0, PHONE.1);
    h
}

fn sash(h: &Harness, side: Side) -> WidgetId {
    let chrome = h.app.chrome.as_ref().unwrap();
    if side == Side::Sidebar { chrome.sidebar_sash } else { chrome.panel_parts.sash }
}

fn border(h: &Harness, side: Side) -> f64 {
    bounds(h, sash(h, side)).center().x
}

fn near(h: &Harness, x: f64, y: f64) -> Option<Point> {
    h.app.sash_near(&h.root, Point::new(x, y), 1.0)
}

fn cursor_at(h: &mut Harness, at: Point) -> CursorIcon {
    h.root.handle_pointer_event(moved(TOUCH, pointer_at(at.x, at.y, 1.0)));
    h.root.cursor_icon()
}

#[test]
fn a_finger_beside_a_border_finds_it_on_a_phone_lying_on_its_side() {
    let mut h = phone();
    for side in [Side::Sidebar, Side::Panel] {
        let edge = border(&h, side);
        for off in [-SASH_REACH, -10.0, 0.0, 10.0, SASH_REACH] {
            let found = near(&h, edge + off, 250.0);
            assert_eq!(found, Some(Point::new(edge, 250.0)), "{side:?} {off}");
            assert_eq!(cursor_at(&mut h, found.unwrap()), CursorIcon::EwResize, "{side:?} {off}");
        }
        for off in [-SASH_REACH - 1.0, SASH_REACH + 1.0] {
            assert_eq!(near(&h, edge + off, 250.0), None, "{side:?} {off}: жест далеко от границы принадлежит странице");
        }
    }
}

#[test]
fn the_window_scale_is_taken_into_account() {
    let h = phone();
    let edge = border(&h, Side::Sidebar);
    let found = h.app.sash_near(&h.root, Point::new((edge + 20.0) * 2.625, 250.0 * 2.625), 2.625).unwrap();
    assert!((found - Point::new(edge * 2.625, 250.0 * 2.625)).hypot() < 1e-6, "{found:?}");
}

#[test]
fn a_hidden_panel_and_a_narrow_screen_have_no_border_to_drag() {
    let mut h = phone();
    let edge = border(&h, Side::Sidebar);
    h.app.set_sidebar(&mut h.root, false);
    h.settle();
    assert_eq!(near(&h, edge, 250.0), None, "дерево скрыто");
    h.app.set_sidebar(&mut h.root, true);
    h.settle();
    assert!(near(&h, edge, 250.0).is_some(), "дерево вернулось");
    resize_to(&mut h, 412.0, 883);
    for x in 0..42 {
        assert_eq!(near(&h, f64::from(x) * 10.0, 250.0), None, "в узком окне ширина шторок не меняется: {x}");
    }
}

#[test]
fn an_open_window_covers_the_border() {
    let mut h = phone();
    h.app.open_settings(&mut h.root);
    h.settle();
    let edge = Point::new(border(&h, Side::Sidebar), 250.0);
    assert_ne!(cursor_at(&mut h, edge), CursorIcon::EwResize, "граница потянулась сквозь окно настроек");
}

#[test]
fn a_dragged_border_follows_the_finger_and_is_remembered() {
    for (side, dx) in [(Side::Sidebar, 60.0_f64), (Side::Panel, -60.0)] {
        let mut h = phone();
        let start = border(&h, side);
        let grab = near(&h, start + dx.signum() * 15.0, 250.0).unwrap();
        h.drag_with((grab.x, grab.y), (grab.x + dx, grab.y + 4.0), TOUCH);
        h.settle();
        assert_eq!(border(&h, side), start + dx, "{side:?}");
        assert_eq!(h.app.interface.width(side), Some(260.0), "{side:?}: ширина не сохранилась");
    }
}
