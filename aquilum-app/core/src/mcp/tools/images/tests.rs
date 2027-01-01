use super::*;
use crate::app_core::CoreEvent;
use crate::mcp::tools::call;
use crate::search::paths::canonical_path;
use serde_json::json;
use std::sync::Arc;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfirst";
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
    fs::create_dir_all(vault.join("Files")).unwrap();
    fs::write(vault.join("Files/схема.png"), PNG).unwrap();
    fs::write(outside.join("secret.png"), PNG).unwrap();
    let core = Core::open(&data, Arc::new(|_: CoreEvent| {}));
    core.ui_state
        .resolve_workspace(&vault.to_string_lossy(), 0)
        .unwrap();
    core.search.prepare(&vault.to_string_lossy()).unwrap();
    Setup {
        core,
        vault,
        outside,
        _directory: directory,
    }
}

impl Setup {
    fn export(&self, path: &str) -> Result<Value, String> {
        call(&self.core, "export_image", &json!({ "path": path }))
    }

    fn configure(&self, change: impl FnOnce(&mut crate::settings::models::AppConfig)) {
        let mut config = self.core.settings.get_config();
        change(&mut config);
        self.core.settings.update_config(config).unwrap();
    }
}

#[test]
fn returns_a_readable_path_without_image_bytes() {
    let setup = setup();
    let reply = setup.export("Files/схема.png").unwrap();
    assert_eq!(reply["path"], "Files/схема.png");
    assert_eq!(reply["mimeType"], "image/png");
    assert_eq!(reply["size"], PNG.len() as u64);
    assert_eq!(fs::read(reply["file"].as_str().unwrap()).unwrap(), PNG);
    let text = reply.to_string();
    assert!(!text.contains("base64"), "{text}");
    assert!(reply.get("bytes").is_none());
    assert!(reply.get("data").is_none());
    assert!(reply.get("content").is_none());
}

#[test]
fn a_bare_name_from_a_note_link_is_enough_when_unique() {
    let setup = setup();
    let reply = setup.export("схема.png").unwrap();
    assert_eq!(reply["path"], "Files/схема.png");
}

#[test]
fn another_workspace_can_be_addressed() {
    let setup = setup();
    let other = setup.outside.join("Другая");
    fs::create_dir_all(other.join("Files")).unwrap();
    fs::write(other.join("Files/план.png"), PNG).unwrap();
    setup
        .core
        .ui_state
        .resolve_workspace(&other.to_string_lossy(), 0)
        .unwrap();

    let reply = call(
        &setup.core,
        "export_image",
        &json!({ "path": "Files/план.png", "workspace": "Другая" }),
    )
    .unwrap();
    assert_eq!(reply["path"], "Files/план.png");
    assert!(other.join("Files/план.png").is_file());
    assert_eq!(fs::read(reply["file"].as_str().unwrap()).unwrap(), PNG);
}

#[test]
fn reading_does_not_need_write_permission() {
    let setup = setup();
    setup.configure(|config| config.mcp.allow_write = false);
    assert_eq!(
        setup.export("Files/схема.png").unwrap()["path"],
        "Files/схема.png"
    );
}

#[test]
fn every_shown_format_is_accepted() {
    let setup = setup();
    let mut bmp = b"BM".to_vec();
    bmp.resize(14, 0);
    bmp.extend(40u32.to_le_bytes());
    let samples: [(&str, &[u8], &str); 7] = [
        ("a.png", PNG, "image/png"),
        ("a.jpg", &[0xff, 0xd8, 0xff, 0xe0], "image/jpeg"),
        ("a.jpeg", &[0xff, 0xd8, 0xff, 0xe1], "image/jpeg"),
        ("a.gif", b"GIF89a....", "image/gif"),
        ("a.webp", b"RIFF\0\0\0\0WEBPVP8 ", "image/webp"),
        ("a.bmp", &bmp, "image/bmp"),
        ("a.svg", SVG, "image/svg+xml"),
    ];
    for (name, bytes, mime) in samples {
        fs::write(setup.vault.join("Files").join(name), bytes).unwrap();
        let reply = setup.export(&format!("Files/{name}")).unwrap();
        assert_eq!(reply["mimeType"], mime, "{name}");
        assert_eq!(reply["size"], bytes.len() as u64, "{name}");
    }
}

#[test]
fn bad_requests_return_no_file() {
    let setup = setup();
    fs::write(setup.vault.join("Files/note.md"), "текст").unwrap();
    fs::write(setup.vault.join("Files/fake.png"), b"just text").unwrap();
    fs::create_dir_all(setup.vault.join(".trash")).unwrap();
    fs::write(setup.vault.join(".trash/hidden.png"), PNG).unwrap();
    fs::create_dir_all(setup.vault.join("Other")).unwrap();
    fs::write(setup.vault.join("Other/схема.png"), PNG).unwrap();

    for path in [
        "Files/missing.png",
        "Files/note.md",
        "Files/fake.png",
        "../outside/secret.png",
        setup.outside.join("secret.png").to_string_lossy().as_ref(),
        ".trash/hidden.png",
        "схема.png",
        "",
    ] {
        assert!(setup.export(path).is_err(), "{path}");
    }
    assert!(call(
        &setup.core,
        "export_image",
        &json!({ "note": "Files/схема.png" })
    )
    .is_err());
    assert!(setup.export("Files/схема.png").is_ok());
}

#[cfg(unix)]
#[test]
fn a_linked_file_cannot_lead_outside() {
    let setup = setup();
    std::os::unix::fs::symlink(
        setup.outside.join("secret.png"),
        setup.vault.join("Files/link.png"),
    )
    .unwrap();
    assert!(setup.export("Files/link.png").is_err());
}
