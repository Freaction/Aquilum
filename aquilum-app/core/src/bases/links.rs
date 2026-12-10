use super::{elsewhere, Elsewhere};
use crate::app_core::Core;
use crate::files::document::{hash_bytes, text_from_bytes};
use crate::files::rebase;
use crate::search::models::Backlink;
use crate::search::paths::{base_name, markdown_files, root_of, same_path, title};
use crate::search::wiki::parser::{extract, WikiLink};
use crate::search::wiki::target::{base_ranges, relative_target};
use crate::search::wiki::LinkRewrite;
use std::collections::BTreeSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

pub type Change = (Range<usize>, String);

pub fn retarget(bases: &[PathBuf], source: &Path, text: &str, link: &WikiLink, target: &Path) -> Option<Change> {
    let base = root_of(bases, target)?;
    let note = link.note_range.clone();
    let inner = base_ranges(&link.target).map_or(note.clone(), |(_, inner)| note.start + inner.start..note.start + inner.end);
    let written = &text[inner.clone()];
    if written.is_empty() {
        return None;
    }
    let pointer = relative_target(base, target, written.replace('\\', "/").contains('/'));
    let named = matches!(elsewhere(bases, &link.target), Some(Elsewhere::Base(named, _)) if named == *base);
    let home = root_of(bases, source).is_some_and(|home| home == base);
    let (range, new) = match (named, home) {
        (true, _) => (inner, pointer),
        (false, true) => (note, pointer),
        (false, false) => (note, format!("{}:{pointer}", base_name(bases, base)?)),
    };
    (text[range.clone()] != new).then_some((range, new))
}

pub fn requalify(before: &[PathBuf], after: &[PathBuf], link: &WikiLink) -> Option<Change> {
    let (name, _) = base_ranges(&link.target)?;
    let Some(Elsewhere::Base(old, _)) = elsewhere(before, &link.target) else { return None };
    let new = &after[before.iter().position(|root| *root == old)?];
    if matches!(elsewhere(after, &link.target), Some(Elsewhere::Base(now, _)) if now == *new) {
        return None;
    }
    let at = link.note_range.start;
    Some((at + name.start..at + name.end, base_name(after, new)?))
}

pub fn qualified(bases: &[PathBuf], home: &Path, path: &Path, local: impl FnOnce(&Path) -> String) -> String {
    let base = root_of(bases, path);
    let text = local(base.map_or(home, PathBuf::as_path));
    match base.filter(|base| !same_path(base, home)).and_then(|base| base_name(bases, base)) {
        Some(name) => format!("{name}:{text}"),
        None => text,
    }
}

pub fn plan(sources: impl IntoIterator<Item = PathBuf>, mut change: impl FnMut(&Path, &str, &WikiLink) -> Option<Change>) -> Vec<LinkRewrite> {
    sources
        .into_iter()
        .filter_map(|path| {
            let (original_hash, text) = read(&path)?;
            let changes = extract(&text).iter().filter_map(|link| change(&path, &text, link)).collect::<Vec<_>>();
            (!changes.is_empty()).then_some(LinkRewrite { path, original_hash, changes })
        })
        .collect()
}

pub fn after(moves: &[(PathBuf, PathBuf)], path: &Path) -> PathBuf {
    moves.iter().find(|(from, _)| same_path(from, path)).map_or_else(|| path.to_path_buf(), |(_, to)| to.clone())
}

pub fn notes(bases: &[PathBuf]) -> BTreeSet<PathBuf> {
    bases.iter().flat_map(|base| markdown_files(base)).collect()
}

fn read(path: &Path) -> Option<(String, String)> {
    let bytes = std::fs::read(path).ok()?;
    Some((hash_bytes(&bytes), text_from_bytes(bytes).ok()?))
}

impl Core {
    pub(crate) fn plan_moves(&self, home: Option<&Path>, moves: &[(PathBuf, PathBuf)]) -> Vec<LinkRewrite> {
        let bases = self.bases();
        plan(notes(&bases), |source, text, link| {
            let found = match home.filter(|home| root_of(&bases, source).is_some_and(|base| same_path(base, home))) {
                Some(home) => self.resolve_wiki_link(home, source, &link.target),
                None => self.resolve_elsewhere(&bases, source, &link.target),
            }?;
            let (source_after, found_after) = (after(moves, source), after(moves, &found));
            (source_after != source || found_after != found).then(|| retarget(&bases, &source_after, text, link, &found_after))?
        })
    }

    pub(crate) fn plan_base_rename(&self, from: &Path, to: &Path) -> Vec<LinkRewrite> {
        let before = self.bases();
        let after = before.iter().map(|root| rebase(root, from, to).unwrap_or_else(|| root.clone())).collect::<Vec<_>>();
        plan(notes(&before), |_, _, link| requalify(&before, &after, link))
    }

    pub(super) fn links_into(&self, bases: &[PathBuf], document: &Path) -> Vec<Backlink> {
        let home = root_of(bases, document).map_or(document, PathBuf::as_path);
        notes(bases)
            .into_iter()
            .filter_map(|source| Some((read(&source)?.1, source)))
            .flat_map(|(text, source)| {
                extract(&text)
                    .into_iter()
                    .filter(|link| self.resolve_elsewhere(bases, &source, &link.target).is_some_and(|found| same_path(&found, document)))
                    .map(|link| Backlink { path: source.to_string_lossy().into_owned(), title: qualified(bases, home, &source, |_| title(&source)), offset: link.offset_utf16 })
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rewrite_tests.rs"]
mod rewrite_tests;
