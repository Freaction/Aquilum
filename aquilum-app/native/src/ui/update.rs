use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, Layer, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef,
    RegisterCtx, UpdateCtx, Widget, WidgetId, WidgetMut, render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Point, Rect, RoundedRect, Size, Stroke};
use masonry::layout::{LenReq, Length};
use masonry::widgets::Flex;

use super::menu::box_shadow;
use super::text::{Line, Style};
use super::tokens::{number, size};
use super::widgets::{ControlSize, IconButton, TextButton, Variant};
use super::{icons, theme};
use crate::i18n::{t, t_with};

/// Доля полосы, которую занимает бегущий отрезок прелоадера.
const SEGMENT: f64 = 0.3;

/// Заставка ожидания поверх окна: заголовок, подпись и полоса. `progress` — проценты; `None` — прелоадер
/// (бегущий отрезок), когда сколько осталось неизвестно: подготовка обновления, сохранение присланного.
pub struct Splash {
    title: String,
    detail: String,
    progress: Option<f64>,
    bar: crate::ui::widgets::Tween,
    phase: f64,
    lines: [Line; 2],
}

impl Splash {
    pub fn new(title: String, detail: String, progress: Option<f64>) -> NewWidget<Self> {
        let bar = crate::ui::widgets::Tween::new(progress.unwrap_or(0.0), crate::ui::widgets::FAST, crate::ui::widgets::EASE_OUT);
        NewWidget::new(Splash { title, detail, progress, bar, phase: 0.5, lines: Default::default() })
    }

    pub fn set(this: &mut WidgetMut<'_, Self>, title: String, detail: String, progress: Option<f64>) {
        let widget = &mut *this.widget;
        if (&widget.title, &widget.detail, widget.progress) != (&title, &detail, progress) {
            (widget.title, widget.detail, widget.progress) = (title, detail, progress);
            if widget.bar.set(progress.unwrap_or(0.0)) || progress.is_none() {
                this.ctx.request_anim_frame();
            }
            this.ctx.request_paint_only();
            this.ctx.request_accessibility_update();
        }
    }
}

