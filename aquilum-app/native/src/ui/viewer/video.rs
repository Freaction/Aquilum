use std::path::PathBuf;

use masonry::core::{EventCtx, PaintCtx, PointerEvent};
use masonry::imaging::Painter;
use masonry::kurbo::Point;

use super::picture::{draw, fit};
use super::{Request, Shown, Viewer, ViewerAction};
use crate::ui::keymap::gesture::VIDEO_STEP;
use crate::ui::keymap::{Command, pointer};
use crate::ui::player::{Control, Controls};
use crate::video::{self, State};

impl Viewer {
    fn path(&self) -> Option<&PathBuf> {
        match &self.shown {
            Shown::Video { path, .. } => Some(path),
            Shown::Image { .. } => None,
        }
    }

    fn state(&self) -> Option<State> {
        self.path().and_then(|path| video::state(path))
    }

    #[cfg(test)]
    pub fn full_button(&self) -> masonry::kurbo::Rect {
        self.controls().place(Control::Full)
    }

    pub(super) fn controls(&self) -> Controls {
        Controls { frame: self.size.to_rect(), radius: 0.0, full: !self.tab }
    }

    pub(super) fn controls_shown(&self) -> bool {
        self.path().is_some() && self.session.shown(self.state().is_some_and(|state| state.playing))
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
        let Shown::Video { path, .. } = &self.shown else { return };
        let fresh = video::state(path).is_none();
        if (self.tab || !fresh) && self.session.toggle(path, video::Memory::default) && fresh {
            self.owned.add(path.clone());
        }
    }

    fn full(&self, ctx: &EventCtx<'_>) -> ViewerAction {
        match self.path().filter(|_| self.tab) {
            Some(video) => ViewerAction::Full(Request::Watch { video: video.clone(), editor: ctx.widget_id() }),
            None => ViewerAction::Closed,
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
            Some(Control::Full) => ctx.submit_action::<ViewerAction>(self.full(ctx)),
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
        let Some(path) = self.path() else { return };
        let state = self.state().unwrap_or_default();
        if let Some(image) = state.frame.as_ref().or(self.picture.as_ref()) {
            let place = fit((image.image.width, image.image.height), self.size.to_rect(), f64::INFINITY);
            crate::ui::player::fit(ctx, path, place.size());
            draw(ctx, painter, image, place);
        }
        self.controls().paint(ctx, painter, &state, &self.session, self.session.shown(state.playing));
    }
}
