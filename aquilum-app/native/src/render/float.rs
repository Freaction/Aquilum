use super::damage::{Damage, Floating};
use super::layer::area;
use super::over;
use super::paint::PaintError;
use super::renderer::{Frame, Renderer};
use super::stamp::Stamps;
use crate::output::Canvas;

pub(super) struct Patch {
    pub float: Floating,
    pixels: Vec<u32>,
}

pub(super) type Key = ((u16, u16, u16, u16), u64);

impl Patch {
    pub fn key(&self) -> Key {
        (self.float.area, self.float.hash)
    }
}

impl Renderer {
    pub(super) fn refloat(&mut self, frame: &Frame<'_>, floats: Vec<Floating>, damage: &mut Damage, seconds: f64) -> Result<(), PaintError> {
        let mut old = std::mem::take(&mut self.patches);
        for float in floats {
            let pixels = match old.iter().position(|p| p.key() == (float.area, float.hash)) {
                Some(at) => old.swap_remove(at).pixels,
                None => {
                    damage.areas.push(float.area);
                    let mut at = 0u32;
                    let mut pixels = self.part(frame, float.area, seconds, |_| {
                        at += 1;
                        (float.calls.0..=float.calls.1).contains(&at)
                    })?;
                    super::night::sheer(&mut pixels);
                    pixels
                }
            };
            self.patches.push(Patch { float, pixels });
        }
        damage.areas.extend(old.iter().map(|p| p.float.area));
        Ok(())
    }
}

pub(super) fn stamp(patches: &[Patch], canvas: &mut dyn Canvas, stamps: &mut Stamps) {
    if patches.is_empty() {
        return;
    }
    canvas.with_target(&mut |mut target| {
        for patch in patches {
            let place = area(patch.float.area);
            let width = place.w as usize;
            stamps.apply(&mut target, place, |x, y, pixel| {
                let source = patch.pixels[(y - place.y) as usize * width + (x - place.x) as usize];
                if source >> 24 != 0 {
                    *pixel = over(source, *pixel);
                }
            });
        }
    });
}
