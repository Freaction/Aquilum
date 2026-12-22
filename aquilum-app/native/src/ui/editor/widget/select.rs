use super::*;

impl TextEditor {
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }

    pub fn selected_text(&self) -> Option<String> {
        let range = self.selection();
        (!range.is_empty() && !self.doc.masked).then(|| self.doc.copy(range))
    }

    pub(super) fn include_caret(&mut self) {
        self.doc.include(self.focus);
    }

    pub(super) fn move_to(&mut self, (offset, affinity): (usize, Affinity), extend: bool) {
        self.focus = offset;
        self.affinity = affinity;
        if !extend {
            self.anchor = offset;
        }
    }

    fn unit_at(&self, point: Point, count: u8) -> Range<usize> {
        self.doc.unit(self.hit(point).0, point - self.shift(), count)
    }

    pub(super) fn select_at(&mut self, point: Point, count: u8, extend: bool) {
        let (offset, affinity) = self.hit(point);
        self.unit = None;
        if extend {
            self.move_to((offset, affinity), true);
            return;
        }
        let range = self.unit_at(point, count.min(3));
        if count >= 2 {
            self.unit = Some((count.min(3), range.clone()));
        }
        self.anchor = range.start;
        self.focus = range.end;
        self.affinity = affinity;
        self.column = None;
    }

    pub(super) fn drag_select(&mut self, point: Point) -> bool {
        let before = (self.anchor, self.focus);
        if self.drag_grip(point) {
            return (self.anchor, self.focus) != before;
        }
        match self.unit.clone() {
            Some((count, first)) => {
                let under = self.unit_at(point, count);
                (self.anchor, self.focus) = if under.start < first.start { (first.end, under.start) } else { (first.start, first.end.max(under.end)) };
                self.column = None;
            }
            None => {
                let target = self.hit(point);
                self.move_to(target, true);
            }
        }
        (self.anchor, self.focus) != before
    }

    pub fn misspelled(&self) -> Option<(Range<usize>, String)> {
        if self.media.selected.is_some() || self.table_active() {
            return None;
        }
        let selection = self.selection();
        let p = self.doc.paragraph(self.doc.at_offset(selection.start));
        let mut words = p.decor().words.iter().map(|(word, plain)| (p.start + word.start..p.start + word.end, plain));
        let (word, plain) = words.find(|(word, _)| word.start <= selection.start && selection.end <= word.end)?;
        self.doc.resolver.as_ref()?.misspelled(plain).then(|| (word, plain.clone()))
    }
}
