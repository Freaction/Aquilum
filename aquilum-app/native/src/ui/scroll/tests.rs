use std::sync::Arc;
use std::time::Duration;

use masonry::app::{RenderRoot, RenderRootOptions, WindowSizePolicy};
use masonry::core::{NewWidget, PointerEvent, PointerScrollEvent, ScrollDelta, WidgetTag, WindowEvent};
use masonry::dpi::{PhysicalPosition, PhysicalSize};
use masonry::layout::Length;
use masonry::widgets::SizedBox;

use super::ScrollArea;

const TAG: WidgetTag<ScrollArea<SizedBox>> = WidgetTag::named("прокрутка");
use crate::test_dir::{MOUSE, pointer_at};

fn root() -> RenderRoot {
    let content = NewWidget::new(SizedBox::empty().height(Length::px(5000.0)));
    let options = RenderRootOptions {
        default_properties: Arc::new(masonry::core::DefaultProperties::new()),
        use_system_fonts: false,
        size_policy: WindowSizePolicy::User,
        size: PhysicalSize::new(400, 300),
        scale_factor: 1.0,
        test_font: None,
    };
    let mut root = RenderRoot::new(NewWidget::new(ScrollArea::new(content)).with_tag(TAG).erased(), |_| {}, options);
    let _ = root.redraw();
    root
}

fn offset(root: &RenderRoot) -> f64 {
    root.get_widget_with_tag(TAG).expect("прокрутка").inner().offset
}

fn scroll(root: &mut RenderRoot, delta: ScrollDelta) {
    let state = pointer_at(200.0, 150.0, 1.0);
    root.handle_pointer_event(PointerEvent::Scroll(PointerScrollEvent { pointer: MOUSE, delta, state }));
}

fn frames(root: &mut RenderRoot, n: usize, trace: &mut Vec<f64>) {
    for _ in 0..n {
        root.handle_window_event(WindowEvent::AnimFrame(Duration::from_millis(8)));
        trace.push(offset(root));
    }
}

#[test]
fn touchpad_at_top_never_pushes_page_down() {
    let mut root = root();
    let mut trace = Vec::new();
    for y in [0.4, 0.7, 1.0, 0.2, 2.0, 0.05] {
        scroll(&mut root, ScrollDelta::LineDelta(0.0, y));
        trace.push(offset(&root));
        frames(&mut root, 3, &mut trace);
    }
    assert!(trace.iter().all(|&o| o == 0.0), "смещение у верхнего края: {trace:?}");
}

#[test]
fn reversing_direction_does_not_overshoot() {
    let mut root = root();
    let mut trace = Vec::new();
    for _ in 0..5 {
        scroll(&mut root, ScrollDelta::LineDelta(0.0, -1.0));
        frames(&mut root, 2, &mut trace);
    }
    let deepest = offset(&root);
    for y in [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0] {
        scroll(&mut root, ScrollDelta::LineDelta(0.0, y));
        frames(&mut root, 2, &mut trace);
    }
    frames(&mut root, 40, &mut trace);
    assert_eq!(offset(&root), 0.0);
    let after: Vec<f64> = trace.iter().copied().skip(10).collect();
    assert!(after.iter().all(|&o| o <= deepest), "после разворота страницу унесло ниже: {after:?}");
    assert!(after.windows(2).all(|w| w[1] <= w[0]), "движение вверх с рывками назад: {after:?}");
}

#[test]
fn wheel_glide_lands_exactly_and_stays_in_bounds() {
    let mut root = root();
    let mut trace = Vec::new();
    scroll(&mut root, ScrollDelta::LineDelta(0.0, -3.0));
    frames(&mut root, 40, &mut trace);
    assert_eq!(offset(&root), 3.0 * crate::ui::keymap::gesture::WHEEL_LINE);
    assert!(trace.windows(2).all(|w| w[1] >= w[0]), "доведение колесом пошло назад: {trace:?}");
    scroll(&mut root, ScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 100_000.0)));
    assert_eq!(offset(&root), 0.0);
    scroll(&mut root, ScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -100_000.0)));
    assert_eq!(offset(&root), 5000.0 - 300.0);
}

