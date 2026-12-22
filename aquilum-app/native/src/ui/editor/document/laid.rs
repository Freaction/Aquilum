use std::borrow::Cow;
use std::ops::Range;

use masonry::core::{BrushIndex, StyleSet};
use masonry::parley::{FontContext, Layout, LayoutContext};

use super::super::embed::panel;
use super::super::highlight::Lang;
use super::super::markdown::{self, Block, Decor, Fonts};
use super::super::resolve::Needs;
use super::{Document, text};

pub(super) static PLAIN: Decor = Decor { x: 0.0, inset: 0.0, pad: (0.0, 0.0), hang: None, nowrap: false, codes: Vec::new(), marks: Vec::new(), tags: Vec::new(), links: Vec::new(), words: Vec::new(), selection: None, reveals: Vec::new(), boxes: Vec::new(), needs: Needs::new() };

pub(super) struct Laid {
    pub(super) layout: Layout<BrushIndex>,
    pub(super) decor: Decor,
}

impl Laid {
    pub(super) fn height(&self) -> f64 {
        f64::from(self.layout.height()) + self.decor.pad.0 + self.decor.pad.1
    }
}

impl Document {
    pub(super) fn context<'a>(&'a self, fonts: &'a Fonts) -> markdown::Context<'a> {
        markdown::Context { fonts, unresolved: &self.unresolved.0, resolver: self.resolver.as_deref(), inside: false, cards: false, gutter: 0, print: self.print }
    }

    pub(super) fn local_selection(&self, line: usize, selection: Option<&Range<usize>>) -> Option<Range<usize>> {
        let range = self.span(line);
        self.markdown.as_ref().and(selection).filter(|s| markdown::touches(Some(s), &range)).map(|s| s.start.max(range.start) - range.start..s.end.min(range.end) - range.start)
    }

    pub fn digits(&self, line: usize) -> usize {
        let block = |j: usize| &self.blocks.get(j).1;
        let body = |j: usize| matches!(block(j), Block::Code { fence: false, lang, .. } if *lang != Some(Lang::Math));
        if !body(line) || !self.markdown.as_ref().is_some_and(|fonts| fonts.smart.numbers) {
            return 0;
        }
        let (first, last, digits) = self.gutters.get();
        if (first..=last).contains(&self.start(line)) {
            return digits;
        }
        let (first, last) = self.around(line, body, |j| matches!(block(j), Block::Code { first: true, .. }));
        let digits = panel::digits(last - first + 1);
        self.gutters.set((self.start(first), self.start(last), digits));
        digits
    }

    pub(super) fn lay(&self, line: usize, fcx: &mut FontContext, lcx: &mut LayoutContext<BrushIndex>, styles: &StyleSet, composing: Option<(usize, &str)>, selection: Option<&Range<usize>>) -> Laid {
        let range = self.span(line);
        let source = self.line(line);
        let (text, underline) = match composing {
            Some((at, preedit)) => {
                let local = at - range.start;
                (Cow::Owned(format!("{}{preedit}{}", &source[..local], &source[local..])), Some(local..local + preedit.len()))
            }
            None => (Cow::Borrowed(source), None),
        };
        let inside = self.inside(line);
        let gutter = self.digits(line);
        let context = self.markdown.as_ref().map(|fonts| markdown::Context { inside, cards: inside && self.cards(line).is_some(), gutter, ..self.context(fonts) });
        let (frame, block) = (self.view(line), &self.blocks.get(line).1);
        let markdown = context.as_ref().map(|context| (context, &frame, block, self.local_selection(line, selection)));
        let (layout, mut decor) = text::build(fcx, lcx, styles, &text, underline.clone(), self.width, markdown, self.masked);
        if let Some(typed) = underline {
            decor.words.retain(|(word, _)| word.end < typed.start || word.start > typed.end);
        }
        Laid { layout, decor }
    }
}
