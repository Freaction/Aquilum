use super::*;
use crate::ui::settings::Binding;

#[test]
fn stretching_and_scrolling_a_text_area_repaint_only_what_moved() {
    let spec = FIXED;
    let mut h = setup(spec, &plain_body(30));
    let root = h.vault.path().to_path_buf();
    h.app.spelling.learn(&root, Vec::new(), (0..400).map(|at| format!("слово{at:04}")).collect());
    h.app.show_settings(&mut h.root, crate::ui::settings::schema::Section::Spelling);
    h.settle();
    assert!(h.wait_for(|h| !h.app.spelling.words().is_empty()));
    h.settle();
    let id = h.binding("поле своих слов", |b| matches!(b, Binding::Area(..)));
    let frame = rect_of(&h, id, spec.scale);
    let mut frames = Frames::new(&mut h, spec, true);
    let slack = 8.0 * spec.scale;
    let strays = |report: &Report, allowed: Rect| report.causes.iter().filter(|cause| cause.area() > 0.0 && allowed.union(**cause).area() > allowed.area()).copied().collect::<Vec<_>>();

    let (x, y) = (frame.center().x, frame.center().y);
    pointer(&mut h, x, y, spec.scale, false);
    let _ = frames.draw(&mut h);
    for step in 1..=5 {
        h.scroll((x, y), spec.scale, (0.0, -15.0));
        let report = frames.draw(&mut h);
        report.print(&format!("прокрутка {step}"));
        assert_eq!(report.differ, 0, "прокрутка {step}: частичный кадр расходится с полным");
        assert_eq!(strays(&report, frame.inflate(slack, slack)), [], "прокрутка {step}: перерисовано вне поля");
    }

    let (x, y) = (frame.x1 - 6.0 * spec.scale, frame.y1 - 6.0 * spec.scale);
    pointer(&mut h, x, y, spec.scale, false);
    let _ = frames.draw(&mut h);
    press(&mut h, x, y, spec.scale);
    h.deliver();
    let _ = frames.draw(&mut h);
    let below = Rect::new(0.0, frame.y0 - slack, f64::from(spec.width), f64::from(spec.height));
    for step in 1..=5 {
        pointer(&mut h, x, y + f64::from(step) * 6.0 * spec.scale, spec.scale, true);
        h.deliver();
        let report = frames.draw(&mut h);
        report.print(&format!("уголок {step}"));
        assert_eq!(report.differ, 0, "уголок {step}: частичный кадр расходится с полным");
        assert_eq!(strays(&report, below), [], "уголок {step}: перерисовано то, что выше поля");
    }
    release(&mut h, x, y + 30.0 * spec.scale, spec.scale);
    h.deliver();
    let _ = frames.draw(&mut h);
    assert_eq!(frames.draw(&mut h).raster, 0, "без движения поле ничего не рисует");
}
