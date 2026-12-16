use std::ops::{Range, RangeInclusive};
use masonry::core::{PaintCtx, PropertiesRef};
use masonry::imaging::Painter;
use masonry::kurbo::{Circle, RoundedRect};
use masonry::properties::{ContentColor, SelectionColor};
use crate::ui::editor::markdown;
use crate::ui::editor::sheet::{Chrome, Sheet};
use super::TextEditor;
use crate::ui::theme;
use crate::ui::tokens::size;

const DOT: f64 = 0.3;

impl TextEditor {
    pub(super) fn do_paint(&mut self, ctx: &mut PaintCtx<'_>, props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let _zone = aq_trace::zone("редактор: отрисовка текста");
        let (top, bottom) = super::visible(ctx.window_transform(), ctx.window_size());
        let (margin, keep) = (bottom - top, self.doc.keep);
        self.painted = ((top - margin).max(keep.0), (bottom + margin).min(keep.1));
        let (first, last) = (self.doc.at_y(self.painted.0), self.doc.at_y(self.painted.1));
        if self.laid_out() {
            let (fcx, lcx) = ctx.text_contexts();
            self.doc.ensure(first..=last, fcx, lcx, &self.styles, self.focused.then(|| self.selection()).as_ref());
        }
        let shown = first..=last;
        let color = props.get::<ContentColor>(ctx.property_cache()).color;
        let tm = theme::current();
        let palette = markdown::palette(&tm, color);
        self.clips = self.sheet().under(painter, shown.clone(), &palette);
        let range = self.selection();
        if !range.is_empty() && ctx.is_focus_target() {
            let sel_color = props.get::<SelectionColor>(ctx.property_cache()).color;
            self.paint_range(painter, shown.clone(), range.clone(), sel_color);
            self.paint_selection_matches(painter, shown.clone(), &range);
        }
        self.paint_extra_selections(painter, shown.clone(), props.get::<SelectionColor>(ctx.property_cache()).color);
        self.paint_hover_terms(painter, shown.clone());
        self.paint_flash(painter, shown.clone());
        for found in self.find_marks(&shown) {
            self.paint_range(painter, shown.clone(), found.clone(), tm.search_match_bg);
        }
        let sheet = self.sheet();
        for (i, top, embed) in sheet.embeds(shown.clone()) {
            let p = self.doc.paragraph(i);
            let mut overlay = self.table.as_ref().filter(|session| session.start == p.start).map(|session| session.overlay()).unwrap_or_default();
            overlay.hover = self.table_hover.filter(|(start, _)| *start == p.start).map(|(_, hit)| hit);
            overlay.hovered |= overlay.hover.is_some();
            overlay.bar_active |= overlay.hover == Some(super::super::table::Hit::Thumb);
            overlay.scroll_x = self.embed_scroll_x(p.start);
            overlay.print = self.doc.print;
            overlay.shown = (!overlay.print).then_some(self.painted);
            overlay.search = self.block_search(p.start..self.doc.folded_end(i));
            let media = self.media_overlay(p.start);
            if media.video.is_none() {
                let hover = self.hovered_link.filter(|(start, _)| *start == p.start).map(|(_, hit)| hit);
                embed.view.paint(painter, sheet.embed_x(i), top, &palette, &overlay, &media, hover);
                self.paint_block_bar(painter, p.start);
            }
            self.paint_link_hover(painter, i);
        }
        sheet.over(painter, &self.clips, shown, &palette);
        for dot in self.dots() {
            painter.fill(dot, color).draw();
        }
    }

    pub fn dots(&self) -> Vec<Circle> {
        let mut dots = Vec::new();
        let lines = if self.doc.masked { self.doc.line_count() } else { 0 };
        let laid = (0..lines).filter_map(|i| Some((self.doc.origin(i) + self.shift(), self.doc.paragraph(i).laid()?)));
        for (origin, line) in laid.flat_map(|(origin, layout)| layout.lines().map(move |line| (origin, line))) {
            let metrics = line.metrics();
            let mut at = origin + masonry::kurbo::Vec2::new(f64::from(metrics.offset), f64::from(metrics.block_min_coord + metrics.block_max_coord) / 2.0);
            for step in line.runs().flat_map(|run| run.visual_clusters()).map(|cluster| f64::from(cluster.advance())) {
                if step > 0.0 {
                    dots.push(Circle::new((at.x + step / 2.0, at.y), step * DOT));
                }
                at.x += step;
            }
        }
        dots
    }

    pub(super) fn sheet(&self) -> Sheet<'_> {
        Sheet { doc: &self.doc, shift: self.shift(), width: self.inner_width(), shown: self.painted, chrome: self }
    }

    pub(super) fn do_post_paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        if !self.videos.is_empty() && self.laid_out() {
            self.paint_videos(ctx, painter);
        }
        if !(ctx.is_focus_target() && ctx.is_window_focused() && self.laid_out()) {
            return;
        }
        if self.table_active() {
            return;
        }
        if !self.caret_visible {
            return;
        }
        let caret = self.relay.as_ref().and_then(|relay| relay.clip).map_or(self.caret(), |clip| self.caret().intersect(clip));
        painter.fill(RoundedRect::from_rect(caret, size::CARET_RADIUS), theme::current().caret_color).draw();
        self.paint_extra_carets(painter, theme::current().caret_color);
    }

    pub(super) fn paint_range(&self, painter: &mut Painter<'_>, shown: RangeInclusive<usize>, range: Range<usize>, color: masonry::peniko::Color) {
        self.sheet().range(painter, &self.clips, shown, range, color);
    }
}

impl Chrome for TextEditor {
    fn code_button(&self, start: usize) -> Option<(bool, bool)> {
        (!self.doc.print).then_some((self.hovered_link == Some((start, 0)), self.copied.is_some_and(|(at, _)| at == start)))
    }

    fn block_bar(&self, painter: &mut Painter<'_>, start: usize) {
        self.paint_block_bar(painter, start);
    }
}
