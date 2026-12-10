use std::ops::RangeInclusive;

use masonry::core::{BrushIndex, render_text};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Rect};
use masonry::parley::Layout;
use masonry::peniko::Brush;

use super::Sheet;
use crate::ui::editor::document::Fold;
use crate::ui::editor::embed::View;
use crate::ui::editor::embed::panel::{self, PAD};
use crate::ui::editor::highlight::Lang;
use crate::ui::editor::markdown::{Block, Fonts};

pub struct Code {
    pub first: usize,
    pub last: usize,
    pub header: bool,
    digits: usize,
    pub body: RangeInclusive<usize>,
    pub panel: Rect,
    pub area: Rect,
}

impl Sheet<'_> {
    pub fn code(&self, i: usize, fonts: &Fonts) -> Code {
        let block = |j: usize| self.doc.block(j);
        let (first, last) = self.doc.code_run(i);
        let fenced = |j: usize| matches!(block(j), Block::Code { fence: true, .. });
        let body = first + usize::from(fenced(first))..=last - usize::from(last > first && fenced(last));
        let math = matches!(block(first), Block::Code { lang: Some(Lang::Math), .. });
        let header = !math && matches!(block(first), Block::Code { first: true, fence: true, .. });
        let frame = self.doc.view(first);
        let (left, right) = self.edges(first);
        let x = left + frame.x(self.doc.line(first), fonts);
        let bottom = self.doc.bottom(last) - f64::from(self.doc.view(last).closes) * PAD;
        let panel = Rect::new(x, self.shift.y + self.doc.top(first), right - frame.right(), self.shift.y + bottom);
        let digits = if body.is_empty() || math { 0 } else { panel::digits(body.end() - body.start() + 1) };
        let area = Rect::new(panel.x0 + PAD + panel::gutter(digits, fonts.ch), panel.y0, panel.x1, panel.y1);
        Code { first, last, header, digits, body, panel, area }
    }

    pub fn shown_lines(&self, body: &RangeInclusive<usize>) -> RangeInclusive<usize> {
        self.doc.at_y(self.shown.0).max(*body.start())..=self.doc.at_y(self.shown.1).min(*body.end())
    }

    pub(super) fn codes(&self, painter: &mut Painter<'_>, first: usize, last: usize, fonts: &Fonts, palette: &[Brush]) -> super::Clips {
        let mut clips = Vec::new();
        let mut i = first;
        while i <= last {
            if self.doc.block(i).is_code() {
                let code = self.code(i, fonts);
                i = code.last;
                if self.doc.paragraph(code.first).fold != Fold::Head {
                    clips.push(self.paint_code(painter, code, fonts, palette));
                }
            }
            i += 1;
        }
        clips
    }

    fn paint_code(&self, painter: &mut Painter<'_>, code: Code, fonts: &Fonts, palette: &[Brush]) -> (RangeInclusive<usize>, Rect) {
        let start = self.doc.paragraph(code.first).start;
        let button = self.chrome.code_button(start).map(|(hovered, done)| (crate::ui::icons::COPY, hovered, done));
        let header = code.header.then(|| panel::Header { height: panel::header(fonts.line), icon: None, button });
        panel::paint(painter, code.panel, panel::Tone::Surface, header);
        self.chrome.block_bar(painter, start);
        if let (Fold::Below, Some(View::Drawing(preview))) = (self.doc.paragraph(code.last).fold, self.doc.paragraph(code.first).embed.map(|e| &e.view)) {
            preview.paint(painter, self.embed_x(code.first), code.panel.y1 - preview.height, 0.0, palette, None, None);
        }
        let baseline = |layout: &Layout<BrushIndex>| layout.lines().next().map_or(0.0, |line| f64::from(line.metrics().baseline));
        for j in self.shown_lines(&code.body).filter(|_| code.digits > 0) {
            let y = self.shift.y + self.doc.origin(j).y + self.doc.paragraph(j).laid().map_or(0.0, baseline) - baseline(&fonts.digits[0]);
            let (mut number, mut x) = (j - code.body.start() + 1, code.area.x0 - PAD);
            while number > 0 {
                x -= f64::from(fonts.ch);
                render_text(painter, Affine::translate((x, y)), &fonts.digits[number % 10], palette, true);
                number /= 10;
            }
        }
        (code.body, code.area)
    }
}
