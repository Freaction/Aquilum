use super::{announce, edit, paths_changed, NoteMove, Relocation};
use crate::app_core::Core;
use crate::files::entries::rename_file_impl;
use crate::files::error::FileCommandError;
use crate::files::models::FileRenameResult;
use crate::files::rename::{rename_with_links, renamed};
use crate::history::Source;
use crate::search::paths::is_note;
use crate::search::wiki::LinkRewrite;
use std::path::{Path, PathBuf};
use uuid::Uuid;
use walkdir::WalkDir;

pub fn rename(core: &Core, from: &Path, to: &Path) -> Result<FileRenameResult, FileCommandError> {
    let root = core.root_of(from);
    let (rewrites, relocation) = relocating(core, from, to, || rename_with_links(core, root.as_deref(), from, to))?;
    let rewritten = rewrite(core, rewrites);
    let mut changed = vec![from.to_path_buf(), to.to_path_buf()];
    changed.extend(rewritten.iter().cloned());
    announce(core, relocation);
    paths_changed(core, changed);
    Ok(FileRenameResult { updated_paths: rewritten })
}

pub fn rename_base(core: &Core, base: Uuid, from: &Path, to: &Path) -> Result<Vec<PathBuf>, FileCommandError> {
    let rewrites = renamed(from, to, core.plan_base_rename(from, to))?;
    if let Err(error) = core.ui_state.move_workspace(base, to) {
        let _ = rename_file_impl(to, from);
        return Err(FileCommandError::Task { message: format!("{error:?}") });
    }
    let rewritten = rewrite(core, rewrites);
    paths_changed(core, rewritten.clone());
    Ok(rewritten)
}

pub fn rewrite(core: &Core, rewrites: Vec<LinkRewrite>) -> Vec<PathBuf> {
    rewrites
        .into_iter()
        .filter(|rewrite| {
            edit(core, &rewrite.path, &rewrite.changes, Some(&rewrite.original_hash), Source::Links, None)
                .map_err(|error| eprintln!("[aquilum:files] ссылки в {} не переписаны: {error}", rewrite.path.display()))
                .is_ok()
        })
        .map(|rewrite| rewrite.path)
        .collect()
}

pub fn move_across(core: &Core, from: &Path, to: &Path) -> Result<(), FileCommandError> {
    let ((), relocation) = relocating(core, from, to, || rename_file_impl(from, to))?;
    announce(core, relocation);
    paths_changed(core, vec![from.to_path_buf(), to.to_path_buf()]);
    Ok(())
}

fn relocating<T>(
    core: &Core,
    from: &Path,
    to: &Path,
    run: impl FnOnce() -> Result<T, FileCommandError>,
) -> Result<(T, Relocation), FileCommandError> {
    let notes = notes_under(from);
    let done = run()?;
    let relocation = relocated(&notes, from, to);
    for step in &relocation.moves {
        core.history.moved(&|| core.known_roots(), Path::new(&step.from), Path::new(&step.to));
    }
    Ok((done, relocation))
}

pub(super) fn notes_under(path: &Path) -> Vec<PathBuf> {
    WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file() && is_note(entry.path()))
        .map(|entry| entry.into_path())
        .collect()
}

pub(super) fn relocated(notes: &[PathBuf], from: &Path, to: &Path) -> Relocation {
    let moves = notes
        .iter()
        .filter_map(|note| {
            let target = crate::files::rebase(note, from, to)?;
            Some(NoteMove {
                from: note.to_string_lossy().into_owned(),
                to: target.to_string_lossy().into_owned(),
            })
        })
        .collect();
    Relocation {
        moves,
        removed: Vec::new(),
    }
}
