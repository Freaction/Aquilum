use std::ops::Range;

use masonry::core::BrushIndex;
use masonry::kurbo::{Point, Rect};
use masonry::parley::{Cluster, Layout, PositionedLayoutItem};
use masonry::peniko::ImageBrush;

use super::super::embed::Formula;
use super::super::resolve::Resolver;
use super::reveal::{Part, Reveal};

pub enum Boxed {
    Formula(Formula),
    Image { image: ImageBrush, crop: [f64; 4] },
    Warning(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub label: Range<usize>,
    pub target: String,
    pub wiki: bool,
}

#[derive(Default)]
pub struct Decor {
    pub x: f64,
    pub inset: f64,
    pub pad: (f64, f64),
    pub hang: Option<usize>,
    pub nowrap: bool,
    pub codes: Vec<Range<usize>>,
    pub marks: Vec<Range<usize>>,
    pub tags: Vec<(Range<usize>, Option<usize>)>,
    pub links: Vec<Link>,
    pub selection: Option<Range<usize>>,
    pub reveals: Vec<(Reveal, Range<usize>)>,
    pub boxes: Vec<Boxed>,
    pub pictures: Vec<(String, bool, u64)>,
}

impl Decor {
    pub fn wrap(&self, width: Option<f32>) -> Option<f32> {
        width.filter(|_| !self.nowrap).map(|w| (w - self.inset as f32).max(0.0))
    }

    pub(super) fn shown(&mut self, part: Part, range: Range<usize>) -> bool {
        let reveal = part.reveal();
        let opened = reveal.opened(self.selection.as_ref(), &range);
        self.reveals.push((reveal, range));
        opened
    }

    pub fn reveal_changes(&self, selection: Option<&Range<usize>>) -> bool {
        self.reveals.iter().any(|(reveal, range)| reveal.opened(self.selection.as_ref(), range) != reveal.opened(selection, range))
    }

    pub fn stale(&self, resolver: &dyn Resolver) -> bool {
        self.pictures.iter().any(|(source, wiki, stamp)| resolver.media(source, *wiki).1 != *stamp)
    }

    pub fn link_at(&self, layout: &Layout<BrushIndex>, x: f64, y: f64) -> Option<&Link> {
        if self.links.is_empty() || y < 0.0 || y > f64::from(layout.height()) || x < 0.0 || x > f64::from(layout.width()) {
            return None;
        }
        let (cluster, _) = Cluster::from_point_exact(layout, x as f32, y as f32)?;
        let at = cluster.text_range().start;
        self.links.iter().find(|l| l.label.start <= at && at < l.label.end)
    }

    pub fn placed<'a>(&'a self, layout: &'a Layout<BrushIndex>) -> impl Iterator<Item = (Rect, &'a Boxed)> + 'a {
        layout.lines().flat_map(|line| line.items()).filter_map(|item| match item {
            PositionedLayoutItem::InlineBox(b) => {
                let rect = Rect::new(f64::from(b.x), f64::from(b.y), f64::from(b.x + b.width), f64::from(b.y + b.height));
                self.boxes.get(b.id as usize).map(|boxed| (rect, boxed))
            }
            PositionedLayoutItem::GlyphRun(_) => None,
        })
    }

    pub fn warning_at<'a>(&'a self, layout: &'a Layout<BrushIndex>, point: Point) -> Option<(Rect, &'a str)> {
        self.placed(layout).find_map(|(rect, boxed)| match boxed {
            Boxed::Warning(text) if rect.contains(point) => Some((rect, text.as_str())),
            _ => None,
        })
    }
}
