use super::offline::OfflineConfig;
use super::online::OnlineConfig;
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
    pub(super) online_create: unsafe extern "C" fn(*const OnlineConfig) -> R,
    pub(super) online_destroy: unsafe extern "C" fn(R),
    pub(super) online_stream: unsafe extern "C" fn(R) -> S,
    pub(super) online_stream_destroy: unsafe extern "C" fn(S),
    pub(super) online_accept: unsafe extern "C" fn(S, i32, *const f32, i32),
    pub(super) online_ready: unsafe extern "C" fn(R, S) -> i32,
    pub(super) online_decode: unsafe extern "C" fn(R, S),
    pub(super) online_json: unsafe extern "C" fn(R, S) -> Json,
    pub(super) online_json_free: unsafe extern "C" fn(Json),
    pub(super) online_reset: unsafe extern "C" fn(R, S),
    pub(super) online_finished: unsafe extern "C" fn(S),
    pub(super) online_endpoint: unsafe extern "C" fn(R, S) -> i32,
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
            let runtime = Library::new(dir.join(runtime))?;
            let library = Library::new(dir.join(library))?;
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
                online_create: symbol(&library, b"SherpaOnnxCreateOnlineRecognizer\0")?,
                online_destroy: symbol(&library, b"SherpaOnnxDestroyOnlineRecognizer\0")?,
                online_stream: symbol(&library, b"SherpaOnnxCreateOnlineStream\0")?,
                online_stream_destroy: symbol(&library, b"SherpaOnnxDestroyOnlineStream\0")?,
                online_accept: symbol(&library, b"SherpaOnnxOnlineStreamAcceptWaveform\0")?,
                online_ready: symbol(&library, b"SherpaOnnxIsOnlineStreamReady\0")?,
                online_decode: symbol(&library, b"SherpaOnnxDecodeOnlineStream\0")?,
                online_json: symbol(&library, b"SherpaOnnxGetOnlineStreamResultAsJson\0")?,
                online_json_free: symbol(&library, b"SherpaOnnxDestroyOnlineStreamResultJson\0")?,
                online_reset: symbol(&library, b"SherpaOnnxOnlineStreamReset\0")?,
                online_finished: symbol(&library, b"SherpaOnnxOnlineStreamInputFinished\0")?,
                online_endpoint: symbol(&library, b"SherpaOnnxOnlineStreamIsEndpoint\0")?,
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
