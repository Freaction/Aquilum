mod slider;
mod switch;
mod segmented;
mod buttons;
mod grip;
mod input;
mod picker;

pub use slider::*;
pub use switch::*;
pub use segmented::*;
pub use buttons::*;
pub use input::*;
pub use picker::{ColorPicker, Picked};

use masonry::accesskit::{Action, Node, Role, Toggled};
use masonry::core::{
    AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx,
    PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, Update, UpdateCtx, Widget,
    WidgetMut, WidgetPod, render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Circle, Point, Rect, RoundedRect, Size, Stroke};
use masonry::layout::{LenReq, Length};

use crate::ui::icons;
use crate::ui::menu::box_shadow;
use crate::ui::tokens::{Shadow, number, size};
use crate::ui::motion::EASE_DEFAULT;
use crate::ui::widgets::{ControlSize, MaxContent, Press, bezier, fit_height};
use crate::ui::{motion, text, theme};

#[derive(Clone, Debug, PartialEq)]
pub enum Changed {
    Bool(bool),
    Choice(usize),
    OpenMenu(Rect),
    OpenColor(Rect),
    Value(f64),
}

pub(super) fn ring(painter: &mut Painter<'_>, shape: RoundedRect, color: masonry::peniko::Color) {
    let outer = RoundedRect::from_rect(shape.rect().inflate(0.5, 0.5), shape.radii().top_left + 0.5);
    painter.stroke(&outer, &Stroke::new(1.0), color).draw();
}
