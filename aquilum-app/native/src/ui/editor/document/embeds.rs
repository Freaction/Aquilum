use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;

use aquilum_core::search::paths::strip_markdown_extension;
use aquilum_core::search::wiki::target::split;
use masonry::core::{BrushIndex, StyleSet};
use masonry::parley::{Alignment, FontContext, Layout, LayoutContext};

use super::super::embed::{self, Font, MediaView, Spec, View};
use super::super::embed::media;
use super::super::highlight::Lang;
use super::super::resolve::{Fetch, Grid, Media, Resolver};
use super::super::markdown::{self, Block, Callout, Fonts};
use super::super::table::{self, TableView, Typeset};
use super::{Document, Embed, text};

const LABEL_SIZE: u8 = 12;

enum Fetched {
    Table,
    Grid(Fetch<Grid>),
    Media(media::EmbedLine, Fetch<Media>),
    Books(Vec<embed::BookRow>),
    Preview(Lang, String),
}

struct Cells<'a> {
    fcx: &'a mut FontContext,
    lcx: &'a mut LayoutContext<BrushIndex>,
    styles: &'a StyleSet,
    fonts: &'a Fonts,
    resolver: Option<Arc<dyn Resolver>>,
    print: bool,
    laid: HashMap<String, Vec<table::Laid>>,
}

impl Typeset for Cells<'_> {
    fn label(&mut self, text: &str) -> Layout<BrushIndex> {
        text::spec_layout(self.fcx, self.lcx, self.styles, self.fonts, &Spec::plain(text, Font::Mono(LABEL_SIZE), markdown::SYNTAX))
    }

    fn cell(&mut self, text: &str, align: Alignment) -> table::Laid {
        if let Some(laid) = self.laid.get_mut(text).and_then(Vec::pop).filter(|(doc, _)| doc.align == align) {
            return laid;
        }
        (Document::cell(text, self.fonts.clone(), self.resolver.clone(), align, self.print), None)
    }

    fn fit(&mut self, doc: &mut Document, width: Option<f64>) {
        doc.layout(self.fcx, self.lcx, self.styles, width.map(|w| w as f32), None, None);
    }
}

fn book_header(header: &str) -> (bool, String, String) {
    let header = header.trim();
    let Some(rest) = header.strip_prefix("[[") else {
        return (false, header.to_owned(), strip_markdown_extension(header).to_owned());
    };
    let link = split(rest.find("]]").map_or(rest, |close| &rest[..close]));
    (true, link.note.to_owned(), strip_markdown_extension(link.label.unwrap_or(link.note)).to_owned())
}

impl Document {
    pub fn cell(text: &str, fonts: Fonts, resolver: Option<Arc<dyn Resolver>>, align: Alignment, print: bool) -> Document {
        let mut doc = Document::new(text);
        doc.set_markdown(Some(fonts));
        (doc.resolver, doc.cell, doc.align, doc.print, doc.keep) = (resolver, true, align, print, (f64::NEG_INFINITY, f64::INFINITY));
        doc
    }

    pub fn table_at(&self, start: usize) -> Option<(Range<usize>, &TableView)> {
        let i = self.at_offset(start);
        let (end, _) = self.run_end(i)?;
        match self.embeds.get(i) {
            Some(Embed { view: View::Table(view), .. }) if self.start(i) == start => Some((start..self.base + self.lines.end(end), view)),
            _ => None,
        }
    }

