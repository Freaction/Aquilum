use super::*;

impl TextEditor {
    pub fn selected(&self) -> String {
        self.selected_text().unwrap_or_default()
    }

    pub fn cell_rects(&self) -> Vec<(usize, usize, Rect)> {
        let pad = crate::ui::tokens::size::EDITOR_TABLE_CELL_PADDING;
        let table = |i: usize| Some((i, self.doc.table_at(self.doc.paragraph(i).start)?.1));
        (0..self.doc.line_count()).filter_map(table).flat_map(|(i, view)| view.cells.iter().map(move |cell| (cell.row, cell.col, cell.rect.inset(-pad).with_origin(view.cell_origin(cell, 0.0) + self.embed_origin(i))))).collect()
    }

    pub fn hovered_table(&self) -> Option<usize> {
        self.table_hover.map(|(start, _)| start)
    }

    pub fn table_line(&self) -> bool {
        use crate::ui::editor::table::Hit;
        let hovered = self.table_hover.is_some_and(|(_, hit)| matches!(hit, Hit::ColumnBorder(_) | Hit::RowBorder(_)));
        hovered || self.table.as_ref().is_some_and(|s| s.line != Default::default())
    }

    pub fn table_marks(&self) -> Option<bool> {
        self.table.as_ref().map(|s| s.range.is_some())
    }

    pub fn grips_at(&self) -> [Option<Point>; 2] {
        self.grips.at
    }

    pub fn image_source_shown(&self) -> bool {
        self.doc.source.is_some()
    }

    pub fn image_selected(&self) -> bool {
        self.media.selected.is_some()
    }

    pub fn image_grip(&self) -> Option<Rect> {
        let start = self.media.selected?;
        let view = self.media_view(start)?;
        Some(view.grip() + self.embed_origin(self.doc.at_offset(start)))
    }

    pub fn inline_boxes(&self, line: usize) -> usize {
        self.doc.paragraph(line).decor().boxes.len()
    }

    pub fn warnings(&self) -> Vec<(Rect, String)> {
        (0..self.doc.line_count())
            .filter_map(|i| Some((i, self.doc.paragraph(i).laid()?)))
            .flat_map(|(i, layout)| {
                let origin = self.doc.origin(i) + self.shift();
                self.doc.paragraph(i).decor().placed(layout).filter_map(move |(rect, boxed)| match boxed {
                    markdown::Boxed::Warning(text) => Some((rect + origin, text.clone())),
                    _ => None,
                })
            })
            .collect()
    }

    pub fn stops(&self) -> Vec<f64> {
        let text = self.text();
        let mut stops: Vec<f64> = text.char_indices().map(|(at, _)| at).chain([text.len()]).map(|at| self.caret_at(at, 0, Affinity::Downstream).x0).collect();
        stops.sort_by(f64::total_cmp);
        stops.dedup_by(|next, last| (*next - *last).abs() < 0.01);
        stops
    }

    pub fn caret_box(&self) -> Rect {
        self.caret()
    }

    pub fn brush_at(&self, offset: usize) -> Option<BrushIndex> {
        let (_, local, layout) = self.local(offset);
        layout?.lines().flat_map(|line| line.items().collect::<Vec<_>>()).find_map(|item| match item {
            masonry::parley::PositionedLayoutItem::GlyphRun(run) if run.run().text_range().contains(&local) => Some(run.style().brush.clone()),
            _ => None,
        })
    }
}

impl TextEditor {
    pub fn card_scrollbar(&self) -> Option<crate::ui::scroll::bar::Span> {
        self.doc.paragraphs().filter(|p| p.fold == Fold::Head).find_map(|p| self.block_span(p.start))
    }
}
