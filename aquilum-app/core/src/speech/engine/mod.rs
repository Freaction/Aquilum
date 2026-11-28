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
    pub(super) fn resample(&self, from: u32, to: u32) -> Option<Resample> {
        Resample::open(Arc::clone(&self.0), from, to)
    }
}

fn libraries(root: &Path) -> Option<(&'static super::catalog::Engine, PathBuf)> {
    let engine = ENGINE.as_ref()?;
    Some((engine, if engine.archive.is_some() { root.join(ENGINE_FOLDER) } else { PathBuf::new() }))
}

pub(super) fn echo(root: &Path) -> Option<Models> {
    let (engine, dir) = libraries(root)?;
    Models::load(&dir.join(engine.runtime.name), &root.join(ECHO.folder))
}

pub(super) fn open(root: &Path, rate: i32, threads: usize, english: bool) -> Result<(Engine, Draft, Option<Fine>), String> {
    let (engine, dir) = libraries(root).ok_or("unsupported platform")?;
    let api = Api::load(&dir, engine.runtime.name, engine.library.name).map_err(|error| error.to_string())?;
    let api = Arc::new(api);
    let draft = Draft::open(Arc::clone(&api), &root.join(draft(english).folder), rate, english).ok_or("draft model is missing")?;
    let fine = if root.join(FINAL.folder).exists() {
        Some(Fine::open(Arc::clone(&api), &root.join(FINAL.folder), rate, threads).ok_or("could not open the accurate model")?)
    } else {
        None
    };
    Ok((Engine(api), draft, fine))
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

#[derive(Deserialize)]
struct Transcript {
    text: String,
}

fn text(json: *const c_char, free: unsafe extern "C" fn(*const c_char)) -> String {
    if json.is_null() {
        return String::new();
    }
    let bytes = unsafe { CStr::from_ptr(json) }.to_bytes();
    let text = serde_json::from_slice::<Transcript>(bytes).map(|transcript| transcript.text).unwrap_or_default();
    unsafe { free(json) };
    text
}
