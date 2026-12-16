use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerEvent, PointerScrollEvent, PointerType, ScrollDelta, PropertiesMut, PropertiesRef,
    QueryCtx, RegisterCtx, TextEvent, Update, UpdateCtx, Widget, WidgetId, WidgetMut, WidgetPod, render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Line as Segment, Point, Rect, RoundedRect, Size, Stroke, Vec2};
use masonry::layout::{LayoutSize, LenDef, LenReq, Length, SizeDef};

use super::icons;
use super::menu::box_shadow;
use super::text::{Line, Style};
use super::theme;
use super::tokens::{number, size};
use super::keymap::{self, Command, Scope};
use super::widgets::{ControlBar, ControlSize, IconButton, TextButton, Variant};
use crate::i18n::t;
use crate::reader::page::{Item, Settings};
use crate::reader::session::{Session, Spot};

mod arrange;
mod content;
mod pdf;
use content::Content;
mod input;
mod motion;
mod paint;
mod view;
mod widget;

const TOOLBAR_WIDTH: f64 = 576.0;
const MARK_SCALE: f64 = 0.6;
const RESIZE_SETTLE: std::time::Duration = std::time::Duration::from_millis(120);

#[derive(Debug)]
pub enum ReaderAction {
    Moved { cfi: String, fraction: f64 },
    QuoteRef(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Prev,
    Next,
}

pub struct ReaderView {
    session: Content,
    settings: Settings,
    pdf_drag: super::scroll::Drag,
    pdf_bar: ControlBar,
    pdf_viewport: super::scroll::Viewport,
    total: u32,
    fraction: f64,
    report: bool,
    wheel: f64,
    swipe: Option<(std::time::Instant, bool, (Point, u32))>,
    room: Rect,
    pages_line: Line,
    area: Size,
    laid: Size,
    resized: Option<std::time::Instant>,
    body: Rect,
    hover: Option<Option<Side>>,
    zones: [crate::ui::widgets::Tween; 2],
    selection: Option<(Spot, Spot)>,
    selecting: bool,
    quotes: Vec<(String, String)>,
    marks: Option<(usize, Vec<(Spot, Spot, String, String)>)>,
    active: Option<String>,
    hovered: Option<usize>,
    quote_rects: Vec<(String, Vec<Rect>)>,
    labels: Vec<(Rect, String)>,
    quote_button: Option<WidgetPod<TextButton>>,
    toolbar: Rect,
    preview: Rect,
    preview_line: Line,
    mark_lines: Vec<Line>,
}

pub struct ReaderIds {
    pub quote: Option<WidgetId>,
    pub pdf: Vec<WidgetId>,
}

impl ReaderIds {
    pub fn contains(&self, id: WidgetId) -> bool {
        self.quote == Some(id) || self.pdf.contains(&id)
    }
}
