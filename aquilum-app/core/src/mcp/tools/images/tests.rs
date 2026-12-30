use super::*;
use crate::app_core::CoreEvent;
use crate::files::attachments::resolve_attachments_impl;
use crate::mcp::tools::{call, call_with};
use std::sync::Arc;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfirst";
const OTHER_PNG: &[u8] = b"\x89PNG\r\n\x1a\nother";
const SVG: &[u8] = br#"<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd"><svg xmlns="http://www.w3.org/2000/svg"/>"#;

struct Setup {
    core: Arc<Core>,
    vault: PathBuf,
    outside: PathBuf,
    _directory: tempfile::TempDir,
}

impl Drop for Setup {
    fn drop(&mut self) {
        self.core.shutdown();
    }
}

fn setup() -> Setup {
    let directory = tempfile::tempdir().unwrap();
    let root = canonical_path(directory.path());
    let (vault, outside, data) = (root.join("База"), root.join("outside"), root.join("data"));
    for dir in [&vault, &outside, &data] {
        fs::create_dir_all(dir).unwrap();
    }
    let core = Core::open(&data, Arc::new(|_: CoreEvent| {}));
    core.ui_state.resolve_workspace(&vault.to_string_lossy(), 0).unwrap();
    core.search.prepare(&vault.to_string_lossy()).unwrap();
    fs::write(outside.join("source.bin"), PNG).unwrap();
    Setup { core, vault, outside, _directory: directory }
}

impl Setup {
    fn source(&self) -> PathBuf {
        self.outside.join("source.bin")
    }

    fn import(&self, name: &str) -> Result<Value, String> {
        call(&self.core, "import_image", &json!({ "name": name, "path": self.source() }))
    }

    fn import_into(&self, folder: &str, name: &str) -> Result<Value, String> {
        call(&self.core, "import_image", &json!({ "name": name, "path": self.source(), "folder": folder }))
    }

    fn configure(&self, change: impl FnOnce(&mut crate::settings::models::AppConfig)) {
        let mut config = self.core.settings.get_config();
        change(&mut config);
        self.core.settings.update_config(config).unwrap();
    }

    fn stored(&self) -> Vec<String> {
        let mut found: Vec<String> = walkdir::WalkDir::new(&self.vault)
            .into_iter()
            .flatten()
            .filter(|entry| entry.file_type().is_file() && !is_hidden(&self.vault, entry.path()))
            .map(|entry| crate::search::paths::relative_slash_path(&self.vault, entry.path()))
            .collect();
        found.sort();
        found
    }
}

#[test]
fn copies_the_image_into_the_attachments_folder_and_keeps_the_source() {
    let setup = setup();
    let lookup = || resolve_attachments_impl(&setup.vault, &setup.vault, vec!["легкий-пояс-редкий-i.png".to_owned()]);
    assert_eq!(lookup(), [None]);

    let reply = setup.import("легкий-пояс-редкий-i.png").unwrap();

    assert_eq!(reply["path"], "Files/легкий-пояс-редкий-i.png");
    assert_eq!(reply["created"], true);
    assert_eq!(fs::read(setup.vault.join("Files/легкий-пояс-редкий-i.png")).unwrap(), PNG);
    assert_eq!(fs::read(setup.source()).unwrap(), PNG);
    assert_eq!(lookup(), [Some("Files/легкий-пояс-редкий-i.png".to_owned())], "кэш вложений не сброшен");
}

#[test]
fn the_folder_comes_from_the_argument_or_the_settings() {
    let setup = setup();
    setup.configure(|config| config.files.folder = "Вложения/Картинки".to_owned());
    assert_eq!(setup.import("a.png").unwrap()["path"], "Вложения/Картинки/a.png");
    assert_eq!(setup.import_into("", "b.png").unwrap()["path"], "Вложения/Картинки/b.png");
    assert_eq!(setup.import_into("Игры/Иконки", "c.PNG").unwrap()["path"], "Игры/Иконки/c.PNG");
    assert_eq!(setup.import_into(".", "d.png").unwrap()["path"], "d.png");
    setup.configure(|config| config.files.folder = "./".to_owned());
    assert_eq!(setup.import("e.png").unwrap()["path"], "e.png");
}

#[test]
fn another_workspace_can_be_addressed() {
    let setup = setup();
    let other = setup.outside.join("Другая");
    fs::create_dir(&other).unwrap();
    setup.core.ui_state.resolve_workspace(&other.to_string_lossy(), 0).unwrap();

    let reply = call(&setup.core, "import_image", &json!({ "name": "a.png", "path": setup.source(), "workspace": "Другая" })).unwrap();

    assert_eq!(reply["path"], "Files/a.png");
    assert!(other.join("Files/a.png").is_file());
    assert!(setup.stored().is_empty());
}

