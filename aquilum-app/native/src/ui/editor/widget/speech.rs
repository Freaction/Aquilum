use super::*;

impl TextEditor {
    pub fn dictate_at(this: &mut WidgetMut<'_, Self>, place: Range<usize>) {
        let doc = &this.widget.doc;
        let place = doc.floor(place.start.min(doc.len()))..doc.floor(place.end.min(doc.len()));
        this.widget.speech_preview = Some((place, String::new()));
        Self::repaint(this);
    }

    pub fn dictation_place(&self) -> Option<Range<usize>> {
        self.speech_preview.as_ref().map(|(place, _)| place.clone())
    }

    pub fn preview_dictation(this: &mut WidgetMut<'_, Self>, text: &str) {
        if !text.is_empty() {
            Self::vacate_place(this);
        }
        let Some((_, draft)) = &mut this.widget.speech_preview else { return };
        if draft != text {
            text.clone_into(draft);
            Self::repaint(this);
        }
    }

    pub fn dictate(this: &mut WidgetMut<'_, Self>, text: &str) {
        Self::vacate_place(this);
        let widget = &mut *this.widget;
        let Some(at) = widget.dictation_place().map(|place| place.start) else { return };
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
        if this.widget.speech_preview.take().is_some() {
            Self::repaint(this);
        }
    }

    pub(in crate::ui::editor) fn speech_end(&self) -> Option<Rect> {
        let (place, draft) = self.speech_preview.as_ref()?;
        let (from, to) = self.doc.loaded_range();
        let laid = (from..=to).contains(&place.start) && self.local(place.start).2.is_some();
        laid.then(|| self.caret_at(place.start, draft.len(), Affinity::Downstream))
    }

    pub(super) fn follow_speech(&mut self, ctx: &mut LayoutCtx<'_>, shift: f64) {
        let end = self.speech_end();
        if let (Some(end), Some(was)) = (end, self.spoken)
            && end.y1 - was - shift > 0.5
        {
            ctx.request_follow(end, end.y1 - was - shift);
        }
        self.spoken = end.map(|end| end.y1);
    }
}
