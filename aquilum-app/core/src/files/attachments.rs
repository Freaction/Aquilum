use crate::search::wiki::target::ATTACHMENTS;
use crate::search::paths::{has_extension, is_hidden_name, is_visible_entry, slash_path};
use notify::event::ModifyKind;
use notify::{Event, EventKind};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use unicode_normalization::UnicodeNormalization;
use walkdir::WalkDir;

pub const IMAGE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];

pub const MEDIA_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif", "ico", "mp4", "webm", "ogv", "ogg",
    "mov", "m4v", "mkv",
];

pub const BOOK_EXTENSIONS: &[&str] = &["epub", "fb2", "mobi", "azw3", "azw", "prc", "pdf"];

pub fn normalize_folder(folder: &str, fallback: &str) -> String {
    let segments: Vec<&str> = folder
        .split(['/', '\\'])
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "." && *s != ".." && !s.contains(':'))
        .collect();
    if segments.is_empty() { fallback.to_owned() } else { segments.join("/") }
}

pub fn attachments_dir(folder: &str, workspace: &Path, beside: Option<&Path>) -> PathBuf {
    let local = folder.trim().split(['/', '\\']).next() == Some(".");
    let base = beside.filter(|beside| local && beside.starts_with(workspace)).unwrap_or(workspace);
    base.join(normalize_folder(folder, if local { "" } else { "Files" }).replace('/', std::path::MAIN_SEPARATOR_STR))
}

type Index = HashMap<String, Vec<String>>;

static INDEX: Mutex<Option<(PathBuf, Index)>> = Mutex::new(None);

fn attaches(path: &Path) -> bool {
    has_extension(path, ATTACHMENTS)
}

fn scan(root: &Path) -> Index {
    let mut index = Index::new();
    for entry in WalkDir::new(root)
        .into_iter()
        .filter_entry(is_visible_entry)
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() || !attaches(entry.path()) {
            continue;
        }
        let Ok(relative) = entry.path().strip_prefix(root) else {
            continue;
        };
        let relative = slash_path(relative);
        let name = key(&entry.file_name().to_string_lossy());
        index.entry(key(&relative)).or_default().push(relative.clone());
        index.entry(name).or_default().push(relative);
    }
    index
}

fn key(path: &str) -> String {
    path.trim()
        .replace(['\u{a0}', '\u{202f}'], " ")
        .nfc()
        .collect::<String>()
        .to_lowercase()
}

fn index() -> MutexGuard<'static, Option<(PathBuf, Index)>> {
    INDEX.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn forget_attachments() {
    *index() = None;
}

pub fn forget_attachments_if_touched(paths: &[PathBuf]) {
    if paths.iter().any(|path| may_hold_attachments(path)) {
        forget_attachments();
    }
}

pub fn forget_attachments_after(result: &notify::Result<Event>) {
    match result {
        Ok(event) if is_structural(&event.kind) => forget_attachments_if_touched(&event.paths),
        Ok(_) => {}
        Err(_) => forget_attachments(),
    }
}

fn is_structural(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
    )
}

fn may_hold_attachments(path: &Path) -> bool {
    !path.file_name().is_some_and(is_hidden_name) && (attaches(path) || path.extension().is_none() || path.is_dir())
}

fn closeness(candidate: &str, near: &str) -> usize {
    let folder = candidate.rsplit_once('/').map_or("", |(folder, _)| folder);
    folder.split('/').zip(near.split('/')).take_while(|(a, b)| key(a) == key(b)).count()
}

