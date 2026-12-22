use super::*;
use crate::ui::editor::Change;

impl TextEditor {
    pub fn text(&self) -> String {
        self.doc.whole()
    }

    pub fn len(&self) -> usize {
        self.doc.len()
    }

    pub fn offers(&self, command: &crate::ui::editor::slash::Slash) -> bool {
        self.relay.is_none() || command.fits_cell()
    }

    pub fn slash_waits(&self, slash: usize) -> bool {
        self.slash_typed() == Some(slash)
    }

    pub fn rope(&self) -> crop::Rope {
        self.doc.rope()
    }

    #[cfg(test)]
    pub fn caret_rect(&self) -> masonry::kurbo::Rect {
        self.caret()
    }

    #[cfg(test)]
    pub fn flashed(&self) -> Option<Range<usize>> {
        self.flash.as_ref().map(|(range, _)| range.clone())
    }

    pub fn caret_offset(&self) -> usize {
        self.selection().start
    }

    pub fn offset_at(&self, window_to_local: Affine, window: Point) -> usize {
        self.hit(window_to_local * window).0
    }

    pub fn anchor_at(&self, y: f64) -> Option<(usize, f64)> {
        if !self.laid_out() {
            return None;
        }
        let i = self.doc.anchor_line(y.max(0.0));
        Some((self.doc.paragraph(i).start, y - self.doc.top(i)))
    }

    pub fn top_of(&self, offset: usize) -> Option<f64> {
        self.laid_out().then(|| self.doc.y_of(offset.min(self.doc.len())))
    }

    pub(super) fn repaint(this: &mut WidgetMut<'_, Self>) {
        if this.widget.grips.on() {
            this.ctx.request_compose();
        }
        this.ctx.request_layout();
        this.ctx.request_render();
    }

    pub fn can_undo(&self, redo: bool) -> bool {
        self.history.has(redo)
    }

    pub fn undo(this: &mut WidgetMut<'_, Self>, redo: bool) {
        if this.widget.rewind(redo) {
            this.widget.follow_caret = true;
            Self::edited(this);
        }
    }

    pub fn keep_caret(this: &mut WidgetMut<'_, Self>) {
        this.widget.follow_caret = true;
        Self::repaint(this);
    }

    pub(super) fn edited(this: &mut WidgetMut<'_, Self>) {
        this.ctx.submit_action::<TextAction>(this.widget.doc.changed());
        Self::repaint(this);
    }

    pub fn refresh_embeds(this: &mut WidgetMut<'_, Self>) {
        let id = this.ctx.widget_id();
        this.widget.poll_suggest(id);
        if let Some(cell) = &mut this.widget.cell {
            Self::repaint(&mut this.ctx.get_mut(cell));
        }
        Self::repaint(this);
    }

    pub fn reset_text(this: &mut WidgetMut<'_, Self>, text: &str) {
        Self::reset_rope(this, crop::Rope::from(text));
    }

    pub fn reset_rope(this: &mut WidgetMut<'_, Self>, text: crop::Rope) {
        let changes = crate::ui::editor::change::between(&this.widget.doc.rope(), &text);
        Self::apply_outside(this, changes.into_iter().map(|change| (change.at..change.at + change.removed.len(), change.inserted)).collect(), false);
    }

    pub fn margin(this: &mut WidgetMut<'_, Self>, window: Point, left: bool) {
        let y = (this.ctx.window_transform().inverse() * window).y;
        let at = this.widget.beside(y, left);
        Self::select_byte_range(this, at, at);
    }

    pub fn select_byte_range(this: &mut WidgetMut<'_, Self>, start: usize, end: usize) {
        let widget = &mut *this.widget;
        widget.anchor = widget.doc.floor(start);
        widget.focus = widget.doc.floor(end);
        widget.column = None;
        Self::repaint(this);
    }

    pub fn insert_media(this: &mut WidgetMut<'_, Self>, lines: &[String], at: Option<Point>) -> bool {
        if let Some(at) = at {
            let offset = this.widget.offset_at(this.ctx.window_transform().inverse(), at);
            this.widget.anchor = offset;
            this.widget.focus = offset;
            this.widget.column = None;
        }
        if !this.widget.allows_media() {
            return false;
        }
        let caret = this.widget.selection().start;
        let inside = lines.first().is_some_and(|line| line.starts_with('>')) && this.widget.doc.start(this.widget.doc.at_offset(caret)) != caret;
        let text = format!("{}{}", if inside { "\n" } else { "" }, lines.join("\n"));
        if this.widget.table.as_ref().is_some_and(|s| s.active.is_some())
            && let Some(cell) = &mut this.widget.cell
        {
            Self::insert_text(&mut this.ctx.get_mut(cell), &text);
            return true;
        }
        if this.widget.table_active() {
            return false;
        }
        Self::insert_text(this, &text);
        true
    }