#[test]
fn glide_to_is_smooth_faster_when_far_and_instant_without_motion() {
    let mut root = root();
    let arrive = |root: &mut RenderRoot, target: f64| {
        let from = offset(root);
        root.edit_widget_with_tag(TAG, |mut area| ScrollArea::glide_to(&mut area, target));
        assert_eq!(offset(root), from, "переход начался скачком");
        let mut trace = Vec::new();
        frames(root, 100, &mut trace);
        assert!((offset(root) - target).abs() < 0.5, "не доехал до {target}: {trace:?}");
        assert!(trace.windows(2).all(|w| (w[1] - w[0]) * (target - from) >= 0.0), "ход назад: {trace:?}");
        let taken = trace.iter().position(|o| (o - target).abs() < 0.5).unwrap() + 1;
        (target - from).abs() / taken as f64
    };
    let near = arrive(&mut root, 200.0);
    let far = arrive(&mut root, 4600.0);
    assert!(far > near * 3.0, "дальний переход не быстрее: {near:.1} против {far:.1} пикселей за кадр");
    crate::ui::motion::set(false);
    root.edit_widget_with_tag(TAG, |mut area| ScrollArea::glide_to(&mut area, 0.0));
    crate::ui::motion::set(true);
    assert_eq!(offset(&root), 0.0, "без анимаций переход не мгновенный");
}

#[test]
fn a_shorter_page_does_not_cut_the_glide_to_its_end() {
    let mut root = root();
    root.edit_widget_with_tag(TAG, |mut area| ScrollArea::set_offset(&mut area, 4500.0));
    root.edit_widget_with_tag(TAG, |mut area| ScrollArea::glide_to(&mut area, 4700.0));
    let mut trace = Vec::new();
    frames(&mut root, 6, &mut trace);
    root.edit_widget_with_tag(TAG, |mut area| SizedBox::set_height(&mut ScrollArea::child_mut(&mut area), Length::px(4960.0)));
    frames(&mut root, 60, &mut trace);
    assert_eq!(offset(&root), 4660.0, "прокрутка оборвалась: {trace:.1?}");
    assert!(trace.windows(2).all(|w| (0.0..20.0).contains(&(w[1] - w[0]))), "прокрутка дёрнулась: {trace:.1?}");
}

#[test]
fn continuous_wheel_moves_every_frame_without_jolts() {
    let mut root = root();
    let mut trace = vec![offset(&root)];
    for _ in 0..10 {
        scroll(&mut root, ScrollDelta::LineDelta(0.0, -1.0));
        std::thread::sleep(Duration::from_millis(64));
        frames(&mut root, 8, &mut trace);
    }
    let steps: Vec<f64> = trace.windows(2).map(|w| w[1] - w[0]).skip(16).collect();
    assert!(steps.iter().all(|&s| s > 0.0), "кадр без движения при непрерывном вращении: {steps:?}");
    assert!(steps.windows(2).all(|w| w[1] / w[0] < 2.0 && w[0] / w[1] < 2.0), "скачок скорости между кадрами: {steps:?}");
}

#[test]
fn moving_a_scrollbar_thumb_restores_its_old_pixels_without_raster_scroll_audit() {
    use masonry::peniko::Color;
    use crate::render::Renderer;
    let mut root = root();
    let mut partial = Renderer::new(0);
    for (step, offset) in [0.0, 200.0, 900.0, 2200.0, 400.0, 0.0].into_iter().enumerate() {
        root.edit_widget_with_tag(TAG, |mut area| ScrollArea::set_offset(&mut area, offset));
        let (layers, _) = root.redraw();
        partial.draw_frame(&layers, 400, 300, 1.0, Color::WHITE, step == 0).unwrap();
        let mut full = Renderer::new(0);
        full.render(&layers, 400, 300, 1.0, Color::WHITE).unwrap();
        assert_eq!(partial.frame_pixels(), full.frame_pixels(), "thumb step {step}");
        if step > 0 { assert!(partial.rastered.is_empty(), "moving only the thumb invoked the rasterizer: {:?}, causes {:?}", partial.rastered, partial.causes); }
    }
}
