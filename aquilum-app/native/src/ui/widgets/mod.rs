mod buttons;
mod appear;
mod caption;
mod collapse;
mod control_bar;
mod countdown;
mod document_item;
mod facts;
mod items;
mod kbd;
mod label;
mod layout;
mod modes;
mod sash;
mod size;
mod tip;

pub use control_bar::ControlBar;
pub use buttons::*;
pub use appear::*;
pub use caption::Caption;
pub use collapse::*;
pub use countdown::Countdown;
pub use document_item::*;
pub use facts::Facts;
pub use items::*;
pub use kbd::{INVERSE, Keycaps, Keys, PLAIN};
pub use label::{Font, Label, Leading, Paint, Scale};
pub use layout::*;
pub use modes::Modes;
pub use sash::{Edge, Edged, Sash, SashAction};
pub use size::*;
pub use tip::Tip;

use masonry::accesskit::Action;
use masonry::core::{AccessEvent, EventCtx, PointerButtonEvent, PointerEvent};

#[derive(Debug)]
pub struct Pressed;

#[derive(Default)]
pub struct Press {
    pub down: bool,
}

impl Press {
    pub fn pointer(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) -> bool {
        self.click(ctx, event).is_some()
    }

    pub fn tap(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.pointer(ctx, event) {
            ctx.submit_action::<Pressed>(Pressed);
        }
    }

    pub fn access(ctx: &mut EventCtx<'_>, event: &AccessEvent) {
        if event.action == Action::Click {
            ctx.submit_action::<Pressed>(Pressed);
        }
    }

    pub fn menu(ctx: &EventCtx<'_>, event: &PointerEvent) -> Option<masonry::kurbo::Point> {
        match event {
            PointerEvent::Down(e) if crate::ui::keymap::pointer::context(e.button) => Some(ctx.to_window(ctx.local_position(e.state.position))),
            _ => None,
        }
    }

    pub fn click<'e>(&mut self, ctx: &mut EventCtx<'_>, event: &'e PointerEvent) -> Option<&'e PointerButtonEvent> {
        match event {
            PointerEvent::Down(e) if crate::ui::keymap::pointer::press(e.button) => {
                self.down = true;
                ctx.capture_pointer();
                ctx.request_paint_only();
                None
            }
            PointerEvent::Up(e) if crate::ui::keymap::pointer::press(e.button) && self.down => {
                self.down = false;
                ctx.request_paint_only();
                ctx.is_hovered().then_some(e)
            }
            PointerEvent::Cancel(_) => {
                self.down = false;
                None
            }
            _ => None,
        }
    }
}
