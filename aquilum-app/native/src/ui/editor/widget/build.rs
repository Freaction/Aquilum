use super::*;

impl TextEditor {
    pub fn new(text: &str) -> Self {
        TextEditor::with(Document::new(text))
    }

    pub fn windowed(text: crop::Rope) -> Self {
        TextEditor::with(Document::windowed(text))
    }

    pub fn entire(text: crop::Rope) -> Self {
        TextEditor::with(Document::entire(text))
    }

    fn with(doc: Document) -> Self {
        let mut styles = StyleSet::new(16.0);
        styles.insert(StyleProperty::LineHeight(masonry::parley::LineHeight::FontSizeRelative(1.2)));
        TextEditor {
            doc,
            history: History::default(),
            styles,
            style: None,
            anchor: 0,
            focus: 0,
            affinity: Affinity::Downstream,
            column: None,
            compose: None,
            speech_preview: None,
            width: 0.0,
            past_end: 0.0,
            caret_visible: true,
            follow_caret: false,
            follow_speech: false,
            view: (0.0, 0.0),
            drag_at: None,
            painted: (0.0, 0.0),
            blink_start: std::time::Instant::now(),
            single_line: false,
            wraps: false,
            centered: false,
            renaming: false,
            scroll_x: 0.0,
            focused: false,
            table: None,
            cell: None,
            relay: None,
            table_hover: None,
            embed_scrolls: std::collections::HashMap::new(),
            clips: Vec::new(),
            block_bar: None,
            copied: None,
            media: media::MediaState::default(),
            videos: crate::video::Owned::default(),
            hovered_link: None,
            tip: crate::ui::widgets::Tip::new(false),
            tip_text: String::new(),
            unit: None,
            suggest: None,
            find: find::Find::default(),
            smart: Smart::default(),
            suggest_shown: None,
            slash: None,
            menu: Default::default(),
            grips: Default::default(),
            hover_terms: Vec::new(),
            flash: None,
            extra_cursors: Vec::new(),
            wake: None,
        }
    }

    pub fn single_line(text: &str) -> Self {
        let text = text.replace(['\r', '\n'], " ");
        TextEditor { single_line: true, ..TextEditor::new(&text) }
    }

    pub fn printed(mut self) -> Self {
        self.doc.print = true;
        self
    }

    pub fn wrapping(mut self) -> Self {
        self.wraps = true;
        self
    }

    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    pub fn renaming(mut self) -> Self {
        self.renaming = true;
        self
    }

    pub fn markdown(mut self) -> Self {
        let size = font_size(&self.styles);
        self.doc.set_markdown(Some(Fonts::new(size, self.smart)));
        if self.relay.is_none() {
            self.cell = Some(TextEditor::cell_pod());
        }
        self
    }

    pub fn past_end(mut self, past_end: f64) -> Self {
        self.past_end = past_end;
        self
    }

    pub fn report_edits(mut self) -> Self {
        self.doc.report_edits();
        self
    }

    pub fn with_wake(mut self, wake: std::sync::Arc<dyn Fn() + Send + Sync>) -> Self {
        self.wake = Some(wake);
        self
    }

    pub fn with_resolver(mut self, resolver: Option<std::sync::Arc<dyn crate::ui::editor::resolve::Resolver>>) -> Self {
        self.doc.resolver = resolver;
        self
    }

    pub fn mask(&mut self, masked: bool) {
        self.doc.masked = masked;
    }

    pub fn masked(&self) -> bool {
        self.doc.masked
    }

    pub fn set_masked(this: &mut WidgetMut<'_, Self>, masked: bool) {
        this.widget.mask(masked);
        this.widget.doc.fonts_changed();
        this.widget.follow_caret = true;
        this.ctx.request_layout();
    }

    pub fn styled(mut self, style: fn() -> Vec<StyleProperty>) -> Self {
        for property in style() {
            self.styles.insert(property);
        }
        self.style = Some(style);
        self
    }
}
