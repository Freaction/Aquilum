use std::path::Path;

use walkdir::WalkDir;

use super::document::{hash_bytes, text_from_bytes};
use super::rebase;
use crate::markdown::reader_link::{books, encode};
use crate::search::analyzer::frontmatter::{bounds, unquote};
use crate::search::paths::{is_note, markdown_files, slash_path, strip_root};
use crate::search::wiki::LinkRewrite;

pub(crate) fn plan(root: &Path, from: &Path, to: &Path) -> Vec<LinkRewrite> {
    let moves_a_file = WalkDir::new(from).into_iter().filter_map(Result::ok).any(|entry| entry.file_type().is_file() && !is_note(entry.path()));
    if !moves_a_file {
        return Vec::new();
    }
    markdown_files(root).filter_map(|note| rewrite(root, &note, from, to)).collect()
}

fn rewrite(root: &Path, note: &Path, from: &Path, to: &Path) -> Option<LinkRewrite> {
    let bytes = std::fs::read(note).ok()?;
    let original_hash = hash_bytes(&bytes);
    let text = text_from_bytes(bytes).ok()?;
    let moved = |value: &str| Some(slash_path(strip_root(root, &rebase(&root.join(value), from, to)?)?));
    let mut changes = Vec::new();
    if let Some(found) = bounds(&text) {
        let mut at = found.yaml.start;
        for line in text[found.yaml].split_inclusive('\n') {
            if let Some((_, raw)) = line.split_once(':') {
                let value = raw.trim();
                let start = at + line.len() - raw.trim_start().len();
                let inner = unquote(value);
                let quote = if inner == value { "" } else { &value[..1] };
                if let Some(new) = moved(&inner).filter(|_| !inner.is_empty()) {
                    changes.push((start..start + value.len(), format!("{quote}{new}{quote}")));
                }
            }
            at += line.len();
        }
    }
    changes.extend(books(&text).into_iter().filter_map(|(range, book)| Some((range, encode(&moved(&book)?)))));
    if changes.is_empty() {
        return None;
    }
    changes.sort_by_key(|(range, _)| range.start);
    Some(LinkRewrite { path: note.to_path_buf(), original_hash, changes })
}

#[cfg(test)]
#[path = "references_tests.rs"]
mod tests;
