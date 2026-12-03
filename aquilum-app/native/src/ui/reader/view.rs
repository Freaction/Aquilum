use super::*;

impl ReaderView {
    pub fn new(session: Session, settings: Settings, title: String, total: u32, can_quote: bool, active: Option<String>) -> (NewWidget<Self>, ReaderIds) {
        Self::build(Content::Flow(Box::new(session)), settings, title, total, can_quote, active)
    }

    pub fn new_pdf(session: crate::reader::pdf::Session, settings: Settings, title: String, total: u32) -> (NewWidget<Self>, ReaderIds) {
        Self::build(Content::Pdf(Box::new(session)), settings, title, total, false, None)
    }

    fn build(session: Content, settings: Settings, title: String, total: u32, can_quote: bool, active: Option<String>) -> (NewWidget<Self>, ReaderIds) {
        let pdf_controls: Vec<_> = if session.pdf().is_some() {
            [(icons::CHEVRON_LEFT, "previousPage"), (icons::CHEVRON_RIGHT, "nextPage"), (icons::MINUS, "zoomOut"), (icons::PLUS, "zoomIn"), (icons::MOVE_HORIZONTAL, "fitWidth"), (icons::FILE, "fitPage")]
                .into_iter().map(|(icon, key)| NewWidget::new(IconButton::new(icon, t(&format!("reader.pdf.{key}"))))).collect()
        } else { Vec::new() };
        let settings_button = NewWidget::new(IconButton::new(icons::SETTINGS_2, t("reader.settings")));
        let close = NewWidget::new(IconButton::new(icons::X, t("reader.close")));
        let quote_button = can_quote.then(|| NewWidget::new(TextButton::new(t("reader.quote"), Variant::Primary).size(ControlSize::S)));
        let ids = ReaderIds { settings: settings_button.id(), close: close.id(), quote: quote_button.as_ref().map(NewWidget::id), pdf: pdf_controls.iter().map(NewWidget::id).collect() };
        let view = ReaderView {
            layer: Default::default(),
            intro: crate::ui::widgets::Intro::new(crate::ui::widgets::NORMAL),
            session,
            pdf_controls: pdf_controls.into_iter().map(NewWidget::to_pod).collect(),
            pdf_drag: None,
            pdf_bar: Rect::ZERO,
            settings,
            title,
            total: total.max(1),
            fraction: 0.0,
            report: true,
            wheel: 0.0,
            swipe: None,
            settings_button: settings_button.to_pod(),
            close: close.to_pod(),
            popover: None,
            title_line: Line::default(),
            pages_line: Line::default(),
            header: size::SPACE_48,
            insets: Insets::ZERO,
            room: Rect::ZERO,
            body: Rect::ZERO,
            popover_rect: Rect::ZERO,
            hover: None,
            bar: crate::ui::widgets::Tween::new(0.0, crate::ui::widgets::FAST, crate::ui::motion::EASE_LINEAR),
            zones: std::array::from_fn(|_| crate::ui::widgets::Tween::new(0.0, crate::ui::widgets::FAST, crate::ui::motion::EASE_DEFAULT)),
            selection: None,
            selecting: false,
            quotes: Vec::new(),
            marks: None,
            active,
            hovered: None,
            quote_rects: Vec::new(),
            labels: Vec::new(),
            quote_button: quote_button.map(NewWidget::to_pod),
            toolbar: Rect::ZERO,
            preview: Rect::ZERO,
            preview_line: Line::default(),
            mark_lines: Vec::new(),
        };
        (NewWidget::new(view), ids)
    }

    pub fn set_settings(this: &mut WidgetMut<'_, Self>, settings: Settings) {
        if this.widget.settings != settings {
            this.widget.settings = settings;
            this.widget.report = true;
            this.ctx.request_layout();
        }
    }

    pub fn set_insets(this: &mut WidgetMut<'_, Self>, insets: Insets) {
        if this.widget.insets != insets {
            this.widget.insets = insets;
            this.widget.report = true;
            this.ctx.request_layout();
        }
    }

