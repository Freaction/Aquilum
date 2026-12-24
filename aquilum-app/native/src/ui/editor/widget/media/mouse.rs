use masonry::parley::Alignment;

use super::*;
use crate::ui::editor::embed::MediaHit;
use crate::ui::editor::resolve::Request;

impl TextEditor {
    pub(in crate::ui::editor::widget) fn media_press(&mut self, ctx: &mut EventCtx<'_>, point: Point, count: u8, reach: f64) -> bool {
        let under = self.media_under(point, reach);
        if self.media.crop.is_some_and(|(s, _)| under.is_none_or(|(u, _)| u != s)) {
            self.end_crop(false);
            ctx.request_layout();
        }
        let Some((start, hit)) = under else {
            if self.media.selected.take().is_some() {
                ctx.request_render();
            }
            return false;
        };
        let Some(view) = self.media_view(start) else { return false };
        let (line, frame, video, image, path, crop_now) = (view.line.clone(), view.frame, view.video, view.image.clone(), view.path.clone(), view.crop());
        self.media.selected = Some(start);
        match hit {
            MediaHit::Zoom => {
                if let Some(image) = image {
                    self.request(Request::View(image, path));
                }
            }
            MediaHit::Align => {
                let mut line = line;
                line.params.align = match line.params.align {
                    Alignment::Start | Alignment::Left => Alignment::Center,
                    Alignment::End | Alignment::Right => Alignment::Start,
                    _ => Alignment::End,
                };
                self.rewrite(start, &line);
                self.changed(ctx);
            }
            MediaHit::Crop if self.media.crop.is_some() => {
                self.end_crop(true);
                self.changed(ctx);
            }
            MediaHit::Crop => {
                self.media.crop = Some((start, line.params.crop.unwrap_or(FULL)));
                self.doc.uncropped = Some(start);
                ctx.request_layout();
            }
            MediaHit::Source => self.show_source(ctx, start),
            MediaHit::More => {
                if let Some(file) = path {
                    self.request(Request::FileMenu { file, at: ctx.window_transform() * point });
                }
            }
            MediaHit::Grip => {
                let step = if matches!(line.params.align, Alignment::Center) { 2.0 } else { 1.0 };
                self.media.drag = Some((start, Drag::Resize { x0: point.x, w0: frame.width(), step }));
                ctx.capture_pointer();
            }
            MediaHit::Play | MediaHit::Toggle => {
                if let Some(path) = path {
                    let resolver = self.doc.resolver.clone();
                    if self.media.session(start).toggle(&path, || resolver.and_then(|r| r.video_memory(&path)).unwrap_or_default()) {
                        self.videos.add(path);
                        ctx.request_anim_frame();
                    } else {
                        crate::system::open(&path.to_string_lossy());
                    }
                }
            }
            MediaHit::Mute => {
                if let Some(path) = &path {
                    self.media.session(start).mute(path);
                }
            }
            MediaHit::Full => {
                if let Some(video) = path {
                    self.request(Request::Watch { video, editor: ctx.widget_id() });
                }
            }
            MediaHit::Bar => {
                self.media_seek(start, point);
                self.media.drag = Some((start, Drag::Seek));
                ctx.capture_pointer();
                ctx.request_anim_frame();
            }
            MediaHit::Handle(i) => {
                let from = self.media.crop.map_or(crop_now, |(_, c)| c);
                self.media.drag = Some((start, Drag::Crop { handle: Some(i), at: point, from }));
                ctx.capture_pointer();
            }
            MediaHit::CropBox => {
                let from = self.media.crop.map_or(crop_now, |(_, c)| c);
                self.media.drag = Some((start, Drag::Crop { handle: None, at: point, from }));
                ctx.capture_pointer();
            }
            MediaHit::Image => {
                if count >= 2
                    && !video
                    && let Some(image) = image
                {
                    self.request(Request::View(image, path));
                }
            }
            MediaHit::Outside => return false,
        }
        ctx.request_focus();
        ctx.request_render();
        ctx.set_handled();
        true
    }

