use std::collections::VecDeque;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::time::{Duration, Instant};

use masonry::accesskit::{Node, Role};
use masonry::core::{AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut};
use masonry::imaging::Painter;
use masonry::kurbo::{Arc, Axis, Cap, Circle, Point, RoundedRect, Size, Stroke};
use masonry::layout::{LenReq, Length};

use super::METRICS;
use crate::ui::tokens::size;
use crate::ui::widgets::Tip;
use crate::ui::{motion, theme, timer};

pub const LOUDEST: u8 = 12;
const BARS: usize = 18;
const BAR: f64 = 2.0;
const SPACING: f64 = 2.0;
const WAVE: f64 = BARS as f64 * (BAR + SPACING) - SPACING;
const HEIGHT: f64 = size::SIZE_24;
const DOT: f64 = size::SIZE_16;
const CORE: f64 = size::SIZE_8 / 2.0;
const LANE: (f64, f64) = (2.0, 11.0);
const SINGLE: (f64, f64) = (3.0, 22.0);
const STEP: Duration = Duration::from_millis(80);
const BREATH: f64 = 1.6;
const TURN: f64 = 0.9;
const RING: f64 = 6.25;
const RING_STROKE: f64 = 1.5;

#[derive(Clone, Copy, PartialEq)]
pub enum Lanes {
    Voice,
    Sound,
    Both,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Loading,
    Live(Lanes),
    Paused,
    Lost,
}

pub struct Signal {
    mode: Mode,
    label: String,
    loudest: [u8; 2],
    latest: [u8; 2],
    bars: VecDeque<[u8; 2]>,
    started: Instant,
    pushed: Instant,
    tip: Tip,
}

impl Signal {
    pub fn new(mode: Mode, label: String) -> NewWidget<Self> {
        let now = Instant::now();
        let bars = std::iter::repeat_n([0; 2], BARS).collect();
        NewWidget::new(Signal { mode, label, loudest: [0; 2], latest: [0; 2], bars, started: now, pushed: now, tip: Tip::new(true) })
    }

    pub fn hear(this: &mut WidgetMut<'_, Self>, voice: u8, sound: u8) {
        let signal = &mut *this.widget;
        signal.latest = [voice, sound];
        signal.loudest = [signal.loudest[0].max(voice), signal.loudest[1].max(sound)];
    }

    fn advance(&mut self, now: Instant) {
        let steps = (now.duration_since(self.pushed).as_millis() / STEP.as_millis()) as u32;
        for _ in 0..steps.min(BARS as u32) {
            self.bars.pop_front();
            self.bars.push_back(self.loudest);
            self.loudest = self.latest;
        }
        self.pushed += STEP * steps;
    }

    fn paint_dot(&self, painter: &mut Painter<'_>, center: Point) {
        let t = theme::current();
        if self.mode == Mode::Paused {
            painter.fill(Circle::new(center, CORE), t.bg_warning).draw();
            return;
        }
        let breath = if motion::on() { 0.5 - 0.5 * (self.started.elapsed().as_secs_f64() / BREATH * TAU).cos() } else { 1.0 };
        painter.fill(Circle::new(center, DOT / 2.0 - (1.0 - breath) * (DOT / 2.0 - CORE) / 2.0), t.bg_danger_subtle).draw();
        painter.fill(Circle::new(center, CORE), t.bg_danger).draw();
    }

    fn paint_wave(&self, painter: &mut Painter<'_>, left: f64, middle: f64) {
        let t = theme::current();
        let level = |value: u8, (low, high): (f64, f64)| low + (high - low) * f64::from(value.min(LOUDEST)) / f64::from(LOUDEST);
        for (index, bar) in self.bars.iter().enumerate() {
            let x = left + index as f64 * (BAR + SPACING);
            let pill = |top: f64, bottom: f64| RoundedRect::new(x, top, x + BAR, bottom, BAR / 2.0);
            match self.mode {
                Mode::Live(Lanes::Both) => {
                    let (up, down) = (level(bar[0], LANE), level(bar[1], LANE));
                    painter.fill(pill(middle - 1.0 - up, middle - 1.0), t.text_primary).draw();
                    painter.fill(pill(middle + 1.0, middle + 1.0 + down), t.bg_accent).draw();
                }
                Mode::Live(lanes) => {
                    let (value, color) = if lanes == Lanes::Sound { (bar[1], t.bg_accent) } else { (bar[0], t.text_primary) };
                    let half = level(value, SINGLE) / 2.0;
                    painter.fill(pill(middle - half, middle + half), color).draw();
                }
                _ => painter.fill(pill(middle - BAR / 2.0, middle + BAR / 2.0), t.icon_muted).draw(),
            }
        }
    }

    fn paint_spinner(&self, painter: &mut Painter<'_>, center: Point) {
        let t = theme::current();
        let turn = if motion::on() { self.started.elapsed().as_secs_f64() / TURN * TAU } else { 0.0 };
        painter.stroke(&Circle::new(center, RING), &Stroke::new(RING_STROKE), t.border_default).draw();
        let arc = Arc::new(center, (RING, RING), turn - FRAC_PI_2, PI / 2.0, 0.0);
        painter.stroke(&arc, &Stroke::new(RING_STROKE).with_caps(Cap::Round), t.bg_accent).draw();
    }

    fn waves(&self) -> bool {
        matches!(self.mode, Mode::Live(_) | Mode::Paused)
    }
}

impl Widget for Signal {
    type Action = masonry::core::NoAction;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        if !self.label.is_empty() {
            self.tip.pointer(ctx, event);
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        self.tip.update(ctx, event);
        if matches!(event, Update::WidgetAdded) && matches!(self.mode, Mode::Live(_) | Mode::Lost | Mode::Loading) {
            ctx.request_anim_frame();
        }
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, _interval: u64) {
        self.tip.anim_frame(ctx, &self.label);
        match self.mode {
            Mode::Paused => return,
            Mode::Live(_) => {
                self.advance(Instant::now());
                timer::wake(ctx.widget_id(), self.pushed + STEP);
            }
            _ if !motion::on() => return,
            Mode::Loading => ctx.request_anim_frame(),
            Mode::Lost => timer::wake(ctx.widget_id(), Instant::now() + STEP),
        }
        ctx.request_paint_only();
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, _ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        let wave = if self.waves() { METRICS.gap + WAVE } else { 0.0 };
        Length::px(match axis {
            Axis::Horizontal => DOT + wave,
            Axis::Vertical => if self.waves() { HEIGHT } else { DOT },
        })
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let bounds = ctx.content_box();
        let center = Point::new(bounds.x0 + DOT / 2.0, bounds.center().y);
        if self.mode == Mode::Loading {
            self.paint_spinner(painter, center);
            return;
        }
        self.paint_dot(painter, center);
        if self.waves() {
            self.paint_wave(painter, bounds.x0 + DOT + METRICS.gap, center.y);
        }
    }

    fn accessibility_role(&self) -> Role {
        if self.mode == Mode::Loading { Role::ProgressIndicator } else { Role::Meter }
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_label(self.label.clone());
        if let Some(last) = self.bars.back() {
            node.set_numeric_value(f64::from(last[0].max(last[1])) / f64::from(LOUDEST));
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}