impl Widget for Splash {
    type Action = masonry::core::NoAction;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &masonry::core::Update) {
        if matches!(event, masonry::core::Update::WidgetAdded) {
            ctx.request_anim_frame();
        }
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, interval: u64) {
        let busy = self.progress.is_none() && crate::ui::motion::on();
        if busy {
            self.phase = (self.phase + crate::ui::motion::step(interval as f64 / 1e9, crate::ui::motion::LOOP)).fract();
        }
        if self.bar.advance(interval) || busy {
            ctx.request_anim_frame();
        }
        ctx.request_paint_only();
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        ctx.context_size().length(axis).unwrap_or(Length::ZERO)
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let tm = theme::current();
        let window = ctx.content_box();
        painter.fill(window, tm.dialog_overlay_bg).draw();
        let font = theme::ui_font_settings();
        let line = (f64::from(font.size) * number::FONT_LINE_HEIGHT_NORMAL).round();
        let medium = Style { size: font.size, weight: number::FONT_WEIGHT_UI_MEDIUM as f32, line_height: line };
        let pad = size::SPACE_24;
        let gap = size::SPACE_12;
        let width = size::SIZE_256.max(240.0) + pad * 2.0;
        let height = pad * 2.0 + line * 2.0 + gap * 2.0 + size::SIZE_4;
        let card = Rect::from_origin_size(Point::new(((window.width() - width) / 2.0).round(), ((window.height() - height) / 2.0).round()), Size::new(width, height));
        let shape = RoundedRect::from_rect(card, size::DIALOG_RADIUS);
        box_shadow(painter, shape, tm.dialog_shadow);
        painter.fill(shape, tm.dialog_bg).draw();
        painter.stroke(&RoundedRect::from_rect(card.inflate(-0.5, -0.5), size::DIALOG_RADIUS - 0.5), &Stroke::new(size::BORDER_1), tm.dialog_border).draw();
        let inner = card.width() - pad * 2.0;
        let mut y = card.y0 + pad;
        let [title, detail] = &mut self.lines;
        let layout = title.layout(ctx, &self.title, inner, medium);
        render_text(painter, Affine::translate((card.x0 + (card.width() - f64::from(layout.width())) / 2.0, y)), layout, &[tm.text_primary.into()], true);
        y += line + gap;
        let layout = detail.layout(ctx, &self.detail, inner, Style::ui(line));
        render_text(painter, Affine::translate((card.x0 + (card.width() - f64::from(layout.width())) / 2.0, y)), layout, &[tm.text_secondary.into()], true);
        y += line + gap;
        let bar = Rect::new(card.x0 + pad, y, card.x1 - pad, y + size::SIZE_4);
        painter.fill(RoundedRect::from_rect(bar, size::SIZE_4 / 2.0), tm.bg_surface_overlay).draw();
        let (from, to) = match self.progress {
            Some(percent) => (0.0, if percent > 0.0 { self.bar.value().clamp(0.0, 100.0) / 100.0 } else { 0.0 }),
            None => ((self.phase * (1.0 + SEGMENT) - SEGMENT).max(0.0), (self.phase * (1.0 + SEGMENT)).min(1.0)),
        };
        let value = Rect::new(bar.x0 + bar.width() * from, bar.y0, bar.x0 + bar.width() * to, bar.y1);
        painter.fill(RoundedRect::from_rect(value, size::SIZE_4 / 2.0), tm.text_primary).draw();
    }

    fn accessibility_role(&self) -> Role {
        Role::Status
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(format!("{}. {}", self.title, self.detail));
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn as_layer(&mut self) -> Option<&mut dyn Layer> {
        Some(self)
    }
}

impl Layer for Splash {
    fn capture_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, _event: &PointerEvent) {
        ctx.set_handled();
    }
}

pub struct UpdateBar {
    pub install: WidgetId,
    pub close: WidgetId,
}

pub fn update_bar(version: &str) -> (NewWidget<Flex>, UpdateBar) {
    let install = NewWidget::new(TextButton::new(t("update.install"), Variant::Primary).size(ControlSize::S));
    let close = NewWidget::new(IconButton::new(icons::X, t("common.close")));
    let ids = UpdateBar { install: install.id(), close: close.id() };
    (super::notice::notice(&t_with("settings.system.updatesAvailable", &[("version", version)]), |row| row.with_fixed(install).with_fixed(close)), ids)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use masonry::app::RenderRoot;
    use masonry::core::{WidgetTag, WindowEvent};

    use super::Splash;

    const SPLASH: WidgetTag<Splash> = WidgetTag::named("заставка");

    fn runs(progress: Option<f64>, motion: bool) -> bool {
        crate::ui::motion::set(motion);
        let splash = Splash::new("Сохраняем присланное".into(), "Копируем файлы".into(), progress).with_tag(SPLASH);
        let mut root = RenderRoot::new(splash.erased(), |_| {}, crate::test_dir::options(400, 300, 1.0));
        let _ = root.redraw();
        let phase = |root: &RenderRoot| root.get_widget_with_tag(SPLASH).unwrap().inner().phase;
        let before = phase(&root);
        for _ in 0..3 {
            root.handle_window_event(WindowEvent::AnimFrame(Duration::from_millis(100)));
        }
        crate::ui::motion::set(true);
        phase(&root) != before
    }

    #[test]
    fn the_preloader_runs_only_while_progress_is_unknown_and_motion_is_on() {
        assert!(runs(None, true), "прелоадер стоит, пока сколько осталось неизвестно");
        assert!(!runs(Some(40.0), true), "при известном проценте бежит прелоадер");
        assert!(!runs(None, false), "при выключенных анимациях прелоадер бежит");
    }
}
