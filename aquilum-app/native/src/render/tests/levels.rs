use masonry::kurbo::{Circle, Point, Rect, Shape, Stroke};
use masonry::peniko::{Color, Gradient};
use vello_cpu::{Level, Pixmap, RasterizerSettings, RenderContext, RenderSettings, Resources};

fn draw(level: Level) -> Vec<u8> {
    let mut ctx = RenderContext::new_with(97, 61, RenderSettings { num_threads: 0, level });
    ctx.set_paint(Color::from_rgba8(180, 30, 90, 170));
    ctx.fill_path(&Circle::new((40.0, 30.0), 27.3).to_path(0.1));
    let stops = [Color::from_rgba8(20, 140, 200, 255), Color::from_rgba8(240, 200, 40, 90)];
    ctx.set_paint(Gradient::new_linear(Point::new(5.0, 0.0), Point::new(90.0, 61.0)).with_stops(stops));
    ctx.fill_rect(&Rect::new(30.5, 10.25, 95.0, 55.0));
    ctx.set_paint(Color::from_rgba8(250, 250, 250, 200));
    ctx.set_stroke(Stroke::new(2.5));
    ctx.stroke_path(&Rect::new(8.0, 8.0, 70.0, 50.0).to_rounded_rect(9.0).to_path(0.1));
    ctx.flush();
    let mut pixels = Pixmap::new(97, 61);
    ctx.render_with(&mut pixels, &mut Resources::new(), RasterizerSettings::default());
    pixels.data_as_u8_slice().to_vec()
}

#[test]
fn old_processors_without_sse4_draw_the_same_pixels() {
    let detected = crate::render::render_settings(0).level;
    let expected = draw(detected);
    assert!(expected.iter().any(|&byte| byte != 0), "ничего не нарисовано");
    let old = Level::Sse2(detected.as_sse2().expect("SSE2 есть у любого x86-64"));
    let worst = draw(old).iter().zip(&expected).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
    assert!(worst <= 1, "SSE2 расходится с {detected:?} до {worst} уровней");
}
