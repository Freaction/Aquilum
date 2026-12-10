use super::*;
use super::moves::free;
use crate::bases::links::{after, qualified};
use crate::files::attachments::resolve_attachments_impl;
use crate::files::rename::unchanged;
use crate::search::wiki::LinkRewrite;
use crate::progress;
use crate::search::fields::note_fields;
use crate::search::fields::value::FieldKind;
use crate::search::paths::{is_note, relative_slash_path, slash_path, strip_root};
use crate::search::wiki::parser::attachments;
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

pub(super) fn across(core: &Core, vault: &Vault, destination: &Vault, notes: &[PathBuf], targets: &[PathBuf]) -> Result<Value, String> {
    for target in targets {
        free(destination, target)?;
    }
    let moving: HashSet<String> = notes.iter().map(|note| vault.relative(note)).collect();
    let files = embedded(vault, notes);
    let taken = |file: &&String| {
        let (from, to) = (vault.root.join(file), destination.root.join(file));
        to.exists() && progress::key(&from).ok() != progress::key(&to).ok()
    };
    if let Some(file) = files.iter().find(taken) {
        return Err(format!("В базе назначения уже есть другой файл: {file}"));
    }
    let shared = shared(vault, &moving, &files);
    let moves = notes.iter().cloned().zip(targets.iter().cloned()).collect::<Vec<_>>();
    let rewrites = core.plan_moves(Some(&vault.root), &moves);
    unchanged(&rewrites).map_err(|error| error.to_string())?;
    for (note, target) in notes.iter().zip(targets) {
        gate::move_across(core, note, target).map_err(|error| error.to_string())?;
    }
    let (mut moved, mut copied) = (Vec::new(), Vec::new());
    for file in files {
        let (from, to) = (vault.root.join(&file), destination.root.join(&file));
        if !to.exists() {
            free(destination, &to)?;
            if shared.contains(&file) {
                gate::copy(core, &from, &to).map_err(|error| error.to_string())?;
                copied.push(file);
            } else {
                gate::move_across(core, &from, &to).map_err(|error| error.to_string())?;
                moved.push(file);
            }
        }
        core.carry_position(&destination.root, &to).map_err(|error| error.to_string())?;
    }
    let rewrites = rewrites.into_iter().map(|rewrite| LinkRewrite { path: after(&moves, &rewrite.path), ..rewrite }).collect();
    let bases = core.bases();
    let updated = gate::rewrite(core, rewrites)
        .iter()
        .map(|path| qualified(&bases, &vault.root, path, |base| relative_slash_path(base, path)))
        .collect::<Vec<_>>();
    Ok(json!({
        "moved": targets.iter().map(|target| destination.relative(target)).collect::<Vec<_>>(),
        "workspace": destination.root.to_string_lossy(),
        "updatedLinks": updated,
        "files": { "moved": moved, "copied": copied },
    }))
}

fn embedded(vault: &Vault, notes: &[PathBuf]) -> BTreeSet<String> {
    notes
        .iter()
        .flat_map(|note| {
            let text = std::fs::read_to_string(note).unwrap_or_default();
            let names = attachments(&text);
            let found = resolve_attachments_impl(&vault.root, note.parent().unwrap_or(&vault.root), names.clone());
            let embeds = names.into_iter().zip(found).filter_map(|(name, found)| found.or_else(|| vault.root.join(&name).is_file().then(|| name.replace('\\', "/"))));
            let fields = note_fields(&text)
                .into_iter()
                .filter(|field| field.kind == FieldKind::Text)
                .map(|field| vault.root.join(field.text.trim()))
                .filter(|path| path.is_file() && !is_note(path))
                .filter_map(|path| strip_root(&vault.root, &path).map(slash_path));
            embeds.chain(fields).collect::<Vec<_>>()
        })
        .collect()
}

fn shared(vault: &Vault, moving: &HashSet<String>, files: &BTreeSet<String>) -> HashSet<String> {
    let names: Vec<(&String, &str)> = files.iter().map(|file| (file, file.rsplit('/').next().unwrap_or(file))).collect();
    let mut shared = HashSet::new();
    for note in vault.markdown_files().filter(|note| !moving.contains(&vault.relative(note))) {
        let Ok(text) = std::fs::read_to_string(&note) else { continue };
        shared.extend(names.iter().filter(|(_, name)| text.contains(name)).map(|(file, _)| (*file).clone()));
        if shared.len() == names.len() {
            break;
        }
    }
    shared
}
