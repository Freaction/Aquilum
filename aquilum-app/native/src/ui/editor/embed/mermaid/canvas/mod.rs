mod card;
mod math;
mod pen;
mod text;

use masonry::core::BrushIndex;
use masonry::kurbo::{Affine, BezPath, Point, Rect, RoundedRect, Shape, Stroke, Vec2};
use masonry::parley::Layout;
use masonry::peniko::Color;

use super::super::drawing::{Drawing, Item};
use super::super::panel::{PAD, Tone as Hue};
use super::super::shade::{Look, Shade};
use super::super::tone::{Paint, Tone, ink};
use super::super::{Font, Spec};
use crate::ui::tokens::size;
pub(super) use pen::Pen;
pub(super) use text::{Label, Text, chip_rect, clean, single, width, wrap};
use text::{CHIP, aligned};

pub(super) const FONT: f64 = 14.0;
pub(super) const CAPTION: f64 = 10.0;
pub(super) const SMALL: f64 = 11.0;
pub(super) const BODY: f64 = 12.0;
pub(super) const HEAD: f64 = 13.0;
pub(super) const LINE: f64 = FONT * 1.5;
pub(super) const BORDER: f64 = 1.0;
pub(super) const LINK: f64 = 1.5;
pub(super) const BOLD: f64 = 1.08;
const MIN_SCALE: f64 = 0.85;
const SLACK: f64 = 4.0;
const MARGIN: f64 = PAD;

fn plate(r: Rect, hue: Hue, items: &mut Vec<Item>) {
    let path = RoundedRect::from_rect(r, size::RADIUS_LG).to_path(0.1);
    let shade = Shade { hue, look: Look::Plate, rim: false };
    items.push(Item::Path(path.clone(), Paint::Shade(shade), None));
    items.push(Item::Path(path, Paint::Shade(Shade { rim: true, ..shade }), Some(Stroke::new(BORDER))));
}

enum Mark {
    Path(BezPath, Option<Paint>, Option<(Paint, Stroke)>),
    Blur(RoundedRect, Vec2, Color, f64),
    Cut(BezPath, Paint, BezPath),
}

#[derive(Default)]
pub(super) struct Canvas {
    shapes: Vec<Mark>,
    labels: Vec<Label>,
    bounds: Option<Rect>,
    head: Option<card::Head>,
    room: f64,
}

impl Canvas {
    pub fn new(room: f64) -> Self {
        Canvas { room, ..Canvas::default() }
    }

    pub fn room(&self) -> f64 {
        self.room
    }

    pub fn shape(&mut self, path: impl Shape, fill: Option<Tone>, pen: Option<Pen>) {
        let path = path.to_path(0.1);
        let spread = pen.map_or(0.0, |pen| pen.width / 2.0);
        self.grow(path.bounding_box().inflate(spread, spread));
        let fill = fill.map(|tone| pen::fill(&path, tone));
        let pen = pen.or_else(|| pen::rim(fill));
        let pen = pen.map(|pen| (pen.paint(fill), pen.stroke()));
        self.shapes.push(Mark::Path(path, fill, pen));
    }

    pub fn wash(&mut self, path: impl Shape, hue: Hue, to: Option<Hue>) {
        let path = path.to_path(0.1);
        self.grow(path.bounding_box());
        self.shapes.push(Mark::Path(path, Some(Paint::Shade(Shade { hue, look: Look::Wash(to), rim: false })), None));
    }

    pub fn cut(&mut self, path: impl Shape, fill: Tone, holes: BezPath) {
        let path = path.to_path(0.1);
        self.grow(path.bounding_box());
        let fill = pen::fill(&path, fill);
        self.shapes.push(Mark::Cut(path, fill, holes));
    }

    pub fn shadow(&mut self, shape: RoundedRect, shift: Vec2, color: Color, blur: f64) {
        self.shapes.push(Mark::Blur(shape, shift, color, blur));
    }

    pub fn label(&mut self, label: Label) {
        if label.text.trim().is_empty() {
            return;
        }
        self.grow(label.rect());
        self.labels.push(label);
    }

    pub fn chip(&mut self, at: Point, text: &Text, hue: Hue) {
        self.grow(chip_rect(at, text));
        self.label(Label { chip: Some(hue), ..Label::block(at, text, CHIP, ink(hue)).bold() });
    }

    fn grow(&mut self, rect: Rect) {
        self.bounds = Some(self.bounds.map_or(rect, |b| b.union(rect)));
    }

