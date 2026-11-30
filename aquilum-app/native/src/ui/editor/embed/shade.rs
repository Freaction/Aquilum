use masonry::imaging::{PaintSink, Painter};
use masonry::kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape, Stroke};
use masonry::peniko::{Brush, Color, Gradient};

use super::panel::Tone as Hue;
use super::tone::{level, tune};
use crate::ui::theme;
use crate::ui::tokens::size;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Look {
    Tile,
    Solid,
    Head,
    Zone,
    Cell,
    Bar,
    Group,
    Bound,
    Chip,
    Plate,
    Dot,
    Flat,
    Ring,
    Faint,
    Area,
    Seam,
    Tip,
    Life,
    Orb,
    Sheet,
    Line(Option<Hue>),
    Wash(Option<Hue>),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Shade {
    pub hue: Hue,
    pub look: Look,
    pub rim: bool,
}

#[derive(Clone, Copy)]
enum C {
    H(u16, f32),
    To(Hue, u16, f32),
    Canvas,
    Surface,
    Mono(f32),
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Flat,
    Diagonal,
    Across,
    Down,
    Along,
    Orb,
}

type Fill = Option<(Way, C, C)>;

const HOLD: f32 = 0.3;

fn flat(c: C) -> Fill {
    Some((Way::Flat, c, c))
}

fn style(look: Look, hue: Hue, dark: bool) -> (Fill, Fill) {
    use C::*;
    use Way::*;
    let (rim, glow) = tune(hue);
    let to = |other: Option<Hue>| other.unwrap_or(hue);
    match (look, dark) {
        (Look::Tile, false) => (Some((Diagonal, Surface, H(100, 1.0))), flat(H(500, rim as f32))),
        (Look::Tile | Look::Solid, true) => (Some((Diagonal, H(500, 0.30), H(500, 0.10))), Some((Diagonal, H(glow, 1.0), H(500, 0.16)))),
        (Look::Solid, false) => (Some((Diagonal, H(500, 0.70), H(500, 1.0))), None),
        (Look::Head, false) => (Some((Across, H(500, 0.80), H(500, 1.0))), None),
        (Look::Head, true) => (Some((Across, H(500, 0.60), H(500, 0.30))), None),
        (Look::Cell, false) => (Some((Diagonal, H(500, 0.12), H(500, 0.03))), Some((Diagonal, H(500, 0.20), H(500, 0.05)))),
        (Look::Cell, true) => (Some((Diagonal, H(500, 0.20), H(500, 0.05))), Some((Diagonal, H(500, 0.60), H(500, 0.05)))),
        (Look::Bar, _) => (Some((Down, H(400, 1.0), H(500, 1.0))), None),
        (Look::Zone, false) => (flat(H(500, 0.08)), None),
        (Look::Zone, true) => (None, None),
        (Look::Group, false) => (flat(H(500, 0.06)), flat(H(500, 0.20))),
        (Look::Group, true) => (flat(H(500, 0.06)), flat(H(500, 0.30))),
        (Look::Bound, false) => (flat(H(500, 0.04)), flat(H(500, 0.40))),
        (Look::Bound, true) => (flat(H(500, 0.05)), flat(H(500, 0.46))),
        (Look::Chip, false) => (flat(H(500, 0.12)), None),
        (Look::Chip, true) => (flat(H(500, 0.30)), None),
        (Look::Plate, false) => (flat(Canvas), flat(H(500, 0.32))),
        (Look::Plate, true) => (flat(Canvas), flat(H(500, 0.60))),
        (Look::Dot, true) => (flat(H(400, 1.0)), None),
        (Look::Dot | Look::Flat, _) => (flat(H(500, 1.0)), None),
        (Look::Ring, false) => (flat(Canvas), flat(H(500, 1.0))),
        (Look::Ring, true) => (flat(H(200, 1.0)), flat(H(400, 1.0))),
        (Look::Faint, _) => (flat(H(500, 0.35)), None),
        (Look::Area, _) => (Some((Down, H(500, 0.30), H(500, 0.01))), None),
        (Look::Seam, false) => (flat(H(500, 0.20)), None),
        (Look::Seam, true) => (flat(H(500, 0.25)), None),
        (Look::Tip, false) => (flat(H(500, 0.80)), None),
        (Look::Tip, true) => (flat(H(400, 1.0)), None),
        (Look::Life, false) => (Some((Down, H(500, 0.40), H(500, 0.08))), None),
        (Look::Life, true) => (Some((Down, H(500, 0.60), H(500, 0.08))), None),
        (Look::Orb, false) => (Some((Orb, H(100, 1.0), To(Hue::Idea, 200, 1.0))), None),
        (Look::Orb, true) => (Some((Orb, H(400, 1.0), To(Hue::Idea, 400, 1.0))), None),
        (Look::Sheet, false) => (Some((Down, Canvas, Surface)), flat(Mono(0.08))),
        (Look::Sheet, true) => (Some((Down, Mono(0.08), Mono(0.03))), flat(Mono(0.20))),
        (Look::Line(None), _) => (flat(H(500, 0.90)), None),
        (Look::Line(Some(other)), false) => (Some((Along, H(500, 0.90), To(other, 500, 0.70))), None),
        (Look::Line(Some(other)), true) => (Some((Along, H(500, 0.90), To(other, 400, 1.0))), None),
        (Look::Wash(other), false) => (Some((Across, H(500, 0.32), To(to(other), 500, 0.20))), None),
        (Look::Wash(other), true) => (Some((Across, H(500, 0.46), To(to(other), 500, 0.40))), None),
    }
}

impl Look {
    pub fn rimmed(self) -> bool {
        matches!(self, Look::Tile | Look::Solid | Look::Cell | Look::Group | Look::Bound | Look::Plate | Look::Ring | Look::Sheet)
    }

    fn opaque(self) -> bool {
        matches!(self, Look::Tile | Look::Solid)
    }
}

fn color(c: C, hue: Hue) -> Color {
    let tm = theme::current();
    match c {
        C::H(step, a) => level(hue, step).multiply_alpha(a),
        C::To(other, step, a) => level(other, step).multiply_alpha(a),
        C::Canvas => tm.editor_bg,
        C::Surface => tm.bg_surface,
        C::Mono(a) => (if theme::is_dark() { Color::WHITE } else { Color::BLACK }).with_alpha(a),
    }
}

fn ends(path: &BezPath) -> Option<(Point, Point)> {
    let end = |el: &PathEl| match *el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => Some(p),
        PathEl::ClosePath => None,
    };
    Some((end(path.elements().first()?)?, path.elements().iter().rev().find_map(end)?))
}

