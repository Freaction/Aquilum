mod layer;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::time::Instant;

use masonry::core::{EventCtx, LayerType, PointerEvent, Update, UpdateCtx};
use masonry::kurbo::{Axis, Point, Rect};

use layer::TipLayer;

use crate::ui::keymap::gesture::{TIP_DELAY, TIP_RESHOW};
use crate::ui::keymap::{Command, Scope, pointer};
use crate::ui::widgets::Keycaps;

thread_local! {
    static HIDDEN: Cell<Option<Instant>> = const { Cell::new(None) };
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    Waiting(Instant),
    Shown,
    Spent,
    Held,
}

pub struct Tip {
    pub(crate) label: bool,
    keys: Option<Command>,
    axis: Axis,
    state: State,
    spot: Option<Rect>,
}

impl Tip {
    pub fn new(label: bool) -> Self {
        Tip { label, keys: None, axis: Axis::Vertical, state: State::Idle, spot: None }
    }

    pub fn hold(&mut self, spot: Option<Rect>) {
        self.state = if spot.is_some() { State::Held } else { State::Idle };
        self.spot = spot;
    }

    pub fn aim(&mut self, ctx: &mut EventCtx<'_>, spot: Option<Rect>) {
        if spot != self.spot && self.state != State::Held {
            self.spot = spot;
            self.label = spot.is_some();
            self.state = State::Idle;
            ctx.request_anim_frame();
        }
    }

    pub fn keys(&mut self, command: Command) {
        self.keys = Some(command).filter(|command| !Keycaps::of(Scope::Global, *command).is_empty());
    }

    pub fn beside(&mut self) {
        self.axis = Axis::Horizontal;
    }

    pub fn pointer(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        match event {
            PointerEvent::Move(update) if (self.label || self.keys.is_some()) && self.state == State::Idle && pointer::hovers(update.pointer.pointer_type) => {
                let warm = HIDDEN.get().is_some_and(|at| at.elapsed() < TIP_DELAY);
                let due = Instant::now() + if warm { TIP_RESHOW } else { TIP_DELAY };
                self.state = State::Waiting(due);
                crate::ui::timer::wake(ctx.widget_id(), due);
            }
            PointerEvent::Down(_) | PointerEvent::Scroll(_) if !matches!(self.state, State::Spent | State::Held) => {
                self.state = State::Spent;
                ctx.request_anim_frame();
            }
            _ => {}
        }
    }

    pub fn update(&mut self, ctx: &mut UpdateCtx<'_>, event: &Update) {
        let over = match event {
            Update::HoveredChanged(false) => self.state != State::Held,
            Update::FocusChanged(false) => self.state == State::Held,
            _ => matches!(event, Update::DisabledChanged(true) | Update::StashedChanged(true)),
        };
        if over {
            self.state = State::Idle;
            self.sync(ctx);
        }
    }

    pub fn anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, text: &str) {
        self.sync(ctx);
        let appears = match self.state {
            State::Waiting(due) if Instant::now() < due => {
                crate::ui::timer::wake(ctx.widget_id(), due);
                false
            }
            State::Waiting(_) => {
                self.state = if ctx.is_hovered() { State::Shown } else { State::Idle };
                self.state == State::Shown
            }
            State::Held => ctx.get_attached_layer::<TipLayer>().is_none(),
            _ => false,
        };
        if appears {
            let area = self.spot.unwrap_or_else(|| Rect::from_origin_size(Point::ORIGIN, ctx.border_box().size()));
            let trigger = ctx.window_transform().transform_rect_bbox(area);
            let keys = self.keys.map_or_else(Keycaps::default, |command| Keycaps::of(Scope::Global, command));
            let layer = TipLayer::new(text, keys, trigger, self.axis);
            ctx.create_attached_layer(LayerType::Tooltip(text.to_owned()), layer, Point::ORIGIN);
        }
    }

    fn sync(&mut self, ctx: &mut UpdateCtx<'_>) {
        if !matches!(self.state, State::Shown | State::Held)
            && let Some(layer) = ctx.get_attached_layer::<TipLayer>()
        {
            ctx.remove_layer(layer);
            HIDDEN.set(Some(Instant::now()));
        }
    }
}