    /// Диаграмма ужимается до колонки, но не мельче `MIN_SCALE` (мельче подписи не читаются), шире — прокручивается вбок.
    /// На бумаге прокрутки нет: в печати такая диаграмма уменьшается целиком (`Drawing::zoom`), подписи вместе с рамками.
    pub fn finish(mut self, available: f64, print: bool, make: &mut dyn FnMut(&Spec) -> Layout<BrushIndex>) -> Option<Drawing> {
        self.heading();
        let bounds = self.bounds.filter(|b| b.width() > 0.0 && b.height() > 0.0)?;
        let fit = (available / bounds.width()).min(1.0);
        let scale = fit.max(MIN_SCALE);
        let width = bounds.width() * scale;
        let left = ((available - width) / 2.0).max(0.0);
        let at = Affine::translate((left, MARGIN)) * Affine::scale(scale) * Affine::translate(-bounds.origin().to_vec2());
        let mut items = Vec::with_capacity(self.shapes.len() + self.labels.len());
        for mark in self.shapes {
            match mark {
                Mark::Path(mut path, fill, pen) => {
                    path.apply_affine(at);
                    if let Some(paint) = fill {
                        items.push(Item::Path(path.clone(), paint, None));
                    }
                    if let Some((paint, stroke)) = pen {
                        items.push(Item::Path(path, paint, Some(stroke)));
                    }
                }
                Mark::Blur(shape, shift, color, blur) => {
                    let hole = at.transform_rect_bbox(shape.rect()).to_rounded_rect(shape.radii().top_left * scale);
                    let cast = (hole.rect() + shift * scale).to_rounded_rect(hole.radii().top_left);
                    let reach = blur * 2.0 * scale;
                    let mut clip = cast.rect().inflate(reach, reach).union(hole.rect()).to_path(0.1);
                    clip.extend(hole.path_elements(0.1));
                    items.push(Item::Masked(clip, vec![Item::Blur(cast, color, blur / 2.0 * scale)]));
                }
                Mark::Cut(mut path, paint, mut holes) => {
                    path.apply_affine(at);
                    holes.apply_affine(at);
                    let mut clip = path.bounding_box().union(holes.bounding_box()).inflate(1.0, 1.0).to_path(0.1);
                    clip.extend(holes);
                    items.push(Item::Masked(clip, vec![Item::Path(path, paint, None)]));
                }
            }
        }
        let lines = items.len();
        let mut holes = BezPath::new();
        for label in self.labels {
            if label.text.contains("$$") {
                math::mixed(&label, at, scale, make, &mut items);
                continue;
            }
            let px = (label.size * scale).round().clamp(8.0, 40.0) as u8;
            let tall = (label.rect().height() + size::GAP_XS * 2.0) * scale;
            let wrap = (label.width > 0.0 && label.chip.is_none()).then(|| label.width * scale * 1.1 + SLACK);
            let layout = make(&Spec { weight: label.weight, wrap, align: label.align, ..Spec::plain(&label.text, if label.mono { Font::Mono(px) } else { Font::Ui(px) }, label.brush) });
            let anchor = at * label.at;
            let (w, h) = (wrap.unwrap_or(f64::from(layout.width())), f64::from(layout.height()));
            if let Some(hue) = label.chip {
                plate(Rect::from_center_size(anchor, (w + size::GAP_LG * 2.0 * scale, tall)), hue, &mut items);
            }
            let x = aligned(label.align, anchor.x, w);
            if label.backed {
                let (top, pad) = (anchor.y - h / 2.0, size::GAP_XS * scale);
                for line in layout.lines() {
                    let m = line.metrics();
                    let left = x + f64::from(m.offset);
                    let ink = Rect::new(left, top + f64::from(m.content_block_min_coord), left + f64::from(m.advance - m.hanging_advance), top + f64::from(m.content_block_max_coord));
                    holes.extend(RoundedRect::from_rect(ink.inflate(pad, pad / 2.0), pad).path_elements(0.1));
                }
            }
            items.push(Item::Text(Point::new(x, anchor.y - h / 2.0), layout, label.text));
        }
        let (area, zoom) = (Rect::new(0.0, 0.0, available.max(width), bounds.height() * scale + MARGIN * 2.0), if print { fit / scale } else { 1.0 });
        let mut drawing = Drawing { glow: true, zoom, ..Drawing::card(available, area.height() * zoom, items) };
        if !print {
            drawing.width = drawing.width.max(area.width());
        }
        if !holes.elements().is_empty() {
            let mut clip = area.inflate(MARGIN, MARGIN).to_path(0.1);
            clip.extend(holes);
            let under = drawing.items.drain(..lines).collect();
            drawing.items.insert(0, Item::Masked(clip, under));
        }
        Some(drawing)
    }
}
