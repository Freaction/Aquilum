use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, BrushIndex, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, render_text,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Point, Rect, RoundedRect, Size, Stroke};
use masonry::layout::{LenReq, Length};
use masonry::parley::{FontContext, LayoutContext};

use super::Paint;
use crate::system::DESKTOP;
use crate::ui::icons::{self, Icon};
use crate::ui::keymap::{self, Command, Scope};
use crate::ui::tokens::{number, size};
use crate::ui::{text, theme};

const ICON_STROKE: f64 = 2.2;
const GAP: f64 = size::SPACE_3;
const PADDING: f64 = 5.0;
const ICON: f64 = size::FONT_SIZE_12;
const ICON_PADDING: f64 = size::SPACE_3;
pub const HEIGHT: f64 = size::KEYCAP_LINE_HEIGHT + size::BORDER_1 * 2.0;

const OUTLINE: f32 = 0.3;
pub const PLAIN: Paint = |t| t.text_tertiary;
pub const INVERSE: Paint = |t| t.tooltip_hint;

fn icon(key: &str) -> Option<Icon> {
    Some(match key {
        "↵" => icons::CORNER_DOWN_LEFT,
        "↑" => icons::ARROW_UP,
        "↓" => icons::ARROW_DOWN,
        "←" => icons::ARROW_LEFT,
        "→" => icons::ARROW_RIGHT,
        "⌘" => icons::COMMAND,
        "⌥" => icons::OPTION,
        "Shift" => icons::ARROW_BIG_UP,
        "Backspace" => icons::BACKSPACE,
        _ => return None,
    })
}

enum Cap {
    Key(String, Option<Icon>),
    Or,
}

#[derive(Default)]
pub struct Keycaps(Vec<(Cap, text::Line)>);

impl Keycaps {
    pub fn of(scope: Scope, command: Command) -> Self {
        let label = if DESKTOP { keymap::label(scope, command) } else { String::new() };
        Self::new(label.split(" / ").next().unwrap_or_default())
    }

