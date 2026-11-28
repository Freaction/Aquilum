use super::api::{Api, Resampler};
use std::sync::Arc;

pub(in crate::speech) struct Resample {
    api: Arc<Api>,
    handle: *const Resampler,
}

unsafe impl Send for Resample {}

impl Resample {
    pub(super) fn open(api: Arc<Api>, from: u32, to: u32) -> Option<Resample> {
        let handle = unsafe { (api.resampler_create)(from as i32, to as i32, 0.0, 0) };
        (!handle.is_null()).then_some(Resample { api, handle })
    }

    pub(in crate::speech) fn run(&self, input: &[f32], out: &mut impl Extend<f32>) {
        unsafe {
            let result = (self.api.resample)(self.handle, input.as_ptr(), input.len() as i32, 0);
            if result.is_null() {
                return;
            }
            let samples = (*result).samples;
            if !samples.is_null() {
                out.extend(std::slice::from_raw_parts(samples, (*result).n.max(0) as usize).iter().copied());
            }
            (self.api.resampled_free)(result);
        }
    }
}

impl Drop for Resample {
    fn drop(&mut self) {
        unsafe { (self.api.resampler_destroy)(self.handle) };
    }
}
