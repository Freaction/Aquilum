use std::path::Path;
use std::time::{Duration, Instant};

use jni::objects::{JDoubleArray, JString, JValue};
use jni::strings::JNIStr;
use jni::{jni_sig, jni_str};
use masonry::peniko::ImageBrush;

use crate::android::java;
use crate::render::Surfaces;

const WAIT: Duration = Duration::from_secs(1);

type Size = (u32, u32);

pub struct Engine {
    id: i32,
    natural: Size,
    size: Size,
    asked: Option<Size>,
    waiting: Option<Instant>,
    surfaces: Surfaces,
}

fn area((width, height): Size) -> u64 {
    u64::from(width) * u64::from(height)
}

impl Engine {
    pub fn open(path: &Path) -> Option<Engine> {
        let id = java::call(|env, activity| {
            let path = JString::from_str(env, &path.to_string_lossy())?;
            env.call_method(activity, jni_str!("videoOpen"), jni_sig!("(Ljava/lang/String;)I"), &[JValue::Object(&path)])?.i()
        })?;
        (id > 0).then(|| Engine { id, natural: (0, 0), size: (0, 0), asked: None, waiting: None, surfaces: Surfaces::default() })
    }

    pub fn poster(path: &Path) -> Option<ImageBrush> {
        crate::android::video_poster(path)
    }

    fn tell(&self, method: &JNIStr) {
        java::call(|env, activity| env.call_method(activity, method, jni_sig!("(I)V"), &[JValue::Int(self.id)]).map(drop));
    }

    pub fn toggle(&mut self) {
        self.tell(jni_str!("videoToggle"));
    }

    pub fn seek(&mut self, fraction: f64) {
        let args = [JValue::Int(self.id), JValue::Double(fraction.clamp(0.0, 1.0))];
        java::call(|env, activity| env.call_method(activity, jni_str!("videoSeek"), jni_sig!("(ID)V"), &args).map(drop));
        self.waiting = Some(Instant::now());
    }

    pub fn mute(&mut self) {
        self.tell(jni_str!("videoMute"));
    }

    pub fn status(&mut self) -> (bool, f64, f64, bool) {
        let mut status = [0.0; 6];
        java::call(|env, activity| {
            let array = env.call_method(activity, jni_str!("videoStatus"), jni_sig!("(I)[D"), &[JValue::Int(self.id)])?.l()?;
            env.cast_local::<JDoubleArray>(array)?.get_region(env, 0, &mut status)
        });
        self.natural = (status[4] as u32, status[5] as u32);
        if self.size == (0, 0) {
            self.size = self.natural;
        }
        (status[0] > 0.0, status[1], status[2], status[3] > 0.0)
    }

    pub fn fit(&mut self, size: Option<Size>) -> bool {
        let size = size.unwrap_or(self.natural);
        if self.asked.is_none_or(|asked| area(size) > area(asked)) {
            self.asked = Some(size);
        }
        self.asked != Some(self.size)
    }

    pub fn waits(&self) -> bool {
        self.waiting.is_some_and(|since| since.elapsed() < WAIT)
    }

    pub fn frame(&mut self) -> Option<ImageBrush> {
        if let Some(size) = self.asked.take().filter(|size| *size != self.size && area(*size) > 0) {
            self.size = size;
            self.waiting = Some(Instant::now());
        }
        let (width, height) = (u16::try_from(self.size.0).ok()?, u16::try_from(self.size.1).ok()?);
        let id = self.id;
        let frame = self.surfaces.fresh(width, height, |pixels| {
            let copied = java::call(|env, activity| {
                let buffer = unsafe { env.new_direct_byte_buffer(pixels.as_mut_ptr(), pixels.len()) }?;
                let args = [JValue::Int(id), JValue::Int(width.into()), JValue::Int(height.into()), JValue::Object(&buffer)];
                env.call_method(activity, jni_str!("videoFrame"), jni_sig!("(IIILjava/nio/ByteBuffer;)Z"), &args)?.z()
            });
            copied == Some(true)
        });
        if frame.is_some() {
            self.waiting = None;
        }
        frame
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.tell(jni_str!("videoClose"));
    }
}