    pub fn apply_external(this: &mut WidgetMut<'_, Self>, range: Range<usize>, insert: &str, undoable: bool) {
        Self::apply_outside(this, vec![(range, insert.to_owned())], undoable);
    }

    fn apply_outside(this: &mut WidgetMut<'_, Self>, edits: Vec<(Range<usize>, String)>, undoable: bool) {
        Self::sync_cell(this);
        let widget = &mut *this.widget;
        let before = (widget.anchor, widget.focus);
        let changes: Vec<Change> = edits.into_iter().map(|(range, text)| widget.apply_change(range, text)).collect();
        let map = |at: usize| widget.doc.floor(crate::ui::editor::change::map(at, &changes));
        (widget.anchor, widget.focus) = (map(widget.anchor), map(widget.focus));
        widget.refind(&changes);
        widget.remember(changes, before, Kind::Other, undoable);
        if widget.table.as_ref().is_some_and(|s| s.active.is_some()) {
            widget.follow_cell();
        }
        Self::repaint(this);
    }

    pub fn change_outside(this: &mut WidgetMut<'_, Self>, change: Change, undoable: bool) {
        let widget = &mut *this.widget;
        widget.remember(vec![change], (widget.anchor, widget.focus), Kind::Outside, undoable);
    }

    pub fn dictate_at(this: &mut WidgetMut<'_, Self>, place: Range<usize>) {
        let doc = &this.widget.doc;
        let place = doc.floor(place.start.min(doc.len()))..doc.floor(place.end.min(doc.len()));
        this.widget.speech_preview = Some((place, String::new()));
    }

    pub fn dictation_place(&self) -> Option<Range<usize>> {
        self.speech_preview.as_ref().map(|(place, _)| place.clone())
    }

    pub fn preview_dictation(this: &mut WidgetMut<'_, Self>, text: &str) {
        if !text.is_empty() {
            Self::vacate_place(this);
        }
        let widget = &mut *this.widget;
        let Some(place) = widget.dictation_place() else { return };
        widget.follow_speech |= widget.watching(place.start);
        widget.doc.invalidate(widget.doc.floor(place.start));
        widget.speech_preview = Some((place, text.to_owned()));
        Self::repaint(this);
    }

    pub fn dictate(this: &mut WidgetMut<'_, Self>, text: &str) {
        Self::vacate_place(this);
        let widget = &mut *this.widget;
        let Some(at) = widget.dictation_place().map(|place| place.start) else { return };
        widget.follow_speech |= widget.watching(at);
        widget.speech_preview = Some((at..at, String::new()));
        widget.dispatch(vec![(at..at, text.to_owned())], None, Kind::Other);
        Self::edited(this);
    }

    fn vacate_place(this: &mut WidgetMut<'_, Self>) {
        let Some(place) = this.widget.dictation_place().filter(|place| !place.is_empty()) else { return };
        this.widget.dispatch(vec![(place, String::new())], None, Kind::Other);
        Self::edited(this);
    }

    pub fn end_dictation(this: &mut WidgetMut<'_, Self>) {
        if let Some((place, _)) = this.widget.speech_preview.take() {
            this.widget.doc.invalidate(this.widget.doc.floor(place.start));
            Self::repaint(this);
        }
    }

    fn watching(&self, at: usize) -> bool {
        let draft = self.speech_preview.as_ref().map_or(0, |(_, text)| text.len());
        let end = self.caret_at(at, draft, Affinity::Downstream);
        end.y1 > self.view.0 && end.y0 < self.view.1
    }

    pub fn insert_text(this: &mut WidgetMut<'_, Self>, text: &str) {
        let range = this.widget.selection();
        this.widget.replace(range, text, Kind::Other);
        Self::edited(this);
    }

    pub fn paste_markdown(this: &mut WidgetMut<'_, Self>, text: &str) -> bool {
        let widget = &mut *this.widget;
        let in_code = widget.doc.paragraph(widget.doc.at_offset(widget.focus)).block.is_code();
        if widget.single_line || widget.doc.markdown.is_none() || widget.table_active() || in_code {
            return false;
        }
        Self::insert_text(this, text);
        true
    }
}