fn brush((way, a, b): (Way, C, C), hue: Hue, path: &BezPath) -> Brush {
    let r: Rect = path.bounding_box();
    let (a, b) = (color(a, hue), color(b, hue));
    let line = |p: (f64, f64), q: (f64, f64)| Brush::from(Gradient::new_linear(p, q).with_stops([a, b]));
    match way {
        Way::Flat => Brush::from(a),
        Way::Diagonal => line((r.x0, r.y0), (r.x1, r.y1)),
        Way::Across => line((r.x0, r.y0), (r.x1, r.y0)),
        Way::Down => line((r.x0, r.y0), (r.x0, r.y1)),
        Way::Along => match ends(path) {
            Some((p, q)) if p != q => Brush::from(Gradient::new_linear(p, q).with_stops([(0.0, a), (HOLD, a), (1.0 - HOLD, b), (1.0, b)])),
            _ => Brush::from(a),
        },
        Way::Orb => {
            let mid = |t: f32| a.lerp_rect(b, t);
            let depth = if theme::is_dark() { 1.0 } else { 0.0 };
            let dim = |c: Color, k: f32| c.lerp_rect(Color::BLACK.with_alpha(c.components[3]), k * depth);
            Brush::from(Gradient::new_radial((0.0, 0.0), 1.0).with_stops([(0.0, a), (0.65, mid(0.65)), (0.83, dim(mid(0.83), 0.05)), (1.0, dim(b, 0.15))]))
        }
    }
}

fn oval(r: Rect) -> Affine {
    Affine::translate(r.center().to_vec2()) * Affine::scale_non_uniform(r.width() / 2.0, r.height() / 2.0)
}

pub(super) fn small(r: Rect) -> bool {
    r.width().max(r.height()) <= size::SIZE_24
}

pub(super) fn narrow(r: Rect) -> bool {
    r.width().min(r.height()) <= size::SIZE_16
}

impl Shade {
    pub fn paint<S: PaintSink + ?Sized>(self, painter: &mut Painter<'_, S>, path: &BezPath, stroke: Option<&Stroke>, at: Affine) {
        let (fill, rim) = style(self.look, self.hue, theme::is_dark());
        let Some(spec) = (if self.rim { rim } else { fill }) else { return };
        let brush = brush(spec, self.hue, path);
        if spec.0 == Way::Orb && stroke.is_none() {
            let placed = at * path.clone();
            return painter.fill(&placed, &brush).brush_transform(Some(oval(placed.bounding_box()))).draw();
        }
        match stroke {
            Some(stroke) => painter.stroke(path, stroke, &brush).transform(at).draw(),
            None => {
                if self.look.opaque() {
                    painter.fill(path, theme::current().editor_bg).transform(at).draw();
                }
                painter.fill(path, &brush).transform(at).draw();
            }
        }
    }
}
