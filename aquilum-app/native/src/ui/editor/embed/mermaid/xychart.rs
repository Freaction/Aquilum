use masonry::kurbo::{BezPath, Circle, Line, Point, Rect, RoundedRect, RoundedRectRadii, Shape};

use super::super::super::markdown::DIAGRAM_MUTED;
use super::super::tone::Tone;
use super::canvas::{Canvas, FONT, LINE, LINK, Label, Pen};
use super::spline::{joined, spline};
use super::{hue, number, titled, unquote};
use crate::i18n::{is_russian, t_with};
use crate::ui::tokens::size;

const HEIGHT: f64 = 220.0;
const STEP: f64 = 40.0;
const ROW: f64 = 36.0;
const WIDE: f64 = 360.0;
const TICKS: f64 = 5.0;
const BARS: f64 = 0.6;
const SMALL: f64 = FONT - 3.0;

struct Series {
    bar: bool,
    name: String,
    values: Vec<f64>,
}

struct Axis {
    title: String,
    names: Vec<String>,
    range: Option<(f64, f64)>,
}

fn axis(rest: &str) -> Axis {
    let rest = rest.trim();
    if let (Some(a), Some(b)) = (rest.find('['), rest.rfind(']')) {
        let names = rest[a + 1..b].split(',').map(|n| unquote(n).to_owned()).filter(|n| !n.is_empty()).collect();
        return Axis { title: unquote(&rest[..a]).to_owned(), names, range: None };
    }
    let (head, high) = rest.split_once("-->").map_or((rest, ""), |(head, high)| (head.trim_end(), high));
    let low = head.rsplit(char::is_whitespace).next().unwrap_or_default();
    let range = low.parse().ok().zip(high.trim().parse().ok());
    let title = if range.is_some() { &head[..head.len() - low.len()] } else { rest };
    Axis { title: unquote(title).to_owned(), names: Vec::new(), range }
}

fn series(bar: bool, rest: &str) -> Series {
    let (name, inside) = rest.find('[').zip(rest.rfind(']')).map_or((rest, ""), |(a, b)| (&rest[..a], &rest[a + 1..b]));
    Series { bar, name: unquote(name).to_owned(), values: inside.split(',').filter_map(|v| v.trim().parse().ok()).collect() }
}

fn short(value: f64) -> String {
    let (key, unit) = match value.abs() {
        v if v >= 1e6 => ("diagram.millions", 1e6),
        v if v >= 1e3 => ("diagram.thousands", 1e3),
        _ => return number(value),
    };
    let n = number((value / unit * 10.0).round() / 10.0);
    let n = if is_russian() { n.replace('.', ",") } else { n };
    t_with(key, &[("n", &n)])
}

fn step(span: f64) -> f64 {
    let rough = span / TICKS;
    let power = 10f64.powf(rough.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * power).find(|s| *s >= rough).unwrap_or(rough)
}

pub(super) fn draw(lines: &[&str], canvas: &mut Canvas) {
    chart(lines, false, canvas);
}

pub(super) fn across(lines: &[&str], canvas: &mut Canvas) {
    chart(lines, true, canvas);
}

