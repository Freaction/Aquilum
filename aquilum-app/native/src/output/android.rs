use std::num::NonZeroI32;
use std::rc::Rc;

use ndk::hardware_buffer_format::HardwareBufferFormat;
use ndk::native_window::NativeWindow;
use winit::event_loop::OwnedDisplayHandle;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use super::{Area, Canvas, Pixels, Target, tag};

pub struct Output {
    native_window: NativeWindow,
    pixels: Pixels,
}

impl Output {
    pub fn new(_display: OwnedDisplayHandle, window: Rc<dyn Window>) -> Result<Self, String> {
        let raw = window.window_handle().map_err(|e| format!("window handle: {e}"))?.as_raw();
        let RawWindowHandle::AndroidNdk(handle) = raw else {
            return Err("not an Android window".into());
        };
        let native_window = unsafe { NativeWindow::clone_from_ptr(handle.a_native_window.cast()) };
        Ok(Output { native_window, pixels: Pixels::new() })
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        if self.pixels.sized(width, height) {
            return Ok(());
        }
        let (Some(w), Some(h)) = (NonZeroI32::new(width as i32), NonZeroI32::new(height as i32)) else {
            return Ok(());
        };
        self.native_window
            .set_buffers_geometry(w.into(), h.into(), Some(HardwareBufferFormat::R8G8B8X8_UNORM))
            .map_err(|e| format!("ANativeWindow::set_buffers_geometry: {e}"))?;
        self.pixels.resize(width, height);
        Ok(())
    }

    pub fn trim(&mut self) {
        let _ = self.native_window.set_buffers_geometry(1, 1, Some(HardwareBufferFormat::R8G8B8X8_UNORM));
        self.pixels.trim();
    }

    pub fn set_background(&mut self, rgba: u32) {
        self.pixels.set_background(rgba);
    }

    pub fn fresh(&self) -> bool {
        self.pixels.fresh
    }

    pub fn present(&mut self, dirty: &[Area]) {
        self.pixels.fresh |= !self.post(dirty);
    }

    fn post(&mut self, dirty: &[Area]) -> bool {
        let Ok(mut guard) = self.native_window.lock(None) else { return false };
        let (bits, stride) = (guard.bits().cast::<u32>(), guard.stride());
        if bits.is_null() || (guard.width(), guard.height()) != (self.pixels.width as usize, self.pixels.height as usize) {
            return false;
        }
        let window = unsafe { std::slice::from_raw_parts_mut(bits, stride * guard.height()) };
        let age = tag::age(window);
        self.pixels.show(window, stride, dirty, age);
        tag::put(window);
        self.pixels.fresh = false;
        true
    }
}

impl Canvas for Output {
    fn with_target(&mut self, paint: &mut dyn FnMut(Target<'_>)) {
        self.pixels.with_target(paint);
    }
}
