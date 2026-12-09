use super::common;
use crate::files::document::hash_bytes;
use crate::history::delta;
use crate::history::milestone::Source;
use crate::history::store::{system_time_from_ms, version_path, write_version};
use crate::text::content::splice;
use std::fs;
use std::path::Path;

fn full(dir: &Path, at: u64, device: &str, text: &str) -> String {
    let path = write_version(dir, device, Source::Me, system_time_from_ms(at), &text).unwrap();
    path.file_name().unwrap().to_string_lossy().into_owned()
}

fn child(dir: &Path, at: u64, device: &str, base: (&str, &str), text: &str) -> String {
    let path = version_path(dir, device, Source::Me, system_time_from_ms(at), delta::EXTENSION);
    let regions = delta::single(splice(&base.1, &text).unwrap());
    delta::write(&path, Some(base.0), &hash_bytes(text.as_bytes()), &regions, &text).unwrap();
    path.file_name().unwrap().to_string_lossy().into_owned()
}

fn meet(dir: &Path, ours: &str, theirs: &str) -> Option<String> {
    common(dir, ours.as_bytes(), theirs.as_bytes())
}

fn history() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn an_older_side_is_the_base_of_a_newer_one() {
    let dir = history();
    let start = full(dir.path(), 1000, "aaaa1111", "общее\n");
    child(dir.path(), 2000, "bbbb2222", (&start, "общее\n"), "общее\nс телефона\n");

    assert_eq!(meet(dir.path(), "общее\n", "общее\nс телефона\n").as_deref(), Some("общее\n"));
    assert_eq!(meet(dir.path(), "общее\nс телефона\n", "общее\n").as_deref(), Some("общее\n"));
}

#[test]
fn diverged_sides_meet_at_the_last_version_both_grew_from() {
    let dir = history();
    let start = full(dir.path(), 1000, "aaaa1111", "один\nдва\n");
    let next = child(dir.path(), 2000, "aaaa1111", (&start, "один\nдва\n"), "один\nдва\nтри\n");
    child(dir.path(), 3000, "aaaa1111", (&next, "один\nдва\nтри\n"), "ОДИН\nдва\nтри\n");
    child(dir.path(), 4000, "bbbb2222", (&next, "один\nдва\nтри\n"), "один\nдва\nТРИ\n");

    let base = meet(dir.path(), "ОДИН\nдва\nтри\n", "один\nдва\nТРИ\n");

    assert_eq!(base.as_deref(), Some("один\nдва\nтри\n"));
}

#[test]
fn a_side_the_history_never_saw_has_no_base() {
    let dir = history();
    full(dir.path(), 1000, "aaaa1111", "известно\n");

    assert_eq!(meet(dir.path(), "известно\n", "чужое\n"), None);
    assert_eq!(meet(dir.path(), "чужое\n", "известно\n"), None);
    assert_eq!(meet(tempfile::tempdir().unwrap().path(), "a", "b"), None);
}

#[test]
fn separate_beginnings_have_no_base() {
    let dir = history();
    full(dir.path(), 1000, "aaaa1111", "ноутбук\n");
    full(dir.path(), 2000, "bbbb2222", "телефон\n");

    assert_eq!(meet(dir.path(), "ноутбук\n", "телефон\n"), None);
}

#[test]
fn a_chain_with_a_missing_link_is_not_trusted() {
    let dir = history();
    let start = full(dir.path(), 1000, "aaaa1111", "основа\n");
    let middle = child(dir.path(), 2000, "aaaa1111", (&start, "основа\n"), "основа\nи ещё\n");
    child(dir.path(), 3000, "bbbb2222", (&middle, "основа\nи ещё\n"), "основа\nи ещё\nи телефон\n");
    fs::remove_file(dir.path().join(&middle)).unwrap();

    assert_eq!(meet(dir.path(), "основа\n", "основа\nи ещё\nи телефон\n"), None);
}

#[test]
fn a_chain_whose_base_changed_after_it_was_written_is_not_trusted() {
    let dir = history();
    let start = full(dir.path(), 1000, "aaaa1111", "основа\n");
    let edited = child(dir.path(), 2000, "aaaa1111", (&start, "основа\n"), "основа\nноутбук\n");
    child(dir.path(), 3000, "bbbb2222", (&edited, "основа\nноутбук\n"), "основа\nноутбук\nтелефон\n");
    let later = "основа\nноутбук дальше\n";
    let regions = delta::single(splice(&"основа\n", &later).unwrap());
    delta::write(&dir.path().join(&edited), Some(&start), &hash_bytes(later.as_bytes()), &regions, &later).unwrap();

    assert_eq!(meet(dir.path(), "основа\nноутбук дальше\n", "основа\nноутбук\nтелефон\n"), None);
}

#[test]
fn a_text_that_returned_to_an_older_wording_is_matched_by_its_latest_version() {
    let dir = history();
    let start = full(dir.path(), 1000, "aaaa1111", "А\n");
    let changed = child(dir.path(), 2000, "aaaa1111", (&start, "А\n"), "Б\n");
    child(dir.path(), 3000, "aaaa1111", (&changed, "Б\n"), "А\n");
    child(dir.path(), 4000, "bbbb2222", (&changed, "Б\n"), "Б\nс телефона\n");

    let base = meet(dir.path(), "А\n", "Б\nс телефона\n");

    assert_eq!(base.as_deref(), Some("Б\n"));
}