    pub(super) fn embed(&mut self, first: usize, last: usize, fcx: &mut FontContext, lcx: &mut LayoutContext<BrushIndex>, styles: &StyleSet, width: Option<f32>) -> Option<f64> {
        let fonts = self.markdown.as_ref()?;
        let (frame, head) = (self.view(first), &self.blocks.get(first).1);
        let line = self.line(first);
        let x = match head {
            Block::Callout { .. } => frame.bar(line, frame.quote, fonts),
            _ => frame.x(line, fonts),
        };
        let available = (f64::from(width?) - x - frame.right()).max(0.0);
        let start = self.start(first);
        let source = &self.text[self.lines.start(first)..self.lines.end(last)];
        let editing = self.editing.filter(|(at, ..)| *at == start).map(|(_, cell, height)| (cell, height));
        let lines: Vec<&str> = (first..=last).map(|k| &self.line(k)[self.blocks.get(k).0.lead..]).collect();
        let (fetched, stamp) = match (head, self.resolver.as_ref()) {
            (Block::Table { .. }, _) if !self.cell => (Fetched::Table, 0),
            (Block::Code { lang, .. }, resolver) => {
                let closed = lines.len() > 1 && matches!(self.blocks.get(last).1, Block::Code { fence: true, .. });
                let body = lines[1..lines.len() - usize::from(closed)].join("\n");
                match (lang, resolver) {
                    (Some(lang), _) if lang.previewed() => (Fetched::Preview(*lang, body), 0),
                    (_, Some(resolver)) => {
                        let (grid, stamp) = resolver.dataview(&body);
                        (Fetched::Grid(grid), stamp)
                    }
                    _ => return None,
                }
            }
            (Block::Image, Some(resolver)) => {
                let mut line = media::parse(lines[0]);
                if let Some((_, width)) = self.resized.filter(|(at, _)| *at == start) {
                    line.params.resize(width);
                }
                let (fetched, stamp) = resolver.media(&line.src, line.wiki);
                if matches!(fetched, Fetch::Missing(_)) {
                    self.embeds.remove(first);
                    return None;
                }
                (Fetched::Media(line, fetched), stamp)
            }
            (Block::Callout { .. }, Some(resolver)) => {
                let mut stamps = std::hash::DefaultHasher::new();
                let rows = (first..=last)
                    .filter_map(|k| match &self.blocks.get(k).1 {
                        Block::Callout { range, kind: Callout::Book } => Some((k - first, &self.line(k)[range.end..])),
                        _ => None,
                    })
                    .map(|(line, header)| {
                        let (wiki, target, title) = book_header(header);
                        let (mut book, stamp) = resolver.book(&target);
                        if let Fetch::Ready(book) = &mut book {
                            book.linked |= wiki;
                        }
                        stamp.hash(&mut stamps);
                        embed::BookRow { book, target, title, line }
                    })
                    .collect();
                (Fetched::Books(rows), stamps.finish())
            }
            _ => return None,
        };
        let mut hasher = std::hash::DefaultHasher::new();
        source.hash(&mut hasher);
        available.to_bits().hash(&mut hasher);
        editing.map(|(cell, height)| (cell, height.to_bits())).hash(&mut hasher);
        (self.uncropped == Some(start)).hash(&mut hasher);
        self.resized.filter(|(at, _)| *at == start).map(|(_, w)| w.to_bits()).hash(&mut hasher);
        stamp.hash(&mut hasher);
        self.unresolved.1.hash(&mut hasher);
        let key = hasher.finish();
        let context = self.context(fonts);
        if let Some(embed) = self.embeds.get(first).filter(|e| e.key == key && !context.resolver.is_some_and(|r| e.view.decors().any(|decor| decor.stale(r)))) {
            return Some(embed.view.height());
        }
        let view = match fetched {
            Fetched::Table => {
                let model = table::parse_with(&lines, editing.map(|(cell, _)| cell))?;
                let mut laid = std::mem::take(&mut self.spare);
                if let Some(Embed { view: View::Table(old), .. }) = self.embeds.remove(first) {
                    old.into_laid(&mut laid);
                }
                let mut cells = Cells { fcx, lcx, styles, fonts, resolver: self.resolver.clone(), print: self.print, laid };
                View::Table(model.layout(available, editing, self.print, &mut cells))
            }
            Fetched::Grid(grid) => View::Drawing(embed::dataview(&grid, available, self.print, &mut |spec| text::spec_layout(fcx, lcx, styles, fonts, spec))),
            Fetched::Media(line, fetched) => View::Media(MediaView::new(&fetched, line, available, self.uncropped == Some(start))),
            Fetched::Books(rows) => View::Drawing(embed::books(&rows, available, &mut |spec| text::spec_layout(fcx, lcx, styles, fonts, spec))),
            Fetched::Preview(lang, body) => {
                let drawing = match lang {
                    Lang::Mermaid => embed::mermaid(&body, available, self.print, &mut |spec| text::spec_layout(fcx, lcx, styles, fonts, spec)),
                    _ => embed::math(&body, f64::from(fonts.size), available),
                };
                let Some(drawing) = drawing else {
                    self.embeds.remove(first);
                    return None;
                };
                View::Drawing(drawing)
            }
        };
        let height = view.height();
        self.embeds.insert(first, Embed { key, view, x });
        Some(height)
    }
}

#[cfg(test)]
mod tests {
    use super::book_header;

    #[test]
    fn book_headers_split_note_alias_and_extension() {
        assert_eq!(book_header(" [[Книга]] "), (true, "Книга".into(), "Книга".into()));
        assert_eq!(book_header("[[Папка/Книга.MD|Красивое имя]]"), (true, "Папка/Книга.MD".into(), "Красивое имя".into()));
        assert_eq!(book_header("[[Книга.md#Глава 1]]"), (true, "Книга.md".into(), "Книга".into()));
        assert_eq!(book_header("[[a|b|c]]"), (true, "a".into(), "b|c".into()));
        assert_eq!(book_header("[[Книга]] и ещё"), (true, "Книга".into(), "Книга".into()));
        assert_eq!(book_header("C# in depth.MD"), (false, "C# in depth.MD".into(), "C# in depth".into()));
    }
}
