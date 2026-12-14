mod matrix;
#[cfg(test)]
mod tests;

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, Layer, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Update,
    UpdateCtx, Widget, WidgetMut, render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Point, Rect, RoundedRect, Size, Vec2};
use masonry::layout::{LenReq, Length};

use super::icons::Icon;
use super::text::{Line, Style};
use super::tokens::{number, size};
use super::widgets::{EASE_OUT, Intro, NORMAL, Tween};
use super::{dialog, motion, theme};
use crate::render::fade::LayerId;

const PAD: f64 = size::SPACE_20;
const SECTION: f64 = size::SPACE_16;

pub struct Task {
    pub icon: Icon,
    pub title: String,
    pub detail: String,
    pub percent: Option<f64>,
    pub note: String,
    pub hint: String,
}

pub struct Progress {
    task: Task,
    overlay: bool,
    intro: Intro,
    bar: Tween,
    id: LayerId,
    lines: [Line; 5],
}

struct Metrics {
    title: Style,
    small: Style,
    percent: Style,
    head: f64,
    height: f64,
}

fn tight(size: f64, weight: f64) -> Style {
    Style { size: size as f32, weight: weight as f32, line_height: (size * number::FONT_LINE_HEIGHT_TIGHT).round() }
}

impl Progress {
    pub fn overlay(task: Task) -> NewWidget<Self> {
        Self::build(task, true)
    }

    pub fn inline(task: Task) -> NewWidget<Self> {
        Self::build(task, false)
    }

    fn build(task: Task, overlay: bool) -> NewWidget<Self> {
        let bar = Tween::new(task.percent.unwrap_or(0.0), motion::MORPH, EASE_OUT);
        let mut intro = Intro::new(NORMAL);
        if !overlay {
            intro.finish();
        }
        NewWidget::new(Progress { task, overlay, intro, bar, id: LayerId::default(), lines: [Line::default(), Line::default(), Line::tabular(), Line::default(), Line::default()] })
    }

    pub fn set(this: &mut WidgetMut<'_, Self>, task: Task) {
        this.widget.bar.set(task.percent.unwrap_or(0.0));
        this.widget.task = task;
        this.ctx.request_layout();
        this.ctx.request_anim_frame();
        this.ctx.request_accessibility_update();
    }

    fn metrics(&self) -> Metrics {
        let font = theme::ui_font_settings();
        let base = f64::from(font.size);
        let (title, small) = (tight(base, number::FONT_WEIGHT_UI_STRONG), tight(f64::from(super::text::small(font.size)), f64::from(font.weight)));
        let percent = tight((base * size::FONT_SIZE_24 / size::FONT_SIZE_UI_BASE).round(), number::FONT_WEIGHT_UI_STRONG);
        let head = size::SIZE_36.max(title.line_height + size::SPACE_2 + small.line_height);
        let notes = if self.task.note.is_empty() && self.task.hint.is_empty() { 0.0 } else { SECTION + small.line_height };
        Metrics { title, small, percent, head, height: PAD * 2.0 + head + SECTION + matrix::HEIGHT + notes }
    }

    fn content(&mut self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>, card: Rect, m: &Metrics) {
        let t = theme::current();
        let inner = card.inflate(-PAD, -PAD);
        let tile = Rect::from_origin_size((inner.x0, inner.y0 + ((m.head - size::SIZE_36) / 2.0).round()), (size::SIZE_36, size::SIZE_36));
        painter.fill(RoundedRect::from_rect(tile, size::RADIUS_XL), t.bg_accent_subtle).draw();
        let glyph = size::SIZE_18;
        self.task.icon.draw(painter, tile.center() - Vec2::new(glyph / 2.0, glyph / 2.0), glyph, number::ICON_BUTTON_ICON_STROKE, t.icon_accent);
        let [title, detail, percent, note, hint] = &mut self.lines;
        let mut right = inner.x1;
        if let Some(value) = self.task.percent {
            let layout = percent.layout(ctx, &format!("{}%", value.round()), inner.width(), m.percent);
            right -= f64::from(layout.width());
            render_text(painter, Affine::translate((right, inner.y0 + ((m.head - m.percent.line_height) / 2.0).round())), layout, &[t.text_primary.into()], true);
            right -= size::SPACE_12;
        }
        let x = tile.x1 + size::SPACE_12;
        let top = inner.y0 + ((m.head - m.title.line_height - size::SPACE_2 - m.small.line_height) / 2.0).round();
        let layout = title.layout(ctx, &self.task.title, right - x, m.title);
        render_text(painter, Affine::translate((x, top)), layout, &[t.text_primary.into()], true);
        let layout = detail.layout(ctx, &self.task.detail, right - x, m.small);
        render_text(painter, Affine::translate((x, top + m.title.line_height + size::SPACE_2)), layout, &[t.text_tertiary.into()], true);
        let y = inner.y0 + m.head + SECTION;
        let fill = self.task.percent.map(|_| self.bar.value().clamp(0.0, 100.0) / 100.0);
        matrix::paint(painter, Rect::new(inner.x0, y, inner.x1, y + matrix::HEIGHT), fill, matrix::phase());
        let y = y + matrix::HEIGHT + SECTION;
        let layout = hint.layout(ctx, &self.task.hint, inner.width(), m.small);
        let right = inner.x1 - f64::from(layout.width());
        render_text(painter, Affine::translate((right, y)), layout, &[t.text_disabled.into()], true);
        let layout = note.layout(ctx, &self.task.note, right - inner.x0 - size::SPACE_12, m.small);
        render_text(painter, Affine::translate((inner.x0, y)), layout, &[t.text_tertiary.into()], true);
    }
}

impl Widget for Progress {
    type Action = masonry::core::NoAction;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if matches!(event, Update::WidgetAdded) {
            if self.overlay {
                self.id.set(ctx.widget_id().to_raw());
            }
            ctx.request_anim_frame();
        }
        for line in &mut self.lines {
            line.refresh(ctx, event);
        }
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, interval: u64) {
        let moving = self.intro.advance(interval) | self.bar.advance(interval);
        if moving || self.task.percent.is_none() && motion::on() {
            ctx.request_anim_frame();
        }
        ctx.request_paint_only();
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, len_req: LenReq, _cross: Option<Length>) -> Length {
        match (self.overlay, axis) {
            (true, _) => ctx.context_size().length(axis).unwrap_or(Length::ZERO),
            (false, Axis::Horizontal) => match len_req {
                LenReq::FitContent(room) => Length::px(size::SIZE_320.min(room.get())),
                _ => Length::px(size::SIZE_320),
            },
            (false, Axis::Vertical) => Length::px(self.metrics().height),
        }
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let m = self.metrics();
        let window = ctx.content_box();
        if !self.overlay {
            return self.content(ctx, painter, window, &m);
        }
        let width = size::SIZE_320.min(window.width() - size::SPACE_16 * 2.0);
        let card = Rect::from_origin_size(Point::new(((window.width() - width) / 2.0).round(), ((window.height() - m.height) / 2.0).round()), Size::new(width, m.height));
        dialog::backdrop(painter, &self.id, window, card, self.intro.running().then(|| self.intro.value()));
        dialog::frame(painter, window, card);
        self.content(ctx, painter, card, &m);
    }

    fn accessibility_role(&self) -> Role {
        Role::Status
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(format!("{}. {}", self.task.title, self.task.detail));
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn as_layer(&mut self) -> Option<&mut dyn Layer> {
        Some(self)
    }
}

impl Layer for Progress {
    fn capture_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, _event: &PointerEvent) {
        ctx.set_handled();
    }
}