    pub fn set_popover(this: &mut WidgetMut<'_, Self>, popover: Option<NewWidget<dyn Widget>>) {
        if let Some(old) = this.widget.popover.take() {
            this.ctx.remove_child(old);
        }
        this.widget.popover = popover.map(NewWidget::to_pod);
        this.ctx.children_changed();
        this.ctx.request_layout();
    }

    pub fn set_quotes(this: &mut WidgetMut<'_, Self>, quotes: Vec<(String, String)>) {
        this.widget.quotes = quotes;
        this.widget.marks = None;
        this.ctx.request_paint_only();
    }

    pub fn clear_selection(this: &mut WidgetMut<'_, Self>) {
        if this.widget.selection.take().is_some() {
            this.ctx.request_layout();
        }
    }

    pub fn quote(&self) -> Option<(String, String)> {
        let (from, to) = self.ordered()?;
        let text = self.session.text(from, to);
        let cfi = self.session.range_cfi(from, to)?;
        (!text.is_empty()).then_some((text, cfi))
    }

    pub fn position(&self) -> Option<(u32, String, f64)> {
        let (position, fraction) = self.session.location()?;
        Some((self.total, position, fraction))
    }

    pub(super) fn ordered(&self) -> Option<(Spot, Spot)> {
        let (a, b) = self.selection?;
        (a != b).then(|| if a < b { (a, b) } else { (b, a) })
    }

    pub(super) fn marks(&mut self) -> &[(Spot, Spot, String, String)] {
        let section = self.session.section();
        if self.marks.as_ref().is_none_or(|(s, _)| *s != section) {
            let resolved = self.quotes.iter().filter_map(|(cfi, label)| self.session.resolve(cfi).map(|(a, b)| (a, b, cfi.clone(), label.clone()))).collect();
            self.marks = Some((section, resolved));
        }
        &self.marks.as_ref().expect("метки посчитаны выше").1
    }

    pub(super) fn quote_shapes(&mut self) -> Vec<(Vec<Rect>, String, String)> {
        let marks = self.marks().to_vec();
        marks.into_iter().map(|(a, b, cfi, label)| (self.session.rects(a, b), cfi, label)).filter(|(rects, ..)| !rects.is_empty()).collect()
    }

    pub(super) fn quote_fill(&self, index: usize, cfi: &str) -> masonry::peniko::Color {
        let tm = theme::current();
        if self.active.as_deref() == Some(cfi) {
            tm.reader_quote_active_bg
        } else if self.hovered == Some(index) {
            tm.reader_quote_hover_bg
        } else {
            tm.reader_quote_bg
        }
    }

    pub(super) fn set_quote_hover(&mut self, ctx: &mut EventCtx<'_>, hovered: Option<usize>) {
        if hovered != self.hovered {
            self.hovered = hovered;
            ctx.request_paint_only();
        }
    }

    #[cfg(test)]
    pub fn label_rects(&self) -> Vec<Rect> {
        self.labels.iter().map(|(r, _)| *r).collect()
    }

    #[cfg(test)]
    pub fn quote_boxes(&self) -> Vec<(String, Vec<Rect>)> {
        let offset = self.body.origin().to_vec2();
        self.quote_rects.iter().map(|(cfi, rects)| (cfi.clone(), rects.iter().map(|r| *r + offset).collect())).collect()
    }

    pub fn has_popover(&self) -> bool {
        self.popover.is_some()
    }

    pub(super) fn current(&self) -> u32 {
        if let Some(pdf) = self.session.pdf() { return pdf.current().min(pdf.total()); }
        ((self.fraction.clamp(0.0, 1.0) * f64::from(self.total)).round() as u32).min(self.total)
    }

    pub(super) fn line_height() -> f64 {
        (f64::from(theme::ui_font_settings().size) * number::FONT_LINE_HEIGHT_NORMAL).round()
    }
}
