mod api;
mod draft;
mod fine;
mod offline;
mod online;
mod resample;

use super::catalog::{draft, ECHO, ENGINE, ENGINE_FOLDER, FINAL};
use super::dtln::Models;
use api::Api;
use online::Str;
use serde::Deserialize;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) use draft::{Draft, LONGEST_PHRASE};
pub(super) use fine::Fine;
pub(super) use resample::Resample;

pub(super) struct Engine(Arc<Api>);

impl Engine {
    pub(super) fn load(root: &Path) -> Result<Engine, String> {
        let (engine, dir) = libraries(root).ok_or("unsupported platform")?;
        Api::load(&dir, engine.runtime.name, engine.library.name).map(|api| Engine(Arc::new(api))).map_err(|error| error.to_string())
    }

    pub(super) fn draft(&self, root: &Path, rate: i32, english: bool) -> Option<Draft> {
        Draft::open(Arc::clone(&self.0), &root.join(draft(english).folder), rate, english)
    }

    /// Загрузка точной модели, если она скачана: её запускает поток чистовика, пока здесь грузится черновая.
    pub(super) fn fine(&self, root: &Path, rate: i32, threads: usize) -> Option<impl FnOnce() -> Option<Fine> + Send + 'static> {
        let (api, dir) = (Arc::clone(&self.0), root.join(FINAL.folder));
        dir.exists().then(|| move || Fine::open(api, &dir, rate, threads))
    }

    pub(super) fn resample(&self, from: u32, to: u32) -> Option<Resample> {
        Resample::open(Arc::clone(&self.0), from, to)
    }
}

fn libraries(root: &Path) -> Option<(&'static super::catalog::Engine, PathBuf)> {
    Some((ENGINE.as_ref()?, root.join(ENGINE_FOLDER)))
}

pub(super) fn echo(root: &Path) -> Option<Models> {
    let (engine, dir) = libraries(root)?;
    Models::load(&dir.join(engine.runtime.name), &root.join(ECHO.folder))
}

struct Files(Vec<CString>);

impl Files {
    fn open(dir: &Path, model: &super::catalog::Model) -> Option<Files> {
        let files = model.files.iter().map(|item| {
            let path = dir.join(item.name);
            path.is_file().then_some(())?;
            CString::new(path.to_str()?).ok()
        });
        files.collect::<Option<Vec<_>>>().map(Files)
    }

    fn at(&self, index: usize) -> Str {
        self.0[index].as_ptr()
    }

    fn transducer(&self) -> online::Transducer {
        online::Transducer { encoder: self.at(0), decoder: self.at(1), joiner: self.at(2) }
    }
}

/// Ответ движка: текст и его токены со временем от `start_time` — начала отрезка в секундах потока.
#[derive(Deserialize, Default)]
struct Transcript {
    text: String,
    #[serde(default)]
    tokens: Vec<String>,
    #[serde(default)]
    timestamps: Vec<f64>,
    #[serde(default)]
    start_time: f64,
}

fn transcript(json: *const c_char, free: unsafe extern "C" fn(*const c_char)) -> Transcript {
    if json.is_null() {
        return Transcript::default();
    }
    let transcript = serde_json::from_slice(unsafe { CStr::from_ptr(json) }.to_bytes()).unwrap_or_default();
    unsafe { free(json) };
    transcript
}
