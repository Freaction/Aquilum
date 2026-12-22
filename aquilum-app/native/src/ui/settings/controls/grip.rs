use super::*;
use crate::ui::keymap::pointer;

const LEAST: f64 = 2.0;
const USUAL: f64 = 4.0;
const MOST: f64 = 24.0;
const NEAR: f64 = 5.0;
const FAR: f64 = 9.0;

pub struct Grip {
    height: f64,
    held: Option<f64>,
    hovered: bool,
}

fn lines(count: f64) -> f64 {
    let (_, padding) = ControlSize::M.fit().field_padding();
    count * size::INPUT_CONTENT_HEIGHT + (padding + size::BORDER_1) * 2.0
}

fn fitted(height: f64) -> f64 {
    height.clamp(lines(LEAST), lines(MOST)).round()
}

impl Grip {
    pub const SIDE: f64 = if crate::system::DESKTOP { size::SIZE_20 } else { size::SIZE_40 };

    pub fn new(height: Option<f64>) -> Self {
        Grip { height: fitted(height.unwrap_or(lines(USUAL))), held: None, hovered: false }
    }

    pub fn height(&self) -> f64 {
        self.height
    }

    pub fn holds(bounds: Rect, at: Point) -> bool {
        bounds.contains(at) && at.x >= bounds.x1 - Self::SIDE && at.y >= bounds.y1 - Self::SIDE
    }

    pub fn pointer(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) -> bool {
        match event {
            PointerEvent::Down(e) if pointer::press(e.button) => {
                let at = ctx.local_position(e.state.position);
                if !Self::holds(ctx.content_box(), at) {
                    return false;
                }
                ctx.set_handled();
                if e.state.count >= 2 {
                    self.stretch(ctx, lines(USUAL));
                    return true;
                }
                self.held = Some(self.height - at.y);
                ctx.capture_pointer();
                ctx.request_post_paint();
            }
            PointerEvent::Move(update) => {
                let at = ctx.local_position(update.current.position);
                if let Some(below) = self.held {
                    self.stretch(ctx, at.y + below);
                }
                self.hover(ctx, Self::holds(ctx.content_box(), at));
            }
            PointerEvent::Leave(_) => self.hover(ctx, false),
            PointerEvent::Up(_) | PointerEvent::Cancel(_) => {
                ctx.request_post_paint();
                return self.held.take().is_some();
            }
            _ => {}
        }
        false
    }

    fn stretch(&mut self, ctx: &mut EventCtx<'_>, height: f64) {
        let height = fitted(height);
        if std::mem::replace(&mut self.height, height) != height {
            ctx.request_layout();
        }
    }

    fn hover(&mut self, ctx: &mut EventCtx<'_>, hovered: bool) {
        if std::mem::replace(&mut self.hovered, hovered) != hovered {
            ctx.request_post_paint();
        }
    }

    pub fn paint(&self, painter: &mut Painter<'_>, bounds: Rect) {
        let t = theme::current();
        let color = if self.hovered || self.held.is_some() { t.scrollbar_thumb_hover } else { t.scrollbar_thumb };
        let corner = Point::new(bounds.x1 - size::SPACE_4, bounds.y1 - size::SPACE_4);
        for reach in [NEAR, FAR] {
            let line = masonry::kurbo::Line::new((corner.x - reach, corner.y), (corner.x, corner.y - reach));
            painter.stroke(line, &Stroke::new(number::ICON_BUTTON_ICON_STROKE), color).draw();
        }
    }
}
