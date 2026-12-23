mod picture;
mod video;

pub use picture::CONTROLS;

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, CursorIcon, EventCtx, Layer, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, TextEvent, Update,
    UpdateCtx, Widget, WidgetId,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Size, Vec2};
use masonry::layout::{LenReq, Length};
use masonry::peniko::ImageBrush;

use super::editor::resolve::Request;
use super::keymap::{self, Command, Scope};
use super::player::{Control, Session};
use super::scroll::{Drag, Viewport};
use super::theme;
use super::widgets::{ControlBar, Intro, NORMAL};
use crate::images::MediaKind;

#[derive(Debug)]
pub enum ViewerAction {
    Closed,
    Full(Request),
}

enum Shown {
    Image { file: Option<PathBuf>, natural: (u32, u32) },
    Video { path: PathBuf, owner: Option<WidgetId> },
}

pub struct Viewer {
    shown: Shown,
    picture: Option<ImageBrush>,
    coming: Option<Receiver<ImageBrush>>,
    asked: u32,
    zoom: f64,
    shift: Vec2,
    drag: Drag,
    bar: ControlBar,
    viewport: Viewport,
    tab: bool,
    owned: crate::video::Owned,
    size: Size,
    intro: Intro,
    session: Session,
    seen: u64,
    layer: crate::render::fade::LayerId,
}

impl Viewer {
    pub fn image(preview: ImageBrush, file: Option<PathBuf>) -> NewWidget<Self> {
        Self::still(Some(preview), file, false)
    }

    pub fn video(path: PathBuf, owner: WidgetId) -> NewWidget<Self> {
        let poster = crate::images::cached(&path, None).map(|picture| picture.image);
        Self::open(Shown::Video { path, owner: Some(owner) }, poster, None, false)
    }

    pub fn tab(path: PathBuf) -> (NewWidget<Self>, Vec<WidgetId>) {
        let view = match crate::images::file_kind(&path) {
            Some(MediaKind::Video) => Self::open(Shown::Video { path: path.clone(), owner: None }, None, Some(picture::load(path, None)), true),
            _ => Self::still(crate::images::cached(&path, None).map(|picture| picture.image), Some(path), true),
        };
        let controls = view.widget.bar.ids();
        (view, controls)
    }

    fn open(shown: Shown, picture: Option<ImageBrush>, coming: Option<Receiver<ImageBrush>>, tab: bool) -> NewWidget<Self> {
        let bar = if tab && matches!(shown, Shown::Image { .. }) { picture::controls() } else { ControlBar::default() };
        let mut intro = Intro::new(NORMAL);
        if tab {
            intro.finish();
        }
        NewWidget::new(Viewer { shown, picture, coming, asked: 0, zoom: 1.0, shift: Vec2::ZERO, drag: Default::default(), bar, viewport: Default::default(), tab, owned: Default::default(), size: Size::ZERO, intro, session: Session::default(), seen: 0, layer: Default::default() })
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        if let Shown::Video { path, owner } = &self.shown {
            crate::video::fit(path, None);
            if let Some(owner) = owner {
                crate::ui::timer::wake(*owner, Instant::now());
            }
        }
    }
}

impl Widget for Viewer {
    type Action = ViewerAction;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        match self.shown {
            Shown::Image { .. } => self.picture_pointer(ctx, event),
            Shown::Video { .. } => self.video_pointer(ctx, event),
        }
    }

    fn on_text_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &TextEvent) {
        match keymap::pressed(&[Scope::Viewer], event) {
            Some(Command::Close) if !self.tab => ctx.submit_action::<ViewerAction>(ViewerAction::Closed),
            Some(Command::Close) | None => return,
            Some(command) => self.video_key(ctx, command),
        }
        ctx.set_handled();
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, interval: u64) {
        let mut more = self.intro.advance(interval);
        ctx.set_opacity(self.intro.value() as f32);
        if !self.tab {
            self.layer.covers(ctx.widget_id().to_raw(), !more);
        }
        more |= self.receive(ctx);
        if let Shown::Video { path, .. } = &self.shown {
            let busy = crate::video::tick(std::slice::from_ref(path)).1;
            let serial = crate::video::state(path).map_or(0, |state| state.serial);
            let (repaint, animating, due) = self.session.tick();
            more |= busy || animating;
            if let Some(at) = due {
                crate::ui::timer::wake(ctx.widget_id(), at);
            }
            if repaint || std::mem::replace(&mut self.seen, serial) != serial {
                ctx.request_render();
            }
        }
        if more {
            ctx.request_anim_frame();
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if matches!(event, Update::WidgetAdded) {
            ctx.set_opacity(self.intro.value() as f32);
            ctx.request_anim_frame();
            if matches!(self.shown, Shown::Video { .. }) {
                self.session.stir();
            }
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        self.bar.register(ctx);
    }

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        ctx.context_size().length(axis).unwrap_or(Length::ZERO)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.size = size;
        self.bar.arrange(ctx, size.to_rect());
        self.settle();
        self.sharpen(ctx.scale_factor(), ctx.widget_id());
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let tm = theme::current();
        painter.fill(self.size.to_rect(), if self.tab { tm.editor_bg } else { tm.viewer_bg }).draw();
        match &self.shown {
            Shown::Image { .. } => self.paint_picture(ctx, painter),
            Shown::Video { .. } => self.paint_video(ctx, painter),
        }
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, pos: Point) -> CursorIcon {
        match self.controls().hit(pos).filter(|_| self.controls_shown()) {
            Some(Control::Track) => CursorIcon::Grab,
            Some(_) => CursorIcon::Pointer,
            None => CursorIcon::Default,
        }
    }

    fn accessibility_role(&self) -> Role {
        match (self.tab, &self.shown) {
            (false, _) => Role::Dialog,
            (true, Shown::Image { .. }) => Role::Image,
            (true, Shown::Video { .. }) => Role::Video,
        }
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        if !self.tab {
            node.set_modal();
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&self.bar.ids())
    }

    fn as_layer(&mut self) -> Option<&mut dyn Layer> {
        if self.tab { None } else { Some(self) }
    }
}

impl Layer for Viewer {
    fn capture_pointer_event(&mut self, _ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, _event: &PointerEvent) {}
}
