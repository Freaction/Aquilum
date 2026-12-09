use super::apply::{create, present, remember, stage, upload, whole};
use super::cycle::{Facts, Vault};
use super::remote::RemoteFile;
use super::scan::{absolute, relative, service, stat, LocalFile, UNKNOWN};
use super::SyncError;
use crate::documents::conflict::{copy_stem, ConflictCause, ConflictReport, LocalMinute};
use crate::documents::io::{free_copy, write_copy};
use crate::documents::merge::{apply_edits, merge_external_change};
use crate::files::document::{hash_bytes, text_from_bytes};
use crate::files::gate;
use crate::history::service::common;
use crate::history::store::history_dir;
use crate::history::Source;
use crate::search::paths::{is_markdown, title};
use crate::text::content::{read_bytes, Content};
use std::fs;
use std::path::{Path, PathBuf};

const MERGE_LIMIT: u64 = 1024 * 1024;

struct Texts {
    base: String,
    theirs: String,
    ours: String,
    read: String,
}

pub fn mergeable(path: &str, size: u64) -> bool {
    size <= MERGE_LIMIT && is_markdown(Path::new(path)) && !service(path)
}

pub fn base_text(path: &str, content: &dyn Content) -> Option<String> {
    let len = content.byte_len();
    if !mergeable(path, len as u64) {
        return None;
    }
    text_from_bytes(read_bytes(content, 0..len).ok()?).ok()
}

pub fn resolve(vault: &Vault<'_>, facts: &Facts<'_>) -> Result<(), SyncError> {
    let remote = present(facts.remote)?;
    let path = absolute(vault.root, facts.path);
    let Some((ours, theirs)) = sides(vault, facts, &path, remote)? else {
        return keep_both(vault, facts, &path, &stage(&vault.net(), remote)?.open()?);
    };
    let history = history_dir(vault.root, &PathBuf::from_iter(facts.path.split('/')));
    let base = vault.records.base(facts.path)?.or_else(|| common(&history, &ours, &theirs));
    let read = hash_bytes(&ours);
    match (text_from_bytes(ours), text_from_bytes(theirs.clone()), base) {
        (Ok(ours), Ok(theirs), Some(base)) => merge(vault, facts, &path, remote, &Texts { base, theirs, ours, read }),
        (Ok(_), Ok(theirs), None) => keep_text(vault, facts, &path, &theirs),
        _ => keep_both(vault, facts, &path, &theirs.as_slice()),
    }
}

fn sides(vault: &Vault<'_>, facts: &Facts<'_>, path: &Path, remote: &RemoteFile) -> Result<Option<(Vec<u8>, Vec<u8>)>, SyncError> {
    if !facts.local.is_some_and(|local| mergeable(facts.path, local.size)) || !mergeable(facts.path, remote.size) {
        return Ok(None);
    }
    let mut theirs = Vec::new();
    vault.remote.download(remote, &mut theirs)?;
    whole(remote, theirs.len())?;
    Ok(Some((fs::read(path)?, theirs)))
}

fn merge(vault: &Vault<'_>, facts: &Facts<'_>, path: &Path, remote: &RemoteFile, texts: &Texts) -> Result<(), SyncError> {
    let merged = merge_external_change(&texts.base, &texts.theirs, &texts.ours);
    let text = apply_edits(&texts.ours, &merged.edits);
    let written = gate::write(vault.core, path, &text, Some(&texts.read), Source::External, None)?;
    if !merged.displaced.is_empty() {
        let report = ConflictReport { cause: ConflictCause::Displaced, synced_hash: None };
        let copy = write_copy(vault.core, path, &merged.displaced.join("\n"), report, vault.offset_seconds)?;
        copied(vault, facts.path, copy.as_deref(), "правки с двух сторон задели одни и те же строки, вытесненные строки сохранены в копии");
    }
    if text == texts.theirs {
        return remember(vault, facts.path, written.hash, &UNKNOWN, remote.clone(), Some(text));
    }
    let modified = stat(&fs::metadata(path)?)?.modified;
    let uploaded = vault.remote.upload(facts.path, &text, modified, Some(remote))?;
    remember(vault, facts.path, written.hash, &UNKNOWN, uploaded, Some(text))
}

fn keep_text(vault: &Vault<'_>, facts: &Facts<'_>, path: &Path, theirs: &str) -> Result<(), SyncError> {
    let report = ConflictReport { cause: ConflictCause::Unmerged, synced_hash: None };
    let copy = write_copy(vault.core, path, &theirs, report, vault.offset_seconds)?;
    keep_ours(vault, facts, copy, "изменился и здесь, и в облаке, общей версии нет ни в записях, ни в истории, версия из облака сохранена в копии")
}

fn copy_label(vault: &Vault<'_>, path: &Path) -> (String, String) {
    let label = copy_stem(&title(path), &LocalMinute::now(vault.offset_seconds), vault.core.history.device());
    let extension = path.extension().map(|extension| format!(".{}", extension.to_string_lossy())).unwrap_or_default();
    (label, extension)
}

pub fn set_aside(vault: &Vault<'_>, path: &str) -> Result<LocalFile, SyncError> {
    let from = absolute(vault.root, path);
    let (label, extension) = copy_label(vault, &from);
    let to = free_copy(&from, &label, &extension, |target| gate::move_across(vault.core, &from, target))?;
    copied(vault, path, Some(&to), "рядом файл с тем же именем в другом регистре, этот файл переименован в");
    let mut file = stat(&fs::metadata(&to)?)?;
    file.path = relative(vault.root, &to);
    Ok(file)
}

fn keep_both(vault: &Vault<'_>, facts: &Facts<'_>, path: &Path, theirs: &dyn Content) -> Result<(), SyncError> {
    let (label, extension) = copy_label(vault, path);
    let copy = free_copy(path, &label, &extension, |target| create(vault, service(facts.path), target, theirs, Source::External))?;
    keep_ours(vault, facts, Some(copy), "изменился и здесь, и в облаке, слить нельзя, версия из облака сохранена в копии")
}

fn keep_ours(vault: &Vault<'_>, facts: &Facts<'_>, copy: Option<PathBuf>, what: &str) -> Result<(), SyncError> {
    let sent = upload(&vault.net(), facts).inspect_err(|_| discard(copy.as_deref()))?;
    copied(vault, facts.path, copy.as_deref(), what);
    remember(vault, facts.path, sent.hash, present(facts.local)?, sent.remote, sent.base)
}

fn copied(vault: &Vault<'_>, path: &str, copy: Option<&Path>, what: &str) {
    if let Some(copy) = copy {
        vault.report(&format!("{path}: {what} {}", relative(vault.root, copy)));
    }
}

fn discard(copy: Option<&Path>) {
    if let Some(copy) = copy {
        let _ = fs::remove_file(copy);
    }
}
