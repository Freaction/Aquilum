use super::*;

impl GraphView {
    pub(super) fn paint_status(&mut self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>, graph: &Graph) {
        let total = graph.len();
        let first = if self.visible < total { t_with("graph.notesVisible", &[("visible", &self.visible.to_string()), ("total", &total.to_string())]) } else { plural("graph.notes", total as u64) };
        let parts = [first, plural("graph.edges", graph.edges.len() as u64), t_with("graph.scale", &[("scale", &format!("{:.2}", self.camera.scale))])];
        self.paint_facts(ctx, painter, parts.join(Facts::GAP));
    }

    pub(super) fn paint_facts(&mut self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>, text: String) {
        self.facts.text = text;
        self.facts.draw(ctx, painter, Point::new(Facts::INSET, self.size.height - Facts::INSET - Facts::HEIGHT));
    }

    pub(super) fn paint_notice(&mut self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>, title: &str, description: Option<&str>, action: Option<&str>) {
        let tm = theme::current();
        let line = (f64::from(theme::ui_font_settings().size) * number::FONT_LINE_HEIGHT_NORMAL).round();
        let center = Point::new(self.size.width / 2.0, self.size.height / 2.0);
        let icon = size::SIZE_24;
        crate::ui::icons::NETWORK.draw(painter, center - Vec2::new(icon / 2.0, line + icon), icon, 1.6, tm.text_muted);
        let width = (self.size.width - size::SPACE_24 * 2.0).max(1.0);
        let medium = Style { weight: number::FONT_WEIGHT_UI_MEDIUM as f32, ..Style::ui(line) };
        let layout = self.notice[0].layout(ctx, title, width, medium);
        render_text(painter, Affine::translate((center.x - f64::from(layout.width()) / 2.0, center.y - line / 2.0)), layout, &[tm.text_primary.into()], true);
        let mut next_y = center.y + line / 2.0 + size::SPACE_4;
        if let Some(description) = description {
            let layout = self.notice[1].layout(ctx, description, width, Style::ui(line));
            render_text(painter, Affine::translate((center.x - f64::from(layout.width()) / 2.0, next_y)), layout, &[tm.text_secondary.into()], true);
            next_y += line + size::SPACE_8;
        }
        if let Some(action_label) = action {
            let button = ControlSize::S;
            let layout = self.action_line.layout(ctx, action_label, width, button.text());
            let half = (f64::from(layout.width()) + button.chrome(0)) / 2.0;
            let top = next_y + size::SPACE_8;
            let rect = Rect::new(center.x - half, top, center.x + half, top + button.height());
            let look = Look { variant: Variant::Primary, size: button, hovered: self.over_action, active: self.over_action, joined: None, icon_only: false };
            paint_button(painter, rect, look, layout, &[None, None]);
            self.action_rect = Some(rect);
        } else {
            self.action_rect = None;
        }
    }
}
