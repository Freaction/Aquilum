mod detector;
mod scale;
mod sweep;
#[cfg(test)]
mod sweep_tests;
#[cfg(test)]
mod tests;

use masonry::core::pointer::PointerButtons;
use masonry::kurbo::{Point, Vec2};
use winit::dpi::PhysicalPosition;
use winit::event::FingerId;

use super::*;
use crate::ui::keymap::{Gesture, pointer};

pub(super) use detector::Touch;

fn point(position: PhysicalPosition<f64>) -> Point {
    Point::new(position.x, position.y)
}

fn stamp() -> Instant {
    #[cfg(target_os = "android")]
    if let Some(at) = winit::platform::android::input_time() {
        return at;
    }
    Instant::now()
}

impl Host {
    pub(super) fn touch_button(&mut self, finger: FingerId, state: ElementState, position: PhysicalPosition<f64>) {
        let now = Instant::now();
        self.touch_due(now);
        let (at, held) = (point(position), self.touch.held());
        if state == ElementState::Pressed {
            crate::ui::scroll::touched();
            let dp = self.window().scale_factor();
            self.touch.down(finger.into_raw(), at, stamp(), dp);
            if held {
                self.pointer_event(PointerEvent::Cancel(TOUCH));
            } else if self.touch.pressed() {
                self.finish_word();
                if !self.grab(at, at, pointer::thumb, 1) {
                    self.pointer_event(PointerEvent::Leave(TOUCH));
                }
            }
        } else if let Some((at, count)) = self.touch.up(finger.into_raw(), at, stamp()) {
            self.touch_click(at, PointerButton::Primary, count);
        } else if held && !self.touch.held() {
            self.touch_button_event(at, PointerButton::Primary, 1, false);
            self.pointer_event(PointerEvent::Leave(TOUCH));
        }
    }

    pub(super) fn touch_moved(&mut self, finger: FingerId, position: PhysicalPosition<f64>) {
        let now = Instant::now();
        self.touch_due(now);
        self.touch.moved(finger.into_raw(), point(position), stamp());
        if let Some(at) = self.touch.carries(point(position)) {
            self.touch_move(at, PointerButton::Primary.into());
        }
        if let Some((at, delta)) = self.touch.asks() {
            let taken = self.grab_sash(at, point(position)) || self.touch_scroll(at, delta);
            self.touch.answer(taken);
        }
        if let Some(right) = self.touch.swiped() {
            self.run_gesture(if right { Gesture::SwipeRight } else { Gesture::SwipeLeft }, point(position));
        }
    }

    pub(super) fn touch_left(&mut self, finger: FingerId) {
        if self.touch.held() {
            self.pointer_event(PointerEvent::Cancel(TOUCH));
        }
        self.touch.cancel(finger.into_raw());
    }

    pub(super) fn touch_due(&mut self, now: Instant) {
        if let Some(at) = self.touch.settle(now) {
            self.grab(at, at, pointer::drags, 1);
        }
        let Some(at) = self.touch.long_press(now) else { return };
        if self.root.as_ref().is_some_and(|root| pointer::selects(root.cursor_icon())) {
            self.touch.hold(Vec2::ZERO);
            self.touch_button_event(at, PointerButton::Primary, 2, true);
        } else if !self.grab(at, at, pointer::holds, 0) {
            self.run_gesture(Gesture::LongPress, at);
        }
    }

    pub(super) fn touch_frame(&mut self, event_loop: &dyn ActiveEventLoop, vblank: Instant) {
        let frame = self.touch.frame(vblank);
        if let Some((at, delta)) = frame.scroll {
            self.touch_scroll(at, delta);
        }
        if let Some((at, delta)) = frame.pinch {
            let state = self.touch_state(at);
            self.pinch_at(TOUCH, state, delta);
        }
        if frame.scroll.is_some() || frame.pinch.is_some() {
            self.pointer_event(PointerEvent::Leave(TOUCH));
            self.handle_signals(event_loop);
        }
    }

    fn touch_scroll(&mut self, at: Point, delta: Vec2) -> bool {
        let state = self.touch_state(at);
        let delta = ScrollDelta::PixelDelta(PhysicalPosition::new(delta.x, delta.y));
        self.pointer_event(PointerEvent::Scroll(PointerScrollEvent { pointer: TOUCH, delta, state }))
    }

    pub(super) fn touch_click(&mut self, at: Point, button: PointerButton, count: u8) {
        self.touch_move(at, PointerButtons::new());
        #[cfg(target_os = "android")]
        let text = button == PointerButton::Primary && self.root.as_ref().is_some_and(|root| pointer::selects(root.cursor_icon()));
        self.touch_button_event(at, button, count, true);
        self.touch_button_event(at, button, count, false);
        self.pointer_event(PointerEvent::Leave(TOUCH));
        #[cfg(target_os = "android")]
        if text {
            self.show_keyboard();
        }
    }

    fn grab_sash(&mut self, down: Point, finger: Point) -> bool {
        let scale = self.scale();
        let sash = self.root.as_ref().and_then(|root| self.app.sash_near(root, down, scale));
        sash.is_some_and(|sash| self.grab(sash, finger, pointer::drags, 1))
    }

    fn grab(&mut self, at: Point, finger: Point, takes: fn(masonry::core::CursorIcon) -> bool, count: u8) -> bool {
        self.touch_move(at, PointerButtons::new());
        let grabbed = self.root.as_ref().is_some_and(|root| takes(root.cursor_icon()));
        if grabbed {
            self.touch.hold(at - finger);
            self.touch_button_event(at, PointerButton::Primary, count, true);
        }
        grabbed
    }

    fn touch_move(&mut self, at: Point, buttons: PointerButtons) {
        let current = PointerState { buttons, ..self.touch_state(at) };
        self.pointer_event(PointerEvent::Move(PointerUpdate { pointer: TOUCH, current, coalesced: vec![], predicted: vec![] }));
    }

    fn touch_button_event(&mut self, at: Point, button: PointerButton, count: u8, down: bool) {
        let state = PointerState { count, ..self.touch_state(at) };
        let event = |state| PointerButtonEvent { pointer: TOUCH, button: Some(button), state };
        self.pointer_event(if down {
            PointerEvent::Down(event(PointerState { buttons: button.into(), ..state }))
        } else {
            PointerEvent::Up(event(state))
        });
    }

    fn touch_state(&mut self, at: Point) -> PointerState {
        PointerState { position: PhysicalPosition::new(at.x, at.y), buttons: PointerButtons::new(), ..self.pointer_state() }
    }
}
