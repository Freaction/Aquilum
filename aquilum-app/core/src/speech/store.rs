use super::catalog::{Engine, Model, Tier, DRAFT, ECHO, ENGINE, ENGINE_FOLDER, FINAL, VAD};
use super::fetch::{fetch, part};
use super::unpack::unpack;
use crate::web_agent::{agent, TRANSFER_TIMEOUT};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::atomic::AtomicBool;

const ARCHIVE: &str = "engine.tar.bz2";

#[derive(Debug)]
pub enum Failure {
    Unsupported,
    Network(String),
    Corrupt(String),
    Disk(io::Error),
    Cancelled,
}

pub fn installed(root: &Path) -> Option<Tier> {
    let engine = ENGINE.as_ref()?;
    (engine_ready(root, engine) && Tier::Light.models().into_iter().all(|model| model_ready(root, model))).then(|| if model_ready(root, &FINAL) { Tier::Accurate } else { Tier::Light })
}

pub fn missing_bytes(root: &Path, tier: Tier) -> u64 {
    let Some(engine) = ENGINE.as_ref() else {
        return 0;
    };
    let engine_bytes = engine.archive.as_ref().filter(|_| !engine_ready(root, engine)).map_or(0, |archive| archive.bytes);
    let model_bytes: u64 = tier
        .models()
        .iter()
        .flat_map(|model| model.files.iter().filter(|item| !present(&root.join(model.folder).join(item.name), item.bytes)))
        .map(|item| item.bytes)
        .sum();
    engine_bytes + model_bytes
}

pub fn install(root: &Path, tier: Tier, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), Failure> {
    let result = download(root, tier, progress, cancel);
    match &result {
        Ok(()) => {
            if tier == Tier::Light {
                remove_folder(&root.join(FINAL.folder)).map_err(Failure::Disk)?;
            }
            tidy(root);
        }
        Err(Failure::Disk(error)) if error.kind() == ErrorKind::StorageFull => tidy(root),
        Err(_) => {}
    }
    result
}

pub fn unfinished(root: &Path, tier: Tier) -> bool {
    let engine = ENGINE.as_ref().is_some_and(|engine| root.join(ENGINE_FOLDER).exists() && !engine_ready(root, engine));
    engine || tier.models().into_iter().any(|model| root.join(model.folder).exists() && !model_ready(root, model))
}

pub fn remove(root: &Path) -> io::Result<()> {
    remove_folder(root)
}

pub fn disk_bytes(root: &Path) -> u64 {
    let files = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten().collect::<Vec<_>>();
    files(root)
        .iter()
        .flat_map(|folder| files(&folder.path()))
        .filter_map(|file| file.metadata().ok())
        .filter(|meta| meta.is_file())
        .map(|meta| meta.len())
        .sum()
}

pub fn tidy(root: &Path) {
    if !model_ready(root, &DRAFT) {
        let _ = remove_folder(root);
        return;
    }
    let kept = |name: &std::ffi::OsStr| name == ENGINE_FOLDER || [&DRAFT, &VAD, &FINAL, &ECHO].into_iter().any(|model| name == model.folder && model_ready(root, model));
    for entry in fs::read_dir(root).into_iter().flatten().flatten().filter(|entry| !kept(&entry.file_name())) {
        let _ = remove_folder(&entry.path());
    }
}

fn download(root: &Path, tier: Tier, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), Failure> {
    let engine = ENGINE.as_ref().ok_or(Failure::Unsupported)?;
    let total = missing_bytes(root, tier);
    let agent = agent("speech", TRANSFER_TIMEOUT);
    for model in tier.models() {
        clear(&root.join(model.folder), model).map_err(Failure::Disk)?;
    }
    let mut before = 0;
    let mut load = |url: &str, target: &Path, sha256: &str, bytes: u64| {
        fetch(&agent, url, target, sha256, bytes, &mut |done| progress(before + done, total), cancel)?;
        before += bytes;
        Ok(())
    };
    if let Some(source) = engine.archive.as_ref().filter(|_| !engine_ready(root, engine)) {
        let dir = root.join(ENGINE_FOLDER);
        fs::create_dir_all(&dir).map_err(Failure::Disk)?;
        let archive = dir.join(ARCHIVE);
        load(&source.url(), &archive, source.sha256, source.bytes)?;
        let unpacked = unpack(&archive, source.folder, engine.files(), &dir);
        fs::remove_file(&archive).map_err(Failure::Disk)?;
        unpacked.map_err(Failure::Disk)?;
    }
    for model in tier.models() {
        let dir = root.join(model.folder);
        for item in model.files.iter().filter(|item| !present(&dir.join(item.name), item.bytes)) {
            load(&model.url(item), &dir.join(item.name), item.sha256, item.bytes)?;
        }
    }
    Ok(())
}

fn clear(dir: &Path, model: &Model) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    for file in fs::read_dir(dir)?.flatten().map(|entry| entry.path()) {
        if !model.files.iter().map(|item| dir.join(item.name)).any(|name| file == name || file == part(&name)) {
            fs::remove_file(file)?;
        }
    }
    Ok(())
}

fn remove_folder(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn engine_ready(root: &Path, engine: &Engine) -> bool {
    engine.archive.is_none() || engine.files().iter().all(|library| present(&root.join(ENGINE_FOLDER).join(library.name), library.bytes))
}

pub(super) fn model_ready(root: &Path, model: &Model) -> bool {
    model.files.iter().all(|item| present(&root.join(model.folder).join(item.name), item.bytes))
}

fn present(path: &Path, bytes: u64) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.len() == bytes)
}
