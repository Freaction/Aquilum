mod capsule;
mod chip;
mod clock;
mod round;
mod segment;
mod signal;

pub use capsule::{Capsule, Dock};
pub use chip::Chip;
pub use clock::Clock;
pub use round::{Glyph, RoundButton};
pub use segment::Segment;
pub use signal::{LOUDEST, Lanes, Mode, Signal};

use crate::system::DESKTOP;
use crate::ui::text;
use crate::ui::tokens::{number, size};

pub struct Metrics {
    pub height: f64,
    pub idle: f64,
    pub padding: f64,
    pub gap: f64,
    pub icon: f64,
    pub button: f64,
    pub font: f32,
    chip_font: f32,
}

pub const METRICS: Metrics = if DESKTOP {
    Metrics {
        height: size::DICTATION_HEIGHT,
        idle: size::DICTATION_IDLE_HEIGHT,
        padding: size::DICTATION_PADDING_X,
        gap: size::DICTATION_GAP,
        icon: size::DICTATION_ICON_SIZE,
        button: size::DICTATION_BUTTON_SIZE,
        font: size::DICTATION_FONT_SIZE as f32,
        chip_font: size::DICTATION_CHIP_FONT_SIZE as f32,
    }
} else {
    Metrics {
        height: size::DICTATION_L_HEIGHT,
        idle: size::DICTATION_L_IDLE_HEIGHT,
        padding: size::DICTATION_L_PADDING_X,
        gap: size::DICTATION_L_GAP,
        icon: size::DICTATION_L_ICON_SIZE,
        button: size::DICTATION_L_BUTTON_SIZE,
        font: size::DICTATION_L_FONT_SIZE as f32,
        chip_font: size::DICTATION_CHIP_L_FONT_SIZE as f32,
    }
};

impl Metrics {
    pub fn text(&self) -> text::Style {
        medium(self.font, size::DICTATION_LINE_HEIGHT)
    }

    fn chip(&self) -> text::Style {
        medium(self.chip_font, size::DICTATION_CHIP_LINE_HEIGHT)
    }

    fn key(&self) -> text::Style {
        medium(size::DICTATION_KEY_FONT_SIZE as f32, size::DICTATION_KEY_LINE_HEIGHT)
    }
}

fn medium(size: f32, line_height: f64) -> text::Style {
    text::Style { size, weight: number::FONT_WEIGHT_UI_MEDIUM as f32, line_height }
}
