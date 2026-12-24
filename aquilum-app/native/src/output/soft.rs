use std::num::NonZeroU32;
use std::rc::Rc;

use softbuffer::{Context, Surface};
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

use super::{Area, Canvas, Pixels, Target};

pub struct Output {
    surface: Surface<OwnedDisplayHandle, Rc<dyn Window>>,
    pixels: Pixels,
}

impl Output {
    pub fn new(display: OwnedDisplayHandle, window: Rc<dyn Window>) -> Result<Self, String> {
        let context = Context::new(display).map_err(|e| format!("softbuffer: {e}"))?;
        let surface = Surface::new(&context, window).map_err(|e| format!("softbuffer: {e}"))?;
        Ok(Output { surface, pixels: Pixels::new() })
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else { return Ok(()) };
        if self.pixels.sized(width, height) {
            return Ok(());
        }
        self.surface.resize(w, h).map_err(|e| format!("softbuffer: {e}"))?;
        self.pixels.resize(width, height);
        Ok(())
    }

    pub fn trim(&mut self) {
        let one = NonZeroU32::MIN;
        let _ = self.surface.resize(one, one);
        self.pixels.trim();
    }

    pub fn set_background(&mut self, bgra: u32) {
        self.pixels.set_background(bgra);
    }

    pub fn fresh(&self) -> bool {
        self.pixels.fresh
    }

    pub fn present(&mut self, dirty: &[Area]) {
        let Ok(mut buffer) = self.surface.buffer_mut() else { return };
        if buffer.len() != self.pixels.data.len() {
            self.pixels.fresh = true;
            return;
        }
        let age = usize::from(buffer.age());
        let areas = self.pixels.show(&mut buffer, self.pixels.width as usize, dirty, age);
        let rects: Vec<softbuffer::Rect> = areas.iter().filter_map(|a| Some(softbuffer::Rect { x: a.x, y: a.y, width: NonZeroU32::new(a.w)?, height: NonZeroU32::new(a.h)? })).collect();
        self.pixels.fresh = buffer.present_with_damage(&rects).is_err();
    }
}

impl Canvas for Output {
    fn with_target(&mut self, paint: &mut dyn FnMut(Target<'_>)) {
        self.pixels.with_target(paint);
    }
}
