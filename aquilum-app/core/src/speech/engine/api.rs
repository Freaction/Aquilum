use super::offline::OfflineConfig;
use libloading::Library;
use std::os::raw::c_char;
use std::path::Path;

pub(super) enum Recognizer {}
pub(super) enum Stream {}
pub(super) enum Resampler {}

#[repr(C)]
pub(super) struct Resampled {
    pub(super) samples: *const f32,
    pub(super) n: i32,
}

type R = *const Recognizer;
type S = *const Stream;
type Json = *const c_char;

pub(super) struct Api {
    pub(super) offline_create: unsafe extern "C" fn(*const OfflineConfig) -> R,
    pub(super) offline_destroy: unsafe extern "C" fn(R),
    pub(super) offline_stream: unsafe extern "C" fn(R) -> S,
    pub(super) offline_hotwords: unsafe extern "C" fn(R, *const c_char) -> S,
    pub(super) offline_stream_destroy: unsafe extern "C" fn(S),
    pub(super) offline_accept: unsafe extern "C" fn(S, i32, *const f32, i32),
    pub(super) offline_decode: unsafe extern "C" fn(R, S),
    pub(super) offline_json: unsafe extern "C" fn(S) -> Json,
    pub(super) offline_json_free: unsafe extern "C" fn(Json),
    pub(super) resampler_create: unsafe extern "C" fn(i32, i32, f32, i32) -> *const Resampler,
    pub(super) resampler_destroy: unsafe extern "C" fn(*const Resampler),
    pub(super) resample: unsafe extern "C" fn(*const Resampler, *const f32, i32, i32) -> *const Resampled,
    pub(super) resampled_free: unsafe extern "C" fn(*const Resampled),
    _library: Library,
    _runtime: Library,
}

impl Api {
    pub(super) fn load(dir: &Path, runtime: &str, library: &str) -> Result<Api, libloading::Error> {
        unsafe {
            let runtime = open(&dir.join(runtime))?;
            let library = open(&dir.join(library))?;
            Ok(Api {
                offline_create: symbol(&library, b"SherpaOnnxCreateOfflineRecognizer\0")?,
                offline_destroy: symbol(&library, b"SherpaOnnxDestroyOfflineRecognizer\0")?,
                offline_stream: symbol(&library, b"SherpaOnnxCreateOfflineStream\0")?,
                offline_hotwords: symbol(&library, b"SherpaOnnxCreateOfflineStreamWithHotwords\0")?,
                offline_stream_destroy: symbol(&library, b"SherpaOnnxDestroyOfflineStream\0")?,
                offline_accept: symbol(&library, b"SherpaOnnxAcceptWaveformOffline\0")?,
                offline_decode: symbol(&library, b"SherpaOnnxDecodeOfflineStream\0")?,
                offline_json: symbol(&library, b"SherpaOnnxGetOfflineStreamResultAsJson\0")?,
                offline_json_free: symbol(&library, b"SherpaOnnxDestroyOfflineStreamResultJson\0")?,
                resampler_create: symbol(&library, b"SherpaOnnxCreateLinearResampler\0")?,
                resampler_destroy: symbol(&library, b"SherpaOnnxDestroyLinearResampler\0")?,
                resample: symbol(&library, b"SherpaOnnxLinearResamplerResample\0")?,
                resampled_free: symbol(&library, b"SherpaOnnxLinearResamplerResampleFree\0")?,
                _library: library,
                _runtime: runtime,
            })
        }
    }
}

unsafe fn symbol<T: Copy>(library: &Library, name: &[u8]) -> Result<T, libloading::Error> {
    unsafe { library.get::<T>(name).map(|symbol| *symbol) }
}

#[cfg(target_os = "android")]
unsafe fn open(path: &Path) -> Result<Library, libloading::Error> {
    const RTLD_NODELETE: i32 = 0x1000;
    unsafe { libloading::os::unix::Library::open(Some(path), libloading::os::unix::RTLD_NOW | RTLD_NODELETE) }.map(Library::from)
}

#[cfg(not(target_os = "android"))]
unsafe fn open(path: &Path) -> Result<Library, libloading::Error> {
    unsafe { Library::new(path) }
}
