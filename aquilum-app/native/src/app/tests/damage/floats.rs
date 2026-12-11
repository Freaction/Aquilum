use super::*;
use crate::app::dictation::Control;

const DESK: Spec = Spec { scale: 1.0, width: 1000, height: 600 };
const PHONE: Spec = Spec { scale: 1.0, width: 412, height: 860 };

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
    let mut h = setup(DESK, &plain_body(80));
    let slot = h.app.chrome.as_ref().unwrap().dictation.get(&h.root).unwrap();
    let pill = slot.children()[0].children()[0].ctx().bounding_box().scale_from_origin(DESK.scale);
    let control = |h: &Harness, which| rect_of(h, h.app.spoken.control(which).unwrap(), DESK.scale).center();
    let mut frames = Frames::new(&mut h, DESK, true);
    let rests = |report: Report, label: &str| assert!(report.rects.iter().all(|r| f64::from(r.3) < pill.height() / 2.0), "{label}: под накладкой перерисовано больше открывшейся полосы: {:?}", report.rects);
    scrolled(&mut h, &mut frames, -31.0, "первый сдвиг");
    for (i, dy) in [-31.0, -31.0, 19.0, 19.0, -31.0].into_iter().enumerate() {
        rests(scrolled(&mut h, &mut frames, dy, "сдвиг"), &format!("сдвиг {i}"));
    }
    let start = control(&h, Control::Toggle);
    pointer(&mut h, start.x, start.y, DESK.scale, false);
    assert!(drawn(&mut h, &mut frames, "наведение").raster > 0, "наведение не перерисовало значок");
    for label in ["сдвиг после наведения", "накладка снова отдельно"] {
        scrolled(&mut h, &mut frames, -31.0, label);
    }
    rests(scrolled(&mut h, &mut frames, -31.0, "после наведения"), "после наведения");
    let menu = control(&h, Control::Sources);
    click_at(&mut h, (menu.x, menu.y), DESK.scale);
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


fn keyboard(h: &mut Harness, frames: &mut Frames, height: f64, label: &str) {
    h.app.fit_window(&mut h.root, h.app.window, masonry::kurbo::Insets::new(0.0, 0.0, 0.0, height));
    h.settle();
    drawn(h, frames, label);
}

#[test]
fn the_capsule_stays_visible_when_it_floats_over_a_covered_scroll_thumb() {
    if !aquilum_core::speech::supported() { return; }
    for (spec, paragraphs) in [(DESK, 9), (PHONE, 12)] {
        let mut h = setup(spec, &plain_body(paragraphs));
        let mut frames = Frames::new(&mut h, spec, true);
        scrolled(&mut h, &mut frames, -100_000.0, "в конец");
        keyboard(&mut h, &mut frames, 300.0, "клавиатура открылась");
        for i in 0..2 {
            scrolled(&mut h, &mut frames, 19.0, &format!("{paragraphs} абзацев, сдвиг над клавиатурой {i}"));
        }
        keyboard(&mut h, &mut frames, 0.0, "клавиатура закрылась");
        for i in 0..2 {
            scrolled(&mut h, &mut frames, -19.0, &format!("{paragraphs} абзацев, сдвиг без клавиатуры {i}"));
        }
    }
}

#[test]
fn the_floating_capsule_survives_a_tap_the_setting_and_a_cache_reset() {
    if !aquilum_core::speech::supported() { return; }
    let mut h = setup(DESK, &plain_body(9));
    let mut frames = Frames::new(&mut h, DESK, true);
    scrolled(&mut h, &mut frames, -100_000.0, "в конец");
    scrolled(&mut h, &mut frames, 19.0, "у конца");
    click_at(&mut h, (f64::from(DESK.width) * 0.4, f64::from(DESK.height) * 0.5), DESK.scale);
    drawn(&mut h, &mut frames, "тап по тексту");
    scrolled(&mut h, &mut frames, 19.0, "после тапа");
    for shown in [false, true] {
        let mut config = h.config();
        config.dictation.show_button = shown;
        h.app.workspace.core.settings.update_config(config).unwrap();
        h.app.refresh_dictation_controls(&mut h.root);
        drawn(&mut h, &mut frames, &format!("значок {shown}"));
        scrolled(&mut h, &mut frames, 19.0, &format!("значок {shown}"));
    }
    frames.partial.trim();
    drawn(&mut h, &mut frames, "сброс кэшей");
    scrolled(&mut h, &mut frames, 19.0, "после сброса");
}

#[test]
fn the_recording_capsule_never_blinks_while_dictation_writes_and_the_text_follows() {
    use crate::dictation::{Level, Phase, Source};
    use crate::ui::editor::TextEditor;
    if !aquilum_core::speech::supported() { return; }
    for animations in [true, false] {
        crate::ui::motion::set(animations);
        let mut h = setup(DESK, &plain_body(9));
        let mut frames = Frames::new(&mut h, DESK, true);
        scrolled(&mut h, &mut frames, -100_000.0, "в конец");
        let body = h.app.note_ids.as_ref().unwrap().body;
        body.edit(&mut h.root, |mut editor| {
            let end = editor.widget.rope().byte_len();
            TextEditor::select_byte_range(&mut editor, end, end);
        });
        h.app.dictate_here(&mut h.root);
        let mut said = String::new();
        for i in 0..7u8 {
            h.app.dictation.level(vec![Level { source: Source::Microphone, value: i * 5 % 13, lost: false, devices: vec!["Микрофон".into()] }]);
            if i % 2 == 0 {
                said.push_str(" ещё несколько слов диктовки, которые переносят строку");
                h.app.dictation.hear(Phase::Listening, vec![(None, aquilum_core::speech::Update::Draft(said.clone()))]);
            }
            h.app.on_dictation(&mut h.root);
            h.anim(std::time::Duration::from_millis(40));
            drawn(&mut h, &mut frames, &format!("анимации {animations}, кадр {i}"));
        }
    }
}

#[test]
fn switching_the_night_filter_repaints_the_floating_capsule() {
    if !aquilum_core::speech::supported() { return; }
    let mut h = setup(DESK, &plain_body(9));
    let mut frames = Frames::new(&mut h, DESK, true);
    scrolled(&mut h, &mut frames, -100_000.0, "в конец");
    for (theme, night) in [("night", "red"), ("night", "warm"), ("light", "red")] {
        let mut config = h.config();
        (config.ui.theme, config.ui.night) = (theme.into(), night.into());
        h.app.workspace.core.settings.update_config(config).unwrap();
        h.app.restyle(&mut h.root, false, None);
        frames.full = true;
        drawn(&mut h, &mut frames, &format!("{theme} {night}"));
        scrolled(&mut h, &mut frames, 19.0, &format!("{theme} {night}, сдвиг"));
    }
}
