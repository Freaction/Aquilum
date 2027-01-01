use super::workspace::requested_vault;
use super::{optional_text, tool, workspace_property};
use crate::app_core::Core;
use crate::files::attachments::resolve_attachments_impl;
use crate::mcp::vault::Vault;
use crate::search::paths::{canonical_path, has_extension, is_hidden, strip_root};
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

const IMAGE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];

pub fn definitions() -> Vec<Value> {
    vec![tool(
        "export_image",
        "Получить картинку из базы знаний. Байты в JSON не передаются. path — путь от корня базы или имя файла из ссылки ![[…]]. В ответе path — путь от корня базы, mimeType и size. На Android внешний API добавляет uri: content:// ссылку с временным правом чтения только для вызвавшего приложения; файл читают через ContentResolver. В MCP на компьютере в ответе file — полный путь, который локальный вызывающий может открыть. Нужно право чтения. Принимаются png, jpg, jpeg, gif, webp, bmp и svg.",
        json!({
            "path": { "type": "string", "description": "Путь картинки от корня базы, например «Files/схема.png», или имя файла «схема.png», если оно в базе однозначно" },
            "workspace": workspace_property(),
        }),
        &["path"],
    )]
}

pub fn call(core: &Core, name: &str, arguments: &Value) -> Option<Result<Value, String>> {
    (name == "export_image").then(|| export_image(core, arguments))
}

fn export_image(core: &Core, arguments: &Value) -> Result<Value, String> {
    let vault = requested_vault(core, arguments)?;
    let requested = image_path(arguments)?;
    let path = locate(&vault, &requested)?;
    let root = canonical_path(&vault.root);
    let relative = crate::search::paths::relative_slash_path(&root, &path);
    if is_hidden(&root, &path) {
        return Err(format!(
            "Служебные папки базы недоступны для картинок: {relative}"
        ));
    }
    if !has_extension(&path, &IMAGE_EXTENSIONS) {
        return Err(format!(
            "Это не картинка поддерживаемого формата ({}): {relative}",
            IMAGE_EXTENSIONS.join(", ")
        ));
    }
    let metadata =
        fs::metadata(&path).map_err(|error| format!("Не удалось прочитать {relative}: {error}"))?;
    if !metadata.is_file() {
        return Err(format!("Это не файл: {relative}"));
    }
    check_image(&path, &relative)?;
    Ok(json!({
        "path": relative,
        "file": path.to_string_lossy(),
        "mimeType": mime_type(&path),
        "size": metadata.len(),
        "workspace": root.to_string_lossy(),
    }))
}

fn image_path(arguments: &Value) -> Result<String, String> {
    optional_text(arguments, "path").ok_or_else(|| {
        let given = arguments
            .as_object()
            .map(|fields| fields.keys().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        if given.is_empty() {
            "Не заполнен аргумент «path»: аргументов не передано вовсе".to_owned()
        } else {
            format!(
                "Не заполнен аргумент «path»; переданы: {}",
                given.join(", ")
            )
        }
    })
}

fn locate(vault: &Vault, input: &str) -> Result<PathBuf, String> {
    let direct = vault.file_path(input)?;
    if direct.is_file() {
        return inside(vault, direct);
    }
    if !input.contains(['/', '\\']) {
        match named(vault, input) {
            Ok(Some(found)) => return inside(vault, vault.root.join(found)),
            Ok(None) => {}
            Err(error) => return Err(error),
        }
        if let Some(resolved) =
            resolve_attachments_impl(&vault.root, &vault.root, vec![input.to_owned()])
                .into_iter()
                .next()
                .flatten()
        {
            return inside(vault, vault.root.join(resolved));
        }
    }
    Err(format!("Картинка не найдена: {input}"))
}

fn named(vault: &Vault, name: &str) -> Result<Option<String>, String> {
    let wanted = name.to_lowercase();
    let mut matches = walkdir::WalkDir::new(&vault.root)
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0 || !crate::search::paths::is_hidden_name(entry.file_name())
        })
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(&wanted)
        })
        .filter(|entry| has_extension(entry.path(), &IMAGE_EXTENSIONS))
        .map(|entry| vault.relative(entry.path()))
        .collect::<Vec<_>>();
    matches.sort();
    matches.dedup();
    match matches.len() {
        0 => Ok(None),
        1 => Ok(matches.pop()),
        _ => Err(format!(
            "Несколько картинок с таким именем, укажите путь: {}",
            matches.join(", ")
        )),
    }
}

fn inside(vault: &Vault, path: PathBuf) -> Result<PathBuf, String> {
    let canonical = canonical_path(&path);
    let root = canonical_path(&vault.root);
    if strip_root(&root, &canonical).is_none() {
        return Err(format!("Путь вне базы знаний: {}", path.to_string_lossy()));
    }
    if !canonical.is_file() {
        return Err(format!("Картинка не найдена: {}", vault.relative(&path)));
    }
    Ok(canonical)
}

fn check_image(path: &Path, relative: &str) -> Result<(), String> {
    let vector = has_extension(path, &["svg"]);
    let bytes = if vector {
        fs::read(path).map_err(|error| format!("Не удалось прочитать {relative}: {error}"))?
    } else {
        let mut file = fs::File::open(path)
            .map_err(|error| format!("Не удалось прочитать {relative}: {error}"))?;
        let mut header = vec![0; 32];
        let read = file
            .read(&mut header)
            .map_err(|error| format!("Не удалось прочитать {relative}: {error}"))?;
        header.truncate(read);
        header
    };
    let fits = if vector {
        is_svg(&bytes)
    } else {
        is_raster(&bytes)
    };
    if fits {
        return Ok(());
    }
    let expected = if vector {
        "SVG".to_owned()
    } else {
        "PNG, JPEG, GIF, WebP или BMP".to_owned()
    };
    Err(format!(
        "Содержимое файла {relative} — не картинка {expected}"
    ))
}

fn is_raster(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
        || is_bmp(bytes)
}

fn is_bmp(bytes: &[u8]) -> bool {
    let header = bytes
        .get(14..18)
        .and_then(|field| field.try_into().ok())
        .map(u32::from_le_bytes);
    bytes.starts_with(b"BM") && matches!(header, Some(12 | 16 | 40 | 52 | 56 | 64 | 108 | 124))
}

fn is_svg(bytes: &[u8]) -> bool {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| roxmltree::Document::parse_with_options(text, options).ok())
        .is_some_and(|document| document.root_element().tag_name().name() == "svg")
}

fn mime_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}
