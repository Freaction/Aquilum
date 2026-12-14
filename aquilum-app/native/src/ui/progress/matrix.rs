use masonry::imaging::Painter;
use masonry::kurbo::{Circle, Rect};

use crate::ui::tokens::{number, size};
use crate::ui::{motion, theme};

const ROWS: usize = 3;
const DOT: f64 = size::SIZE_4;
const GAP: f64 = size::SPACE_4;
const PITCH: f64 = DOT + GAP;
pub const HEIGHT: f64 = ROWS as f64 * PITCH - GAP;
const PROFILE: [f64; 7] = [1.0, 1.0, number::OPACITY_50, number::OPACITY_50, number::OPACITY_20, number::OPACITY_20, number::OPACITY_0];
const REACH: f64 = PROFILE.len() as f64 - 0.5;
const PERIOD: f64 = motion::LOOP * 2.0;

pub fn phase() -> f64 {
    if motion::on() { (crate::render::live::seconds() / PERIOD).fract() } else { 0.5 }
}

pub fn wave(distance: f64) -> f64 {
    let at = (distance.abs() - 0.5).max(0.0);
    let step = at.floor() as usize;
    match (PROFILE.get(step), PROFILE.get(step + 1)) {
        (Some(from), Some(to)) => from + (to - from) * at.fract(),
        _ => 0.0,
    }
}

pub fn paint(painter: &mut Painter<'_>, area: Rect, fill: Option<f64>, phase: f64) {
    let t = theme::current();
    let columns = ((area.width() + GAP) / PITCH).floor().max(0.0);
    let x0 = area.x0 + ((area.width() - (columns * PITCH - GAP)) / 2.0).round();
    let center = phase * (columns + 2.0 * REACH) - REACH;
    for column in 0..columns as usize {
        let lit = match fill {
            Some(fill) => (columns * fill - column as f64).clamp(0.0, 1.0),
            None => wave(column as f64 + 0.5 - center),
        };
        let x = x0 + column as f64 * PITCH + DOT / 2.0;
        for row in 0..ROWS {
            let dot = Circle::new((x, area.y0 + row as f64 * PITCH + DOT / 2.0), DOT / 2.0);
            if lit < 1.0 {
                painter.fill(dot, t.bg_surface_overlay).draw();
            }
            if lit > 0.0 {
                painter.fill(dot, t.bg_accent.multiply_alpha(lit as f32)).draw();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::wave;

    #[test]
    fn the_wave_matches_the_mockup_at_column_centres_and_blends_between_them() {
        let columns: Vec<f64> = (0..8).map(|c| wave(f64::from(c) + 0.5)).collect();
        assert_eq!(columns, [1.0, 1.0, 0.5, 0.5, 0.2, 0.2, 0.0, 0.0], "как в макете: четыре яркие, по две на 0,5 и на 0,2 с каждой стороны");
        assert_eq!((wave(2.0), wave(-3.5)), (0.75, 0.5), "между колонками яркость меняется плавно, слева так же, как справа");
    }
}
