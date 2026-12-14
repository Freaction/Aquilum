use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Rect, RoundedRect, Stroke};

use crate::render::fade::{Fade, LayerId, publish_covers, publish_fade};
use crate::ui::menu::{box_shadow, shadow_reach};
use crate::ui::theme;
use crate::ui::tokens::size;

const SHRINK: f64 = 0.02;

fn fullscreen(window: Rect, card: Rect) -> bool {
    card.width() >= window.width() - 1.0 && card.height() >= window.height() - 1.0
}

pub fn backdrop(painter: &mut Painter<'_>, id: &LayerId, window: Rect, card: Rect, shown: Option<f64>) {
    let t = theme::current();
    let covers = fullscreen(window, card);
    match id.get().zip(shown) {
        Some((id, v)) => {
            let center = card.center().to_vec2();
            let scale = 1.0 - SHRINK * (1.0 - v);
            let transform = Affine::translate((0.0, size::SPACE_8 * (1.0 - v))) * Affine::translate(center) * Affine::scale(scale) * Affine::translate(-center);
            let reach = shadow_reach(t.dialog_shadow);
            publish_fade(id, Fade { backdrop: t.dialog_overlay_bg.multiply_alpha(v as f32), bounds: card.inflate(reach, reach), transform, alpha: v as f32 });
        }
        None => {
            if let Some(id) = id.get() {
                publish_covers(id, covers);
            }
            if !covers {
                painter.fill(window, t.dialog_overlay_bg).draw();
            }
        }
    }
}

pub fn frame(painter: &mut Painter<'_>, window: Rect, card: Rect) {
    let t = theme::current();
    if fullscreen(window, card) {
        painter.fill(card, t.dialog_bg).draw();
        return;
    }
    let shape = RoundedRect::from_rect(card, size::DIALOG_RADIUS);
    box_shadow(painter, shape, t.dialog_shadow);
    painter.fill(shape, t.dialog_bg).draw();
    let border = RoundedRect::from_rect(card.inflate(-0.5, -0.5), size::DIALOG_RADIUS - 0.5);
    painter.stroke(&border, &Stroke::new(size::BORDER_1), t.dialog_border).draw();
}
