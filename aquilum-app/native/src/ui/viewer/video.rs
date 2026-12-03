use std::path::PathBuf;

use masonry::core::{EventCtx, PaintCtx, PointerEvent};
use masonry::imaging::Painter;
use masonry::kurbo::Point;

use super::{Shown, Viewer, ViewerClosed, draw, fit};
use crate::ui::keymap::gesture::VIDEO_STEP;
use crate::ui::keymap::{Command, pointer};
use crate::ui::player::{Control, Controls};
use crate::video::{self, State};

impl Viewer {
    fn path(&self) -> Option<&PathBuf> {
        match &self.shown {
            Shown::Video { path, .. } => Some(path),
            Shown::Image(_) => None,
        }
    }

    fn state(&self) -> Option<State> {
        self.path().and_then(|path| video::state(path))
    }

    pub(super) fn controls(&self) -> Controls {
        Controls { frame: self.size.to_rect(), radius: 0.0, full: true }
    }

    pub(super) fn controls_shown(&self) -> bool {
        self.state().is_some_and(|state| self.session.shown(state.playing))
    }

    fn stir(&mut self, ctx: &mut EventCtx<'_>) {
        self.session.stir();
        ctx.request_render();
        ctx.request_anim_frame();
    }

    fn seek(&mut self, fraction: f64) {
        if let Shown::Video { path, .. } = &self.shown {
            self.session.seek(path, fraction);
        }
    }

    fn toggle(&mut self) {
        if let Shown::Video { path, .. } = &self.shown
            && video::state(path).is_some()
        {
            self.session.toggle(path, video::Memory::default);
        }
    }

    fn press(&mut self, ctx: &mut EventCtx<'_>, p: Point) {
        let shown = self.controls_shown();
        self.stir(ctx);
        if !shown {
            return;
        }
        match self.controls().hit(p) {
            Some(Control::Track) => {
                self.seek(self.controls().fraction(p));
                ctx.capture_pointer();
            }
            Some(Control::Mute) => {
                if let Shown::Video { path, .. } = &self.shown {
                    self.session.mute(path);
                }
            }
            Some(Control::Full) => ctx.submit_action::<ViewerClosed>(ViewerClosed),
            Some(Control::Toggle) | None => self.toggle(),
        }
    }

    pub(super) fn video_pointer(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        match event {
            PointerEvent::Down(down) if pointer::press(down.button) => self.press(ctx, ctx.local_position(down.state.position)),
            PointerEvent::Move(update) => {
                let p = ctx.local_position(update.current.position);
                self.session.pointer = Some(p);
                if self.session.scrubbed().is_some() {
                    self.seek(self.controls().fraction(p));
                }
                self.stir(ctx);
            }
            PointerEvent::Up(_) | PointerEvent::Cancel(_) => {
                self.session.release();
                self.stir(ctx);
            }
            PointerEvent::Leave(_) => {
                self.session.pointer = None;
                ctx.request_render();
            }
            _ => {}
        }
    }

    pub(super) fn video_key(&mut self, ctx: &mut EventCtx<'_>, command: Command) {
        let known = self.state().filter(|state| state.duration > 0.0);
        match (command, known) {
            (Command::PlayPause, _) => self.toggle(),
            (Command::Increase, Some(state)) => self.seek((state.position + VIDEO_STEP) / state.duration),
            (Command::Decrease, Some(state)) => self.seek((state.position - VIDEO_STEP) / state.duration),
            _ => return,
        }
        self.session.release();
        self.stir(ctx);
    }

    pub(super) fn paint_video(&self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>) {
        let Some(state) = self.state() else { return };
        let room = self.size.to_rect();
        if let (Some(image), Some(path)) = (&state.frame, self.path()) {
            let place = fit(image, room, f64::INFINITY);
            crate::ui::player::fit(ctx, path, place.size());
            draw(ctx, painter, image, place);
        }
        self.controls().paint(ctx, painter, &state, &self.session, self.session.shown(state.playing));
    }
}
