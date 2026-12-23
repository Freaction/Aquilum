mod align;
#[cfg(test)]
mod cell_tests;
mod checkpoints;
mod classify;
mod edges;
mod edit;
#[cfg(test)]
mod embed_tests;
mod embeds;
mod estimate;
mod full;
mod geometry;
mod heights;
mod laid;
mod layout;
mod lines;
mod paragraph;
#[cfg(feature = "memory-probe")]
mod probe;
mod runs;
#[cfg(test)]
mod corpus_blocks;
#[cfg(test)]
mod corpus_inline;
#[cfg(test)]
mod reveal_tests;
mod source;
mod scan;
mod sparse;
#[cfg(test)]
mod style_tests;
#[cfg(test)]
mod tests;
mod text;
mod window;
#[cfg(test)]
mod window_tests;

use std::ops::Range;
use std::sync::Arc;

use super::embed::View;
use super::markdown::{self, Fonts};
use super::resolve::{Needs, Resolver, Unresolved};
pub use paragraph::Paragraph;
pub use text::font_size;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fold {
    #[default]
    None,
    Head,
    Member,
    Above,
    Below,
}

const NO_RUN: (usize, usize, usize) = (1, 0, 0);

pub struct Embed {
    key: u64,
    needs: Needs,
    pub view: View,
    pub x: f64,
}

pub struct Document {
    full: crop::Rope,
    base: usize,
    text: String,
    entry: markdown::State,
    windowed: bool,
    points: checkpoints::Checkpoints,
    above: f64,
    below: f64,
    view: (f64, f64),
    jump: Option<(usize, f64, f64)>,
    grew: bool,
    lines: lines::Lines,
    blocks: classify::Blocks,
    heights: heights::Heights,
    laid: sparse::Sparse<laid::Laid>,
    embeds: sparse::Sparse<Embed>,
    width: Option<f32>,
    pub markdown: Option<Fonts>,
    pub resolver: Option<Arc<dyn Resolver>>,
    unresolved: (Arc<Unresolved>, u64),
    pub editing: Option<(usize, (usize, usize), f64)>,
    pub cell: bool,
    pub align: masonry::parley::Alignment,
    slots: Vec<(f64, f64)>,
    spare: std::collections::HashMap<String, Vec<super::table::Laid>>,
    pub uncropped: Option<usize>,
    pub resized: Option<(usize, f64)>,
    pub source: Option<usize>,
    pub keep: (f64, f64),
    pub pins: Vec<usize>,
    pub print: bool,
    pub masked: bool,
    edits: Option<Vec<super::Edit>>,
    pub outside: Vec<(Range<usize>, String)>,
    anchor: Option<(usize, f64)>,
    typed: Option<(usize, String)>,
    entered: Option<(usize, usize)>,
    pub scrolls: Vec<(usize, usize, f64)>,
    gutters: std::cell::Cell<(usize, usize, usize)>,
    front: usize,
    dirty: Option<Range<usize>>,
    pub rebroke: bool,
    placed: bool,
    shift: f64,
    line: f64,
}

impl Document {
    pub fn new(text: &str) -> Self {
        Document::entire(crop::Rope::from(text))
    }

    pub fn windowed(text: crop::Rope) -> Self {
        Document::of(text, true)
    }

    pub fn entire(text: crop::Rope) -> Self {
        Document::of(text, false)
    }

    fn of(full: crop::Rope, windowed: bool) -> Self {
        let mut doc = Document {
            full,
            base: 0,
            text: String::new(),
            entry: markdown::State::default(),
            windowed,
            points: Default::default(),
            above: 0.0,
            below: 0.0,
            view: (0.0, 0.0),
            jump: None,
            grew: false,
            lines: lines::Lines::new(""),
            blocks: classify::Blocks::new(1),
            heights: heights::Heights::new(1),
            laid: Default::default(),
            embeds: Default::default(),
            width: None,
            markdown: None,
            resolver: None,
            unresolved: (Arc::default(), 0),
            editing: None,
            cell: false,
            align: masonry::parley::Alignment::Start,
            slots: Vec::new(),
            spare: Default::default(),
            uncropped: None,
            resized: None,
            source: None,
            keep: (0.0, 0.0),
            pins: Vec::new(),
            print: false,
            masked: false,
            edits: None,
            outside: Vec::new(),
            anchor: None,
            typed: None,
            entered: None,
            scrolls: Vec::new(),
            gutters: std::cell::Cell::new(NO_RUN),
            front: 0,
            dirty: None,
            rebroke: false,
            placed: false,
            shift: 0.0,
            line: 0.0,
        };
        doc.rescan();
        doc.load(0, None);
        doc
    }

    fn mark(&mut self, range: Range<usize>) {
        self.gutters.set(NO_RUN);
        self.dirty = Some(match self.dirty.take() {
            Some(dirty) => dirty.start.min(range.start)..dirty.end.max(range.end),
            None => range,
        });
    }
}
