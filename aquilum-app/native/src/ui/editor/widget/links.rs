use super::*;
use crate::ui::editor::resolve::Request;

impl TextEditor {
    fn link_at(&self, point: Point) -> Option<&crate::ui::editor::markdown::Link> {
        self.index_at(point)?;
        self.doc.link_at(point - self.shift())
    }

    fn warning_at(&self, point: Point) -> Option<(Rect, String)> {
        self.index_at(point)?;
        let (spot, text) = self.doc.warning_at(point - self.shift())?;
        Some((spot + self.shift(), text.to_owned()))
    }

    fn task_at(&self, point: Point) -> Option<(Range<usize>, bool)> {
        let i = self.index_at(point)?;
        let p = self.doc.paragraph(i);
        let (range, done) = p.block.item()?.task()?;
        if p.laid().is_none() || matches!(p.fold, Fold::Head | Fold::Member) || markdown::Part::Task.shown(p.decor().selection.as_ref(), &range) {
            return None;
        }
        let rect = self.sheet().checkbox(i, range.start);
        rect.contains(point).then_some((p.start + range.start + 1..p.start + range.end - 1, done))
    }

    fn card_at(&self, point: Point) -> Option<(usize, &crate::ui::editor::embed::Drawing, Point)> {
        match self.head_embed_at(point)? {
            (p, crate::ui::editor::embed::View::Drawing(drawing), local) => Some((p.start, drawing, local + Vec2::new(drawing.scrolled(self.embed_scroll_x(p.start)), 0.0))),
            _ => None,
        }
    }

    fn card_action_at(&self, point: Point) -> Option<crate::ui::editor::embed::Action> {
        self.card_at(point).and_then(|(_, drawing, local)| drawing.action_at(local).cloned())
    }

    fn card_link_at(&self, point: Point) -> Option<(usize, usize)> {
        self.card_at(point).and_then(|(start, drawing, local)| drawing.link_at(local).map(|hit| (start, hit)))
    }

    pub fn warn(this: &mut WidgetMut<'_, Self>, text: Option<String>) {
        let caret = this.widget.caret();
        this.widget.tip.hold(text.as_ref().map(|_| caret));
        this.widget.tip_text = text.unwrap_or_default();
        this.ctx.request_anim_frame();
    }

    pub(super) fn hover_text(&mut self, ctx: &mut EventCtx<'_>, point: Point) {
        self.bar_hover(ctx, point);
        let warning = self.warning_at(point);
        self.tip.aim(ctx, warning.as_ref().map(|(spot, _)| *spot));
        if let Some((_, text)) = warning {
            self.tip_text = text;
        }
        let link = self.button_at(point);
        if link != self.hovered_link {
            self.hovered_link = link;
            ctx.request_render();
        }
    }

    fn button_at(&self, point: Point) -> Option<(usize, usize)> {
        self.card_link_at(point).or(self.copy_hover(point).map(|start| (start, 0)))
    }

    pub(super) fn hand(&self, point: Point) -> bool {
        self.link_at(point).is_some() || self.task_at(point).is_some() || self.card_action_at(point).is_some() || self.button_at(point).is_some()
    }

    pub(super) fn paint_link_hover(&self, painter: &mut Painter<'_>, i: usize) {
        let p = self.doc.paragraph(i);
        if let Some((_, hit)) = self.hovered_link.filter(|(start, _)| *start == p.start)
            && let Some(crate::ui::editor::embed::View::Drawing(drawing)) = p.embed.map(|e| &e.view)
        {
            drawing.paint_hover(painter, self.embed_x(i) - drawing.scrolled(self.embed_scroll_x(p.start)), self.doc.top(i), hit);
        }
    }

    pub(super) fn card_click(&mut self, ctx: &mut EventCtx<'_>, point: Point, new_tab: bool) -> bool {
        let Some(resolver) = self.doc.resolver.clone() else { return false };
        let Some(action) = self.card_action_at(point) else { return false };
        resolver.request(match action {
            crate::ui::editor::embed::Action::Task { target, line } => Request::ToggleTask { target, line },
            crate::ui::editor::embed::Action::Link { target } => Request::Open { target, wiki: true, new_tab },
            crate::ui::editor::embed::Action::Read { file, page } => Request::Read { file, page },
            crate::ui::editor::embed::Action::Menu { file } => Request::FileMenu { file, at: ctx.window_transform() * point },
        });
        ctx.set_handled();
        true
    }

    pub(super) fn toggle_task(&mut self, ctx: &mut EventCtx<'_>, point: Point) -> bool {
        let Some((mark, done)) = self.task_at(point) else { return false };
        self.dispatch(vec![(mark, if done { " " } else { "x" }.to_owned())], None, Kind::Other);
        ctx.set_handled();
        self.changed(ctx);
        true
    }

    pub(super) fn open_link(&mut self, ctx: &mut EventCtx<'_>, point: Point, new_tab: bool) -> bool {
        let Some(resolver) = self.doc.resolver.clone() else { return false };
        let Some(link) = self.link_at(point) else { return false };
        resolver.request(Request::Open { target: link.target.clone(), wiki: link.wiki, new_tab });
        ctx.set_handled();
        true
    }
}
