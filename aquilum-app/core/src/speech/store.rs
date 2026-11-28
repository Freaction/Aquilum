use super::catalog::{draft, Engine, Model, Tier, DRAFT, ECHO, ECHO_NEEDED, ENGLISH, ENGINE, ENGINE_FOLDER, FINAL};
use super::fetch::fetch;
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

pub fn installed(root: &Path, english: bool) -> Option<Tier> {
    let engine = ENGINE.as_ref()?;
    (engine_ready(root, engine) && model_ready(root, draft(english)) && (!ECHO_NEEDED || model_ready(root, &ECHO))).then(|| if model_ready(root, &FINAL) { Tier::Accurate } else { Tier::Light })
}

pub fn missing_bytes(root: &Path, tier: Tier, english: bool) -> u64 {
    let Some(engine) = ENGINE.as_ref() else {
        return 0;
    };
    let engine_bytes = match &engine.archive {
        Some(archive) if !engine_ready(root, engine) => archive.bytes,
        _ => 0,
    };
    let model_bytes: u64 = tier
        .models(english)
        .iter()
        .flat_map(|model| model.files.iter().filter(|item| !present(&root.join(model.folder).join(item.name), item.bytes)))
        .map(|item| item.bytes)
        .sum();
    engine_bytes + model_bytes
}

pub fn install(root: &Path, tier: Tier, english: bool, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), Failure> {
    let result = download(root, tier, english, progress, cancel);
    if result.is_err() {
        tidy(root);
    } else if tier == Tier::Light {
        remove_folder(&root.join(FINAL.folder)).map_err(Failure::Disk)?;
    }
    result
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
    let usable = ENGINE.as_ref().is_some_and(|engine| engine_ready(root, engine)) && [&DRAFT, &ENGLISH].into_iter().any(|model| model_ready(root, model));
    if !usable {
        let _ = remove_folder(root);
        return;
    }
    for model in [&DRAFT, &ENGLISH, &FINAL, &ECHO] {
        if !model_ready(root, model) {
            let _ = remove_folder(&root.join(model.folder));
        }
    }
}

fn download(root: &Path, tier: Tier, english: bool, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<(), Failure> {
    let engine = ENGINE.as_ref().ok_or(Failure::Unsupported)?;
    let total = missing_bytes(root, tier, english);
    let agent = agent("speech", TRANSFER_TIMEOUT);
    let mut done = 0;
    let mut step = |bytes: u64| {
        done += bytes;
        progress(done, total);
    };
    if let Some(source) = engine.archive.as_ref().filter(|_| !engine_ready(root, engine)) {
        let dir = root.join(ENGINE_FOLDER);
        fs::create_dir_all(&dir).map_err(Failure::Disk)?;
        let archive = dir.join(ARCHIVE);
        fetch(&agent, &source.url(), &archive, source.sha256, &mut step, cancel)?;
        let unpacked = unpack(&archive, engine.files(), &dir);
        fs::remove_file(&archive).map_err(Failure::Disk)?;
        unpacked.map_err(Failure::Disk)?;
    }
    for model in tier.models(english) {
        let dir = root.join(model.folder);
        fs::create_dir_all(&dir).map_err(Failure::Disk)?;
        for item in model.files.iter().filter(|item| !present(&dir.join(item.name), item.bytes)) {
            fetch(&agent, &model.url(item), &dir.join(item.name), item.sha256, &mut step, cancel)?;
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

fn model_ready(root: &Path, model: &Model) -> bool {
    model.files.iter().all(|item| present(&root.join(model.folder).join(item.name), item.bytes))
}

fn present(path: &Path, bytes: u64) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.len() == bytes)
}
