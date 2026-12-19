use masonry::core::{EventCtx, PointerEvent, PointerGesture, PointerScrollEvent};
use masonry::kurbo::{Point, Vec2};

use crate::ui::keymap::{gesture, pointer};

pub enum Motion {
    Zoom(f64, Point),
    Pan(Vec2),
}

#[derive(Default)]
pub struct Drag(Option<Point>);

impl Drag {
    pub fn motion(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent, page: f64, wide: bool, free: impl Fn(Point) -> bool) -> Option<Motion> {
        let motion = match event {
            PointerEvent::Gesture(event) => {
                let PointerGesture::Pinch(delta) = event.gesture else { return None };
                let at = Some(ctx.local_position(event.state.position)).filter(|p| free(*p))?;
                self.0 = None;
                Motion::Zoom((1.0 + f64::from(delta)).max(0.01), at)
            }
            PointerEvent::Scroll(PointerScrollEvent { delta, state, .. }) => {
                let at = Some(ctx.local_position(state.position)).filter(|p| free(*p))?;
                let delta = super::pixels(delta, ctx.scale_factor(), page);
                if pointer::zoom(state.modifiers) {
                    Motion::Zoom((delta.y * gesture::PINCH_ZOOM).exp(), at)
                } else if delta.y == 0.0 && !wide {
                    return None;
                } else {
                    self.0 = None;
                    Motion::Pan(delta)
                }
            }
            PointerEvent::Down(down) if pointer::press(down.button) => {
                self.0 = Some(ctx.local_position(down.state.position)).filter(|p| free(*p));
                if self.0.is_some() {
                    ctx.capture_pointer();
                    ctx.set_handled();
                }
                return None;
            }
            PointerEvent::Move(update) => {
                let last = self.0?;
                let at = ctx.local_position(update.current.position);
                self.0 = Some(at);
                Motion::Pan(at - last)
            }
            PointerEvent::Up(_) | PointerEvent::Cancel(_) => {
                self.0 = None;
                return None;
            }
            _ => return None,
        };
        ctx.set_handled();
        Some(motion)
    }
}
