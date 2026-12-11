use super::*;
use crate::app::dictation::Control;

fn scrolled(h: &mut Harness, frames: &mut Frames, dy: f64, label: &str) -> Report {
    h.scroll((f64::from(frames.width) * 0.55, f64::from(frames.height) * 0.5), frames.scale, (0.0, dy));
    h.anim(std::time::Duration::from_millis(16));
    drawn(h, frames, label)
}

fn drawn(h: &mut Harness, frames: &mut Frames, label: &str) -> Report {
    let report = frames.draw(h);
    assert_eq!(report.differ, 0, "{label}: расхождение с полной отрисовкой в {} пикселях", report.differ);
    report
}

#[test]
fn text_scrolls_under_a_resting_overlay_without_repainting_it() {
    if !aquilum_core::speech::supported() { return; }
    let mut h = setup(FIXED, &plain_body(80));
    let slot = h.app.chrome.as_ref().unwrap().dictation.get(&h.root).unwrap();
    let pill = slot.children()[0].children()[0].ctx().bounding_box().scale_from_origin(FIXED.scale);
    let control = |h: &Harness, which| rect_of(h, h.app.spoken.control(which).unwrap(), FIXED.scale).center();
    let mut frames = Frames::new(&mut h, FIXED, true);
    let rests = |report: Report, label: &str| assert!(report.rects.iter().all(|r| f64::from(r.3) < pill.height() / 2.0), "{label}: под накладкой перерисовано больше открывшейся полосы: {:?}", report.rects);
    scrolled(&mut h, &mut frames, -31.0, "первый сдвиг");
    for (i, dy) in [-31.0, -31.0, 19.0, 19.0, -31.0].into_iter().enumerate() {
        rests(scrolled(&mut h, &mut frames, dy, "сдвиг"), &format!("сдвиг {i}"));
    }
    let start = control(&h, Control::Toggle);
    pointer(&mut h, start.x, start.y, FIXED.scale, false);
    assert!(drawn(&mut h, &mut frames, "наведение").raster > 0, "наведение не перерисовало значок");
    for label in ["сдвиг после наведения", "накладка снова отдельно"] {
        scrolled(&mut h, &mut frames, -31.0, label);
    }
    rests(scrolled(&mut h, &mut frames, -31.0, "после наведения"), "после наведения");
    let menu = control(&h, Control::Sources);
    click_at(&mut h, (menu.x, menu.y), FIXED.scale);
    assert!(matches!(h.app.popup, Some(Popup::Menu { .. })), "меню источника не открылось");
    drawn(&mut h, &mut frames, "меню поверх накладки");
    h.escape();
    assert!(h.app.popup.is_none(), "меню источника не закрылось");
    drawn(&mut h, &mut frames, "меню закрыто");
    for label in ["сдвиг после меню", "накладка снова отдельно"] {
        scrolled(&mut h, &mut frames, 19.0, label);
    }
    rests(scrolled(&mut h, &mut frames, 19.0, "после меню"), "после меню");
    frames.partial.trim();
    for label in ["после сброса кэшей", "сдвиг после сброса", "накладка снова отдельно"] {
        scrolled(&mut h, &mut frames, -31.0, label);
    }
    rests(scrolled(&mut h, &mut frames, -31.0, "после сброса"), "после сброса");
    for (dy, label) in [(-100_000.0, "в конец"), (19.0, "от конца"), (100_000.0, "в начало"), (-31.0, "от начала")] {
        scrolled(&mut h, &mut frames, dy, label);
    }
}
