use libloading::Library;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;

type Instance = unsafe extern "C" fn() -> *mut ndk_sys::AChoreographer;
type Post = unsafe extern "C" fn(*mut ndk_sys::AChoreographer, ndk_sys::AChoreographer_frameCallback, *mut std::ffi::c_void);

struct Choreographer {
    handle: *mut ndk_sys::AChoreographer,
    post: Post,
    _library: Library,
    fired: AtomicBool,
    last_nanos: AtomicI64,
    period_nanos: AtomicI64,
}

impl Choreographer {
    fn new() -> Option<Self> {
        unsafe {
            let library = Library::new("libandroid.so").ok()?;
            let instance = *library.get::<Instance>(b"AChoreographer_getInstance").ok()?;
            let post = *library.get::<Post>(b"AChoreographer_postFrameCallback").ok()?;
            ndk_sys::ALooper_prepare(ndk_sys::ALOOPER_PREPARE_ALLOW_NON_CALLBACKS as i32);
            let handle = instance();
            (!handle.is_null()).then(|| Choreographer { handle, post, _library: library, fired: AtomicBool::new(false), last_nanos: AtomicI64::new(0), period_nanos: AtomicI64::new(i64::MAX) })
        }
    }

    fn wait(&self) {
        unsafe extern "C" fn on_frame(frame_time_nanos: std::ffi::c_long, data: *mut std::ffi::c_void) {
            let vsync = unsafe { &*(data as *const Choreographer) };
            let prev = vsync.last_nanos.swap(frame_time_nanos as i64, Ordering::Relaxed);
            let step = frame_time_nanos.wrapping_sub(prev as std::ffi::c_long) as i64;
            if prev != 0 && (4_000_000..=34_000_000).contains(&step) {
                vsync.period_nanos.fetch_min(step, Ordering::Relaxed);
            }
            vsync.fired.store(true, Ordering::Release);
        }

        self.fired.store(false, Ordering::Release);
        unsafe {
            (self.post)(self.handle, Some(on_frame), self as *const Self as *mut std::ffi::c_void);
            while !self.fired.load(Ordering::Acquire) {
                let res = ndk_sys::ALooper_pollOnce(50, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
                if res == ndk_sys::ALOOPER_POLL_TIMEOUT || res == ndk_sys::ALOOPER_POLL_ERROR {
                    break;
                }
            }
        }
    }

    fn period(&self) -> Option<Duration> {
        let nanos = self.period_nanos.load(Ordering::Relaxed);
        (nanos < i64::MAX).then(|| Duration::from_nanos(nanos as u64))
    }
}

thread_local! {
    static CHOREOGRAPHER: Option<Choreographer> = Choreographer::new();
}

pub(super) fn wait() -> bool {
    CHOREOGRAPHER.with(|c| c.as_ref().map(Choreographer::wait).is_some())
}

pub(super) fn period() -> Option<Duration> {
    CHOREOGRAPHER.with(|c| c.as_ref()?.period())
}