    fn media_seek(&mut self, start: usize, point: Point) {
        let local = self.embed_local_at(start, point);
        if let Some((path, fraction)) = self.media_view(start).and_then(|view| Some((view.path.clone()?, view.seek_fraction(local)))) {
            self.media.session(start).seek(&path, fraction);
        }
    }

    pub(in crate::ui::editor::widget) fn media_move(&mut self, ctx: &mut EventCtx<'_>, point: Point, reach: f64) -> bool {
        if let Some((start, Drag::Seek)) = self.media.drag {
            self.media_seek(start, point);
            ctx.request_post_paint();
            ctx.request_anim_frame();
            return true;
        }
        if let Some((start, drag)) = self.media.drag {
            let Some(view) = self.media_view(start) else { return false };
            match drag {
                Drag::Resize { x0, w0, step } => {
                    let width = (w0 + (point.x - x0) * step).clamp(view.min_width().min(view.room), view.room).round();
                    if self.doc.resized != Some((start, width)) {
                        self.doc.resized = Some((start, width));
                        ctx.request_layout();
                        ctx.request_render();
                    }
                }
                Drag::Seek => {}
                Drag::Crop { handle, at, from } => {
                    let crop = view.drag_crop(from, handle, point.x - at.x, point.y - at.y);
                    self.media.crop = Some((start, crop));
                    ctx.request_render();
                }
            }
            return true;
        }
        let hover = self.media_under(point, reach);
        if let Some((start, MediaHit::Bar)) = hover {
            self.media.session(start).pointer = Some(point);
            ctx.request_post_paint();
        } else if self.media.session.1.pointer.take().is_some() {
            ctx.request_post_paint();
        }
        if hover != self.media.hover {
            self.media.hover = hover;
            let start = hover.map(|(s, _)| s);
            if start != self.media.bar.as_ref().map(|(s, _)| *s) {
                self.media.bar = start.map(|s| (s, crate::ui::widgets::Intro::new(crate::ui::widgets::FAST)));
                ctx.request_anim_frame();
            }
            ctx.request_render();
        }
        false
    }

    pub(in crate::ui::editor::widget) fn media_cursor(&self, point: Point, reach: f64) -> Option<CursorIcon> {
        let held = self.media.drag.map(|(_, drag)| match drag {
            Drag::Resize { .. } => MediaHit::Grip,
            Drag::Crop { handle, .. } => handle.map_or(MediaHit::CropBox, MediaHit::Handle),
            Drag::Seek => MediaHit::Bar,
        });
        Some(match held.or_else(|| self.media_under(point, reach).map(|(_, hit)| hit))? {
            MediaHit::Grip | MediaHit::Handle(0 | 4) => CursorIcon::NwseResize,
            MediaHit::Handle(2 | 6) => CursorIcon::NeswResize,
            MediaHit::Handle(1 | 5) => CursorIcon::NsResize,
            MediaHit::Handle(_) => CursorIcon::EwResize,
            MediaHit::Bar => CursorIcon::Grab,
            MediaHit::Zoom | MediaHit::Align | MediaHit::Crop | MediaHit::Source | MediaHit::More | MediaHit::Play | MediaHit::Toggle | MediaHit::Mute | MediaHit::Full => CursorIcon::Pointer,
            MediaHit::CropBox => CursorIcon::Move,
            MediaHit::Image | MediaHit::Outside => CursorIcon::Default,
        })
    }

    pub(in crate::ui::editor::widget) fn media_release(&mut self, ctx: &mut EventCtx<'_>) {
        let Some((start, drag)) = self.media.drag.take() else { return };
        if drag == Drag::Seek {
            self.media.session(start).release();
            ctx.request_post_paint();
            ctx.request_anim_frame();
        }
        if let (Drag::Resize { .. }, Some((_, width))) = (drag, self.doc.resized.take())
            && let Some(mut line) = self.media_view(start).map(|v| v.line.clone())
        {
            line.params.resize(width);
            self.rewrite(start, &line);
            self.changed(ctx);
        }
    }
}
