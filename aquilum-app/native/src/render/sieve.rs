use masonry::imaging::record::Glyph;
use masonry::imaging::{BlurredRoundedRect, ClipRef, FillRef, GlyphRunRef, GroupRef, PaintSink, StrokeRef};
use masonry::peniko::BrushRef;

use super::paint::{PaintError, Painter};
use super::renderer::{Frame, Renderer};

pub(super) struct Sieve<'a, F> {
    pub inner: &'a mut Painter,
    pub keep: F,
}

impl<F: FnMut(Option<u64>) -> bool> PaintSink for Sieve<'_, F> {
    fn push_clip(&mut self, clip: ClipRef<'_>) {
        self.inner.push_clip(clip);
    }

    fn pop_clip(&mut self) {
        self.inner.pop_clip();
    }

    fn push_group(&mut self, group: GroupRef<'_>) {
        self.inner.push_group(group);
    }

    fn pop_group(&mut self) {
        self.inner.pop_group();
    }

    fn fill(&mut self, draw: FillRef<'_>) {
        let image = match &draw.brush {
            BrushRef::Image(image) => Some(image.image.data.id()),
            _ => None,
        };
        if (self.keep)(image) {
            self.inner.fill(draw);
        }
    }

    fn stroke(&mut self, draw: StrokeRef<'_>) {
        if (self.keep)(None) {
            self.inner.stroke(draw);
        }
    }

    fn glyph_run(&mut self, draw: GlyphRunRef<'_>, glyphs: &mut dyn Iterator<Item = Glyph>) {
        if (self.keep)(None) {
            self.inner.glyph_run(draw, glyphs);
        }
    }

    fn blurred_rounded_rect(&mut self, draw: BlurredRoundedRect) {
        if (self.keep)(None) {
            self.inner.blurred_rounded_rect(draw);
        }
    }
}

impl Renderer {
    pub(super) fn part(&mut self, frame: &Frame<'_>, (x, y, w, h): (u16, u16, u16, u16), seconds: f64, keep: impl FnMut(Option<u64>) -> bool) -> Result<Vec<u32>, PaintError> {
        self.painter.begin(x, y, w, h);
        self.painter.seconds = seconds;
        frame.paint_into(&mut Sieve { inner: &mut self.painter, keep });
        self.painter.finish()?;
        let mut pixels = vec![0u32; usize::from(w) * usize::from(h)];
        self.painter.render_onto(&mut pixels, w, h, (0, 0));
        Ok(pixels)
    }
}