    pub fn new(label: &str) -> Self {
        let mut caps = Vec::new();
        for (at, chord) in label.split(" / ").enumerate() {
            if at > 0 {
                caps.push(Cap::Or);
            }
            caps.extend(chord.split(" + ").flat_map(str::split_whitespace).map(|key| Cap::Key(key.to_owned(), icon(key))));
        }
        Keycaps(caps.into_iter().map(|cap| (cap, text::Line::default())).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn style() -> text::Style {
        text::Style { size: size::KEYCAP_FONT_SIZE as f32, weight: number::FONT_WEIGHT_UI_MEDIUM as f32, line_height: size::KEYCAP_LINE_HEIGHT }
    }

    fn said(cap: &Cap) -> &str {
        match cap {
            Cap::Key(key, _) => key,
            Cap::Or => "/",
        }
    }

    fn spoken(&self) -> String {
        self.0.iter().map(|(cap, _)| Self::said(cap)).collect::<Vec<_>>().join(" ")
    }

    pub fn clear(&mut self) {
        self.0.iter_mut().for_each(|(_, line)| line.clear());
    }

    pub fn width(&mut self, fcx: &mut FontContext, lcx: &mut LayoutContext<BrushIndex>) -> f64 {
        let caps: f64 = self.0.iter_mut().map(|(cap, line)| match cap {
            Cap::Key(_, Some(_)) => ICON + ICON_PADDING * 2.0,
            Cap::Key(key, None) => line.width(fcx, lcx, key, Self::style()).ceil() + PADDING * 2.0,
            Cap::Or => line.width(fcx, lcx, "/", Self::style()).ceil(),
        }).sum();
        caps + GAP * self.0.len().saturating_sub(1) as f64
    }

    pub fn paint(&mut self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>, mut x: f64, middle: f64, ink: Paint) {
        let ink = ink(&theme::current());
        let edge = ink.multiply_alpha(OUTLINE);
        let top = middle - HEIGHT / 2.0;
        for (cap, line) in &mut self.0 {
            let width = match cap {
                Cap::Key(_, Some(icon)) => {
                    icon.draw(painter, Point::new(x + ICON_PADDING, middle - ICON / 2.0), ICON, ICON_STROKE, ink);
                    ICON + ICON_PADDING * 2.0
                }
                _ => {
                    let padding = if matches!(cap, Cap::Or) { 0.0 } else { PADDING };
                    let layout = line.layout(ctx, Self::said(cap), f64::INFINITY, Self::style());
                    render_text(painter, Affine::translate((x + padding, top + size::BORDER_1)), layout, &[ink.into()], true);
                    f64::from(layout.width()).ceil() + padding * 2.0
                }
            };
            if !matches!(cap, Cap::Or) {
                let outline = Rect::new(x, top, x + width, top + HEIGHT).inset(-size::BORDER_1 / 2.0);
                painter.stroke(&RoundedRect::from_rect(outline, size::RADIUS_MD - size::BORDER_1 / 2.0), &Stroke::new(size::BORDER_1), edge).draw();
            }
            x += width + GAP;
        }
    }
}

pub struct Keys {
    caps: Keycaps,
    ink: Paint,
}

impl Keys {
    pub fn new(caps: Keycaps, ink: Paint) -> NewWidget<Self> {
        NewWidget::new(Keys { caps, ink })
    }
}

impl Widget for Keys {
    type Action = masonry::core::NoAction;

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if matches!(event, Update::FontsChanged) {
            self.caps.clear();
            ctx.request_layout();
        }
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn measure(&mut self, ctx: &mut MeasureCtx<'_>, _props: &PropertiesRef<'_>, axis: Axis, _len_req: LenReq, _cross: Option<Length>) -> Length {
        let (fcx, lcx) = ctx.text_contexts();
        Length::px(if axis == Axis::Horizontal { self.caps.width(fcx, lcx) } else { HEIGHT })
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _props: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let bounds = ctx.content_box();
        self.caps.paint(ctx, painter, bounds.x0, bounds.center().y, self.ink);
    }

    fn accessibility_role(&self) -> Role {
        Role::Label
    }

    fn accessibility(&mut self, _ctx: &mut AccessCtx<'_>, _props: &PropertiesRef<'_>, node: &mut Node) {
        node.set_value(self.caps.spoken());
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{Cap, Keycaps};

    fn check(label: &str, expected: &[(&str, bool)]) {
        let keycaps = Keycaps::new(label);
        let caps: Vec<(&str, bool)> = keycaps.0.iter().map(|(cap, _)| (Keycaps::said(cap), matches!(cap, Cap::Key(_, Some(_))))).collect();
        assert_eq!(caps, expected, "{label}");
    }

    #[test]
    fn letters_ctrl_alt_and_named_keys_are_text_and_shift_enter_arrows_and_mac_symbols_are_icons() {
        check("Ctrl + Shift + E / Ctrl + K", &[("Ctrl", false), ("Shift", true), ("E", false), ("/", false), ("Ctrl", false), ("K", false)]);
        check("⌘ + ⌥ + ↵", &[("⌘", true), ("⌥", true), ("↵", true)]);
        check("↑ ↓", &[("↑", true), ("↓", true)]);
        check("Alt + Backspace", &[("Alt", false), ("Backspace", true)]);
        check("Esc", &[("Esc", false)]);
        assert!(Keycaps::new("").is_empty());
    }

    #[test]
    fn a_command_shows_only_its_first_chord_and_phones_show_none() {
        let first = Keycaps::of(crate::ui::keymap::Scope::Global, crate::ui::keymap::Command::QuickOpen);
        assert_eq!(first.is_empty(), !crate::system::DESKTOP);
        assert!(!first.0.iter().any(|(cap, _)| matches!(cap, Cap::Or)));
    }
}
