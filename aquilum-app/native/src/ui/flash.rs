use std::ops::Range;
use std::time::{Duration, Instant};

use masonry::core::UpdateCtx;
use masonry::peniko::Color;

use super::motion::{self, EASE_DEFAULT};
use super::theme;
use super::widgets::bezier;

const FLASH: Duration = Duration::from_millis(2000);
const FADE: Duration = Duration::from_millis(1000);

pub struct Flash {
    pub range: Range<usize>,
    start: Instant,
}

impl Flash {
    pub fn new(range: Range<usize>) -> Self {
        Flash { range, start: Instant::now() }
    }

    pub fn color(&self) -> Color {
        let faded = self.start.elapsed().saturating_sub(FLASH - FADE).as_secs_f64() / FADE.as_secs_f64();
        let alpha = if motion::on() { 1.0 - bezier(EASE_DEFAULT, faded.min(1.0)) } else { 1.0 };
        theme::current().search_match_bg.multiply_alpha(alpha as f32)
    }

    pub fn tick(flash: &mut Option<Self>, ctx: &mut UpdateCtx<'_>) -> Option<Instant> {
        let start = flash.as_ref()?.start;
        let (fade, end) = (start + FLASH - FADE, start + FLASH);
        match Instant::now() {
            now if now >= end => {
                *flash = None;
                ctx.request_render();
                None
            }
            now if motion::on() && now >= fade => {
                ctx.request_anim_frame();
                ctx.request_render();
                None
            }
            _ => Some(if motion::on() { fade } else { end }),
        }
    }
}
