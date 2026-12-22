mod app;
mod arrows;
mod editor;
mod files;
mod links;
pub mod logos;
mod lucide;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use masonry::imaging::{PaintSink, Painter};
use masonry::kurbo::{Affine, BezPath, Cap, Circle, Join, Line, PathEl, Point, RoundedRect, Shape as _, Stroke};
use masonry::peniko::Color;

pub use app::*;
pub use arrows::*;
pub use editor::*;
pub use files::*;
pub use links::*;

pub enum Shape {
    Path(&'static str),
    Rect { x: f64, y: f64, w: f64, h: f64, rx: f64 },
    Circle { cx: f64, cy: f64, r: f64 },
}

#[derive(Clone, Copy)]
enum Source {
    Shapes(&'static [Shape]),
    Named(&'static str),
    Drawing(u16),
}

#[derive(Clone, Copy)]
pub struct Icon {
    source: Source,
    grid: f64,
    turn: f64,
}

#[derive(Default)]
struct Outline {
    stroke: BezPath,
    fill: BezPath,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Shapes(usize, usize),
    Drawing(u16),
}

thread_local! {
    static OUTLINES: RefCell<HashMap<Key, Rc<Outline>>> = RefCell::new(HashMap::new());
}

pub fn trim() {
    OUTLINES.with_borrow_mut(HashMap::clear);
}

pub fn names() -> Vec<&'static str> {
    lucide::names().collect()
}

pub fn search(query: &str) -> Vec<usize> {
    lucide::search(query).into_iter().map(usize::from).collect()
}

impl Icon {
    pub const fn named(name: &'static str) -> Self {
        Icon { source: Source::Named(name), grid: 24.0, turn: 0.0 }
    }

    pub fn find(name: &str) -> Option<Self> {
        lucide::find(name).map(|drawing| Self::nth(drawing.into()))
    }

    pub fn nth(index: usize) -> Self {
        Icon { source: Source::Drawing(index as u16), grid: 24.0, turn: 0.0 }
    }

    pub const fn on_grid(shapes: &'static [Shape], grid: f64) -> Self {
        Icon { source: Source::Shapes(shapes), grid, turn: 0.0 }
    }

    pub fn turned(self, turn: f64) -> Self {
        Icon { turn, ..self }
    }

    pub fn draw(
        &self,
        painter: &mut Painter<'_, impl PaintSink + ?Sized>,
        origin: Point,
        size: f64,
        stroke_width: f64,
        color: Color,
    ) {
        let scale = size / self.grid;
        let center = Point::new(self.grid / 2.0, self.grid / 2.0);
        let transform = Affine::translate(origin.to_vec2()) * Affine::scale(scale) * Affine::rotate_about(self.turn, center);
        let stroke = Stroke::new(stroke_width * scale).with_caps(Cap::Round).with_join(Join::Round);
        let outline = self.outline();
        painter.stroke(&(transform * &outline.stroke), &stroke, color).draw();
        if !outline.fill.is_empty() {
            painter.fill(transform * &outline.fill, color).draw();
        }
    }

    fn outline(&self) -> Rc<Outline> {
        let (key, own) = match self.source {
            Source::Shapes(shapes) => (Key::Shapes(shapes.as_ptr() as usize, shapes.len()), shapes),
            Source::Named(name) => (Key::Drawing(lucide::find(name).unwrap_or(u16::MAX)), &[][..]),
            Source::Drawing(drawing) => (Key::Drawing(drawing), &[][..]),
        };
        OUTLINES.with_borrow_mut(|outlines| {
            Rc::clone(outlines.entry(key).or_insert_with(|| {
                let mut outline = Outline::default();
                let mut add = |filled: bool, shape: &Shape| {
                    let path = match *shape {
                        Shape::Path(d) => bold_dot(BezPath::from_svg(d).unwrap_or_default()),
                        Shape::Rect { x, y, w, h, rx } => RoundedRect::new(x, y, x + w, y + h, rx).to_path(0.1),
                        Shape::Circle { cx, cy, r } => Circle::new((cx, cy), r).to_path(0.1),
                    };
                    if filled {
                        outline.fill.extend(path.iter());
                    }
                    outline.stroke.extend(path);
                };
                own.iter().for_each(|shape| add(false, shape));
                if let Key::Drawing(drawing) = key {
                    lucide::shapes(drawing).for_each(|(filled, shape)| add(filled, &shape));
                }
                Rc::new(outline)
            }))
        })
    }
}

const DOT: f64 = 1.0;

fn bold_dot(path: BezPath) -> BezPath {
    match *path.elements() {
        [PathEl::MoveTo(from), PathEl::LineTo(to)] if from.distance(to) < 0.1 => {
            let reach = (to - from).normalize() * DOT / 2.0;
            Line::new(from - reach, from + reach).to_path(0.1)
        }
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_geometry_is_shared_across_repaints_and_turns_cover_audit() {
        for icon in [CHEVRON_DOWN, MORE_HORIZONTAL, FILE, UPLOAD] {
            let first = icon.outline();
            assert!(!first.stroke.elements().is_empty());
            assert!(Rc::ptr_eq(&first, &icon.outline()));
            assert!(Rc::ptr_eq(&first, &icon.turned(0.75).outline()));
        }
    }

    #[test]
    fn every_named_icon_is_in_the_lucide_table_and_found_by_keywords() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui/icons");
        let sources: String = std::fs::read_dir(folder).unwrap().map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap()).collect();
        let named = sources.split("named(\"").skip(1).filter_map(|rest| rest.split_once('"').map(|(name, _)| name));
        let missing: Vec<&str> = named.filter(|name| Icon::find(name).is_none()).collect();
        assert!(missing.is_empty(), "нет в Lucide: {missing:?}");
        assert!(Icon::find("LiStar").is_none() && Icon::find("history").is_some(), "старые имена Lucide находятся, чужие нет");
        let house = names().iter().position(|name| *name == "house");
        assert_eq!(search("дом").first().copied(), house, "по русскому слову первым находится дом");
        assert_eq!(search("home").first().copied(), house, "по второму имени первым находится дом");
        assert_eq!(search("").len(), names().len(), "без запроса видны все иконки");
    }

    #[test]
    fn point_strokes_are_stretched_to_stay_as_noticeable_as_lines() {
        use masonry::kurbo::ParamCurveArclen;
        for name in ["table-of-contents", "list", "info", "circle-help", "wifi"] {
            let shortest = Icon::named(name).outline().stroke.segments().map(|segment| segment.arclen(0.01)).fold(f64::MAX, f64::min);
            assert!(shortest >= DOT - 1e-6, "в значке {name} осталась точка короче толщины линии: {shortest}");
        }
        let dots = TABLE_OF_CONTENTS.outline().stroke.segments().filter(|segment| segment.arclen(0.01) < 2.0).map(|segment| segment.bounding_box().center()).collect::<Vec<_>>();
        assert_eq!(dots, [Point::new(21.0, 5.0), Point::new(21.0, 12.0), Point::new(21.0, 19.0)], "точки оглавления остались на своих местах");
    }

    #[test]
    fn small_dots_are_filled_like_in_lucide() {
        assert!(!PALETTE.outline().fill.is_empty(), "точки палитры должны быть залиты, а не только обведены");
        assert!(SEARCH.outline().fill.is_empty());
    }
}
