use std::time::{Duration, Instant};

use masonry::accesskit::{Node, Role};
use masonry::core::{render_text, AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Size, Vec2};
use masonry::layout::{LenReq, Length};

use super::METRICS;
use crate::ui::widgets::Paint;
use crate::ui::{text, theme, timer};

pub struct Clock {
    run: Duration,
    since: Option<Instant>,
    paint: Paint,
    shown: String,
    line: text::Line,
}

impl Clock {
    pub fn new(run: Duration, since: Option<Instant>, paint: Paint) -> NewWidget<Self> {
        let mut clock = Clock { run, since, paint, shown: String::new(), line: text::Line::tabular() };
        clock.shown = format(clock.seconds());
        NewWidget::new(clock)
    }

    fn seconds(&self) -> u64 {
        (self.run + self.since.map_or(Duration::ZERO, |since| since.elapsed())).as_secs()
    }
}

fn format(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes:02}:{seconds:02}") }
}

impl Widget for Clock {
    type Action = masonry::core::NoAction;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        self.line.refresh(ctx, event);
        if matches!(event, Update::WidgetAdded) && self.since.is_some() {
            ctx.request_anim_frame();
        }
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, _interval: u64) {
        let Some(since) = self.since else { return };
        let seconds = self.seconds();
        let shown = format(seconds);
        if shown.len() != self.shown.len() {
            ctx.request_layout();
        }
        if shown != self.shown {
            self.shown = shown;
            ctx.request_paint_only();
            ctx.request_accessibility_update();
        }
        timer::wake(ctx.widget_id(), since + Duration::from_secs(seconds + 1).saturating_sub(self.run));
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        let style = METRICS.text();
        match axis {
            Axis::Horizontal => {
                let (fcx, lcx) = ctx.text_contexts();
                Length::px(self.line.width(fcx, lcx, &self.shown, style).ceil())
            }
            Axis::Vertical => Length::px(style.line_height),
        }
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let bounds = ctx.content_box();
        let style = METRICS.text();
        let color = (self.paint)(&theme::current());
        let layout = self.line.layout(ctx, &self.shown, f64::INFINITY, style);
        let origin = Vec2::new(bounds.x0, bounds.y0 + (bounds.height() - style.line_height) / 2.0);
        render_text(painter, Affine::translate(origin), layout, &[color.into()], true);
    }

    fn accessibility_role(&self) -> Role {
        Role::Timer
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.shown.clone());
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn minutes_and_seconds_turn_into_hours_after_an_hour() {
        assert_eq!(super::format(84), "01:24");
        assert_eq!(super::format(3599), "59:59");
        assert_eq!(super::format(3600 + 62), "1:01:02");
    }
}
