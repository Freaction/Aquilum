mod video;

use std::path::PathBuf;
use std::time::Instant;

use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, CursorIcon, EventCtx, Layer, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, TextEvent, Update,
    UpdateCtx, Widget, WidgetId,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Point, Rect, Size};
use masonry::layout::{LenReq, Length};
use masonry::peniko::ImageBrush;

use super::keymap::{self, Command, Scope};
use super::player::{Control, Session};
use super::theme;
use super::widgets::{Intro, NORMAL};

#[derive(Debug)]
pub struct ViewerClosed;

enum Shown {
    Image(ImageBrush),
    Video { path: PathBuf, owner: WidgetId },
}

pub struct Viewer {
    shown: Shown,
    size: Size,
    intro: Intro,
    session: Session,
    seen: u64,
    layer: crate::render::fade::LayerId,
}

impl Viewer {
    pub fn image(image: ImageBrush) -> NewWidget<Self> {
        Self::open(Shown::Image(image))
    }

    pub fn video(path: PathBuf, owner: WidgetId) -> NewWidget<Self> {
        Self::open(Shown::Video { path, owner })
    }

    fn open(shown: Shown) -> NewWidget<Self> {
        NewWidget::new(Viewer { shown, size: Size::ZERO, intro: Intro::new(NORMAL), session: Session::default(), seen: 0, layer: Default::default() })
    }
}

fn fit(image: &ImageBrush, room: Rect, most: f64) -> Rect {
    let (width, height) = (f64::from(image.image.width), f64::from(image.image.height));
    let k = (room.width() / width).min(room.height() / height).min(most);
    Rect::from_center_size(room.center(), (width * k, height * k))
}

fn draw(ctx: &PaintCtx<'_>, painter: &mut Painter<'_>, image: &ImageBrush, place: Rect) {
    let scale = ctx.scale_factor();
    let snap = |v: f64| (v * scale).round() / scale;
    let k = place.width() / f64::from(image.image.width);
    let k = if (k * scale - 1.0).abs() < 0.01 { 1.0 / scale } else { k };
    painter.draw_image(image, Affine::translate((snap(place.x0), snap(place.y0))) * Affine::scale(k));
}

impl Drop for Viewer {
    fn drop(&mut self) {
        if let Shown::Video { path, owner } = &self.shown {
            crate::video::fit(path, None);
            crate::ui::timer::wake(*owner, Instant::now());
        }
    }
}

impl Widget for Viewer {
    type Action = ViewerClosed;

    fn on_pointer_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &PointerEvent) {
        match self.shown {
            Shown::Image(_) if matches!(event, PointerEvent::Down(_)) => ctx.submit_action::<ViewerClosed>(ViewerClosed),
            Shown::Image(_) => {}
            Shown::Video { .. } => self.video_pointer(ctx, event),
        }
    }

    fn on_text_event(&mut self, ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, event: &TextEvent) {
        match keymap::pressed(&[Scope::Viewer], event) {
            Some(Command::Close) => ctx.submit_action::<ViewerClosed>(ViewerClosed),
            Some(command) => self.video_key(ctx, command),
            None => return,
        }
        ctx.set_handled();
    }

    fn on_anim_frame(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, interval: u64) {
        let mut more = self.intro.advance(interval);
        ctx.set_opacity(self.intro.value() as f32);
        self.layer.covers(ctx.widget_id().to_raw(), !more);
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
            ctx.set_opacity(0.0);
            ctx.request_anim_frame();
            if matches!(self.shown, Shown::Video { .. }) {
                self.session.stir();
            }
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        ctx.context_size().length(axis).unwrap_or(Length::ZERO)
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.size = size;
    }

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let room = self.size.to_rect();
        painter.fill(room, theme::current().viewer_bg).draw();
        match &self.shown {
            Shown::Image(image) => draw(ctx, painter, image, fit(image, room, 1.0)),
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
        Role::Dialog
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_modal();
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn as_layer(&mut self) -> Option<&mut dyn Layer> {
        Some(self)
    }
}

impl Layer for Viewer {
    fn capture_pointer_event(&mut self, _ctx: &mut EventCtx<'_>, _props: &mut PropertiesMut<'_>, _event: &PointerEvent) {}
}
