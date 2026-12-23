use super::media::{open_from_sidebar, seen, tab_viewer, wait};
use super::*;
use crate::ui::keymap::Command;
use crate::ui::viewer::Viewer;

#[test]
fn a_drawing_in_a_tab_fills_the_room_and_stays_sharp_when_zoomed() {
    let mut h = Harness::new();
    let file = h.vault.path().join("Значок.svg");
    std::fs::write(&file, r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="12" fill="#c33"/></svg>"##).unwrap();
    open_from_sidebar(&mut h, &file);
    let id = tab_viewer(&h);
    let usual = wait(&mut h, id, |_| true).unwrap();
    let place = seen(&h, id, Viewer::place);
    assert!(place.width() > 200.0 && f64::from(usual.0) >= place.width(), "значок показан крупно и чётко: {place:?} {usual:?}");
    for _ in 0..14 {
        assert!(h.app.reader_zoom(&mut h.root, Command::ZoomIn));
    }
    assert!(wait(&mut h, id, |size| size.0 > 3000).is_some_and(|size| size.0 > 3000), "увеличенный рисунок остался мутным");
}