#[test]
fn the_same_image_is_reused_and_a_different_one_is_refused() {
    let setup = setup();
    setup.import("a.png").unwrap();

    let again = setup.import("a.png").unwrap();
    assert_eq!((&again["path"], &again["created"]), (&json!("Files/a.png"), &json!(false)));

    fs::write(setup.source(), OTHER_PNG).unwrap();
    let error = setup.import("a.png").unwrap_err();
    assert!(error.contains("Files/a.png"), "{error}");
    assert_eq!(fs::read(setup.vault.join("Files/a.png")).unwrap(), PNG);
    assert_eq!(setup.stored(), ["Files/a.png"]);
}

#[test]
fn writing_needs_permission() {
    let setup = setup();
    setup.configure(|config| config.mcp.allow_write = false);
    assert!(setup.import("a.png").unwrap_err().contains("запрещено"));
    assert!(setup.stored().is_empty());
}

#[test]
fn every_shown_format_is_accepted() {
    let setup = setup();
    let mut bmp = b"BM".to_vec();
    bmp.resize(14, 0);
    bmp.extend(40u32.to_le_bytes());
    let samples: [(&str, &[u8]); 7] = [
        ("a.png", PNG),
        ("a.jpg", &[0xff, 0xd8, 0xff, 0xe0]),
        ("a.jpeg", &[0xff, 0xd8, 0xff, 0xe1]),
        ("a.gif", b"GIF89a...."),
        ("a.webp", b"RIFF\0\0\0\0WEBPVP8 "),
        ("a.bmp", &bmp),
        ("a.svg", SVG),
    ];
    for (name, bytes) in samples {
        fs::write(setup.source(), bytes).unwrap();
        assert_eq!(setup.import(name).unwrap()["path"], format!("Files/{name}"));
    }
}

#[test]
fn bad_requests_write_nothing() {
    let setup = setup();
    for name in ["a.pdf", "a.avif", "a", ".png", "../a.png", "dir/a.png", "a#b.png", "a|b.png", "a]].png", "._a.png"] {
        assert!(setup.import(name).is_err(), "{name}");
    }
    for folder in ["../outside", "/etc", ".aquilum", ".trash/x", "a#b"] {
        assert!(setup.import_into(folder, "a.png").is_err(), "{folder}");
    }
    for source in [setup.outside.join("missing.png"), setup.outside.clone(), PathBuf::from("relative.png"), PathBuf::from("content://app/1")] {
        assert!(call(&setup.core, "import_image", &json!({ "name": "a.png", "path": source })).is_err(), "{source:?}");
    }
    assert!(call(&setup.core, "import_image", &json!({ "name": "a.png", "note": setup.source() })).is_err());
    assert!(setup.import("a.svg").is_err());
    for bytes in [&b""[..], b"just text", b"BMW is a car maker, not an image", b"<html><svg/></html>"] {
        fs::write(setup.source(), bytes).unwrap();
        assert!(setup.import("a.png").is_err());
        assert!(setup.import("a.svg").is_err());
    }
    assert!(!setup.vault.join("Files").exists());
    assert!(setup.stored().is_empty());
}

#[test]
fn content_links_go_through_the_opener() {
    let setup = setup();
    let source = setup.source();
    let mut open = |uri: &str| match uri {
        "content://app/icon" => fs::File::open(&source),
        _ => Err(std::io::Error::new(ErrorKind::PermissionDenied, "нет доступа")),
    };
    let mut import = |uri: &str| call_with(&setup.core, "import_image", &json!({ "name": "a.png", "path": uri }), Some(&mut open));
    assert!(import("content://app/closed").unwrap_err().contains("нет доступа"));
    assert_eq!(import("content://app/icon").unwrap()["path"], "Files/a.png");

    let link = url::Url::from_file_path(&source).unwrap();
    let reply = call(&setup.core, "import_image", &json!({ "name": "b.png", "path": link.as_str() })).unwrap();
    assert_eq!(reply["path"], "Files/b.png");
}

#[cfg(unix)]
#[test]
fn a_linked_folder_cannot_lead_outside() {
    let setup = setup();
    std::os::unix::fs::symlink(&setup.outside, setup.vault.join("link")).unwrap();
    assert!(setup.import_into("link/inner", "a.png").is_err());
    assert!(!setup.outside.join("inner").exists());
}