pub fn resolve_attachments_impl(root: &Path, near: &Path, names: Vec<String>) -> Vec<Option<String>> {
    let near = near.strip_prefix(root).map(slash_path).unwrap_or_default();
    let mut guard = index();
    if !matches!(guard.as_ref(), Some((cached, _)) if cached == root) {
        *guard = Some((root.to_path_buf(), scan(root)));
    }
    let Some((_, found)) = guard.as_ref() else {
        return Vec::new();
    };
    names
        .iter()
        .map(|name| {
            let candidates = found.get(&key(name))?;
            candidates.iter().max_by_key(|candidate| (closeness(candidate, &near), Reverse(candidate.matches('/').count()), Reverse(candidate.as_str()))).cloned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{attachments_dir, forget_attachments_if_touched, normalize_folder, resolve_attachments_impl};
    use std::fs;
    use std::path::Path;

    #[test]
    fn folder_setting_stays_inside_the_vault() {
        assert_eq!(normalize_folder(" a / ../b\\c: /", "Files"), "a/b");
        assert_eq!((normalize_folder("", "Files"), normalize_folder(" / ", "")), ("Files".into(), String::new()));
    }

    #[test]
    fn a_folder_starting_with_a_dot_lives_next_to_the_note() {
        let (root, note) = (Path::new("C:/vault"), Path::new("C:/vault/Flet"));
        assert_eq!(attachments_dir("./attachments", root, Some(note)), note.join("attachments"));
        assert_eq!(attachments_dir("./", root, Some(note)), note.join(""));
        assert_eq!(attachments_dir("./attachments", root, None), root.join("attachments"));
        assert_eq!(attachments_dir("./attachments", root, Some(Path::new("D:/elsewhere"))), root.join("attachments"));
        assert_eq!(attachments_dir("attachments", root, Some(note)), root.join("attachments"));
        assert_eq!(attachments_dir(".attachments", root, Some(note)), root.join(".attachments"));
        assert_eq!(attachments_dir("", root, Some(note)), root.join("Files"));
    }

    #[test]
    fn finds_an_attachment_by_bare_name_and_by_relative_path() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        fs::create_dir(root.join("Files")).unwrap();
        fs::write(root.join("Files").join("Pasted image 1.png"), b"x").unwrap();
        fs::write(root.join("Files").join("clip.mp4"), b"x").unwrap();
        fs::write(root.join("Note.md"), b"x").unwrap();
        fs::write(root.join("Files").join("Договор.PDF"), b"x").unwrap();

        let resolved = resolve_attachments_impl(
            root,
            root,
            vec![
                "Pasted image 1.png".to_owned(),
                "Files/clip.mp4".to_owned(),
                "Note.md".to_owned(),
                "договор.pdf".to_owned(),
            ],
        );

        assert_eq!(resolved[0].as_deref(), Some("Files/Pasted image 1.png"));
        assert_eq!(resolved[1].as_deref(), Some("Files/clip.mp4"));
        assert_eq!(resolved[2], None);
        assert_eq!(resolved[3].as_deref(), Some("Files/Договор.PDF"));
    }

    #[test]
    fn a_new_attachment_is_found_after_the_cache_is_told_about_it() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        fs::write(root.join("Note.md"), b"x").unwrap();
        assert_eq!(resolve_attachments_impl(root, root, vec!["new.png".to_owned()]), vec![None]);

        let added = root.join("new.png");
        fs::write(&added, b"x").unwrap();
        forget_attachments_if_touched(&[root.join("Note.md")]);
        forget_attachments_if_touched(&[added]);

        assert_eq!(
            resolve_attachments_impl(root, root, vec!["new.png".to_owned()]),
            vec![Some("new.png".to_owned())]
        );
    }

    #[test]
    fn the_same_name_resolves_to_the_attachment_next_to_the_note() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        for folder in ["Flet/attachments", "HilbNets/attachments", "HilbNets/Опыты/attachments"] {
            fs::create_dir_all(root.join(folder)).unwrap();
            fs::write(root.join(folder).join("image.png"), b"x").unwrap();
        }
        let name = || vec!["image.png".to_owned()];
        assert_eq!(resolve_attachments_impl(root, &root.join("Flet"), name()), vec![Some("Flet/attachments/image.png".to_owned())]);
        assert_eq!(resolve_attachments_impl(root, &root.join("HilbNets"), name()), vec![Some("HilbNets/attachments/image.png".to_owned())]);
        assert_eq!(resolve_attachments_impl(root, &root.join("HilbNets/Опыты"), name()), vec![Some("HilbNets/Опыты/attachments/image.png".to_owned())]);
    }

    const LINK: &str = "вложенные файлы/7cf4fd6066217977f20d9bb20c5d494b_MD5.jpg";

    fn vault_with(folder: &str) -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path().join(folder);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("7cf4fd6066217977f20d9bb20c5d494b_MD5.jpg"), b"x").unwrap();
        directory
    }

    #[test]
    fn a_path_with_a_space_in_the_folder_is_found() {
        let vault = vault_with("вложенные файлы");
        assert_eq!(resolve_attachments_impl(vault.path(), vault.path(), vec![LINK.to_owned()]), vec![Some(LINK.to_owned())]);
    }

    #[test]
    fn a_path_is_found_whatever_the_unicode_form_and_the_kind_of_space() {
        use super::UnicodeNormalization;
        let decomposed: String = "вложенные файлы".nfd().collect();
        let vault = vault_with(&decomposed);
        let found = resolve_attachments_impl(vault.path(), vault.path(), vec![LINK.to_owned(), LINK.replace(' ', "\u{a0}")]);
        assert!(found.iter().all(Option::is_some), "{found:?}");
        assert!(vault.path().join(found[0].as_deref().unwrap()).is_file());
    }
}