fn chart(lines: &[&str], across: bool, canvas: &mut Canvas) {
    let (title, body) = titled(lines);
    let (mut x, mut y, mut series) = (None, None, Vec::new());
    for line in body {
        if let Some(rest) = line.strip_prefix("x-axis") {
            x = Some(axis(rest));
        } else if let Some(rest) = line.strip_prefix("y-axis") {
            y = Some(axis(rest));
        } else if let Some(rest) = line.strip_prefix("bar") {
            series.push(self::series(true, rest));
        } else if let Some(rest) = line.strip_prefix("line") {
            series.push(self::series(false, rest));
        }
    }
    let count = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
    if count == 0 {
        return;
    }
    let all = series.iter().flat_map(|s| s.values.iter().copied());
    let (low, high) = y.as_ref().and_then(|a| a.range).unwrap_or_else(|| all.fold((0.0f64, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v))));
    let tick = step((high - low).max(1e-9));
    let (low, high) = ((low / tick).floor() * tick, ((high / tick).ceil() * tick).max(low + tick));
    let (span, long) = if across { (count as f64 * ROW, WIDE) } else { ((count as f64 * STEP).max(WIDE), HEIGHT) };
    let band = span / count as f64;
    let bars: Vec<&Series> = series.iter().filter(|s| s.bar).collect();
    let spot = |i: usize| if bars.is_empty() && count > 1 { span * i as f64 / (count - 1) as f64 } else { band * (i as f64 + 0.5) };
    let level = |v: f64| (v.max(low) - low) / (high - low) * long;
    let at = |u: f64, v: f64| if across { Point::new(level(v), u) } else { Point::new(u, long - level(v)) };
    let mut v = low;
    while v <= high + tick / 2.0 {
        canvas.shape(Line::new(at(0.0, v), at(span, v)), None, Some(Pen::border(Tone::Grid)));
        let label = Label::new(Point::ZERO, short(v), SMALL, DIAGRAM_MUTED);
        canvas.label(if across { Label { at: Point::new(level(v), span + size::GAP_XL), ..label } } else { Label { at: at(0.0, v) - (size::GAP_LG, 0.0), ..label.beside(-1.0) } });
        v += tick;
    }
    let names: Vec<String> = match &x {
        Some(a) if !a.names.is_empty() => a.names.clone(),
        Some(Axis { range: Some((lo, hi)), .. }) => (0..count).map(|i| number(lo + (hi - lo) * i as f64 / (count.max(2) - 1) as f64)).collect(),
        _ => (1..=count).map(|i| i.to_string()).collect(),
    };
    for (i, name) in names.iter().take(count).enumerate() {
        let label = Label::new(Point::ZERO, name.as_str(), SMALL, DIAGRAM_MUTED);
        canvas.label(if across { Label { at: Point::new(-size::GAP_LG, spot(i)), ..label.beside(-1.0) } } else { Label { at: Point::new(spot(i), long + size::GAP_XL), ..label } });
    }
    let thick = band * BARS / bars.len().max(1) as f64;
    let r = size::RADIUS_LG;
    let radii = if across { RoundedRectRadii::new(0.0, r, r, 0.0) } else { RoundedRectRadii::new(r, r, 0.0, 0.0) };
    let mut columns = BezPath::new();
    for (k, s) in bars.iter().enumerate() {
        let peak = s.values.iter().copied().fold(f64::MIN, f64::max);
        for (i, &value) in s.values.iter().enumerate() {
            let u0 = band * i as f64 + band * (1.0 - BARS) / 2.0 + thick * k as f64;
            let tone = if bars.len() > 1 || value == peak { Tone::Solid(hue(k)) } else { Tone::Faint(hue(k)) };
            let column = RoundedRect::from_rect(Rect::from_points(at(u0, low), at(u0 + thick - 2.0, value)), radii);
            columns.extend(column.path_elements(0.1));
            canvas.shape(column, Some(tone), None);
        }
    }
    for (k, s) in series.iter().filter(|s| !s.bar).enumerate() {
        let h = hue(bars.len() + k);
        let dots: Vec<Point> = s.values.iter().enumerate().map(|(i, &v)| at(spot(i), v)).collect();
        let [first, .., last] = dots[..] else {
            dots.iter().for_each(|&p| canvas.shape(Circle::new(p, LINK * 2.0), Some(Tone::Ink(h)), None));
            continue;
        };
        let line = joined(&spline(&dots, across));
        if k == 0 {
            let mut area = line.clone();
            area.line_to(at(if across { last.y } else { last.x }, low));
            area.line_to(at(if across { first.y } else { first.x }, low));
            area.close_path();
            canvas.cut(area, Tone::Fade(h), columns.clone());
        }
        canvas.shape(line, None, Some(Pen::new(Tone::Ink(h), if k == 0 { size::BORDER_3 } else { size::BORDER_2 })));
    }
    let (wide, tall) = if across { (long, span) } else { (span, long) };
    let (below, beside) = if across { (y, x) } else { (x, y) };
    if let Some(a) = below.filter(|a| !a.title.is_empty()) {
        canvas.label(Label::new(Point::new(wide / 2.0, tall + LINE * 2.0), a.title, FONT - 1.0, DIAGRAM_MUTED));
    }
    if let Some(a) = beside.filter(|a| !a.title.is_empty()) {
        canvas.label(Label::new(Point::new(0.0, -LINE * 0.75), a.title, FONT - 1.0, DIAGRAM_MUTED).start(0.0));
    }
    let ordered = bars.iter().copied().chain(series.iter().filter(|s| !s.bar));
    let legend = ordered.enumerate().filter(|(_, s)| !s.name.is_empty()).map(|(k, s)| (hue(k), s.name.clone())).collect();
    canvas.card(title, legend);
}
