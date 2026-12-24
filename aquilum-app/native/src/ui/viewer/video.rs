use std::path::PathBuf;

use masonry::core::{EventCtx, PaintCtx, PointerEvent, UpdateCtx};
use masonry::imaging::Painter;
use masonry::kurbo::Point;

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

    pub(super) fn state(&self) -> Option<State> {
        self.path().and_then(|path| video::state(path))
    }

    #[cfg(test)]
    pub fn full_button(&self) -> masonry::kurbo::Rect {
        self.controls().place(Control::Full)
    }

    pub fn controls(&self) -> Controls {
        Controls { frame: self.size.to_rect(), radius: 0.0, full: !self.tab }
    }

    pub(super) fn controls_shown(&self) -> bool {
        self.path().is_some() && self.session.shown(self.state().is_some_and(|state| state.playing))
    }

    pub(super) fn play(&mut self, ctx: &mut UpdateCtx<'_>) -> bool {
        let Some(path) = self.path() else { return false };
        let busy = video::tick(std::slice::from_ref(path)).1;
        let look = self.state().map(|state| self.controls().look(&state, &self.session, self.controls_shown(), ctx.scale_factor())).unwrap_or_default();
        let (repaint, animating, due) = self.session.tick(look);
        if let Some(at) = due {
            crate::ui::timer::wake(ctx.widget_id(), at);
        }
        if repaint {
            ctx.request_render();
        }
        busy || animating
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

    pub(super) fn toggle(&mut self) {
        if let Shown::Video { path, .. } = &self.shown {
            self.session.toggle(path, video::Memory::default);
        }
    }

    pub(super) fn prepare(&mut self) {
        if let Shown::Video { path, .. } = &self.shown
            && self.tab
            && !self.owned.has(path)
        {
            self.owned.add(path.clone());
            video::open(path, video::Memory::default);
        }
    }

    fn full(&self, ctx: &EventCtx<'_>) -> ViewerAction {
        match self.path().filter(|_| self.tab) {
            Some(video) => ViewerAction::Full(Request::Watch { video: video.clone(), editor: ctx.widget_id() }),
            None => ViewerAction::Closed,
        }
    }

    fn press(&mut self, ctx: &mut EventCtx<'_>, p: Point) -> bool {
        let control = self.controls().hit(p).filter(|_| self.controls_shown());
        self.stir(ctx);
        match control {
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
            Some(Control::Toggle) => self.toggle(),
            None => return false,
        }
        true
    }

    pub(super) fn video_pointer(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) -> bool {
        match event {
            PointerEvent::Down(down) if pointer::press(down.button) => return self.press(ctx, ctx.local_position(down.state.position)),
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
        false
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
        if let Some(place) = self.placed() {
            crate::ui::player::fit(ctx, path, place.size() / self.zoom);
        }
        self.paint_frame(ctx, painter);
        self.controls().paint(ctx, painter, &state, &self.session, self.session.shown(state.playing));
    }
}
