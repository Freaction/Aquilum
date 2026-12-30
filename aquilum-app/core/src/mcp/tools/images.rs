use super::super::vault::Vault;
use super::workspace::requested_vault;
use super::{content, optional_text, require_write, text, tool, workspace_property};
use crate::app_core::Core;
use crate::files::attachments::{attachments_dir, IMAGE_EXTENSIONS};
use crate::files::error::FileCommandError;
use crate::files::gate;
use crate::search::paths::{canonical_path, has_extension, is_hidden, strip_root};
use crate::search::wiki::{parser, target};
use serde_json::{json, Value};
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

const SIZE_LIMIT: u64 = 128 * 1024 * 1024;
const FORBIDDEN: &str = r#"<>:"/\|?*#"#;

pub type ContentOpener<'a> = &'a mut dyn FnMut(&str) -> std::io::Result<fs::File>;

pub fn definitions() -> Vec<Value> {
    vec![tool(
        "import_image",
        "Скопировать картинку в базу знаний по пути к файлу: сами байты в вызове не передаются. Принимаются png, jpg, jpeg, gif, webp, bmp и svg, не больше 128 МБ. Исходный файл не меняется. Возвращает path — путь от корня базы для ссылки ![[path]] — и created. Если такой файл с тем же содержимым уже есть, вернётся его путь и created=false; если содержимое другое, вызов вернёт ошибку и ничего не перезапишет.",
        json!({
            "name": { "type": "string", "description": "Имя файла в базе вместе с расширением, например «схема.png»" },
            "path": { "type": "string", "description": "Полный путь к файлу картинки, который может прочитать Aquilum. На Android для файла из закрытой папки другого приложения — content:// URI, на который Aquilum (com.dmitriy.aquilum) выдано право чтения через grantUriPermission" },
            "folder": { "type": "string", "description": "Папка от корня базы, создаётся автоматически; «.» — корень базы. По умолчанию папка вложений из настроек Aquilum" },
            "workspace": workspace_property(),
        }),
        &["name", "path"],
    )]
}

pub fn call(core: &Core, name: &str, arguments: &Value, content: Option<ContentOpener>) -> Option<Result<Value, String>> {
    (name == "import_image").then(|| import_image(core, arguments, content))
}

fn import_image(core: &Core, arguments: &Value, opener: Option<ContentOpener>) -> Result<Value, String> {
    require_write(core)?;
    let vault = requested_vault(core, arguments)?;
    let name = file_name(&text(arguments, "name")?)?;
    let source = content(arguments, "path")?;
    let folder = destination(core, &vault, arguments)?;
    let path = folder.join(&name);
    let relative = vault.relative(&path);
    if is_hidden(&vault.root, &path) {
        return Err(format!("Служебные папки базы недоступны для картинок: {relative}"));
    }
    if parser::attachments(&format!("![[{relative}]]")) != [relative.as_str()] || target::base_part(&relative).is_some() {
        return Err(format!("Такой путь нельзя вставить ссылкой ![[…]]: {relative}"));
    }
    let bytes = read_source(source.trim(), opener)?;
    check_image(&name, &source, &bytes)?;
    let created = store(core, &folder, &path, &relative, &bytes)?;
    Ok(json!({ "path": relative, "workspace": vault.root.to_string_lossy(), "created": created }))
}

fn file_name(name: &str) -> Result<String, String> {
    if name.contains(['/', '\\']) {
        return Err("Имя файла не должно содержать разделители пути — папку передайте аргументом folder".to_owned());
    }
    if let Some(symbol) = name.chars().find(|symbol| FORBIDDEN.contains(*symbol) || symbol.is_control()) {
        return Err(format!("Недопустимый символ «{}» в имени файла: {name}", symbol.escape_debug()));
    }
    if !has_extension(Path::new(name), &IMAGE_EXTENSIONS) {
        return Err(format!("Имя файла должно оканчиваться расширением картинки ({}): {name}", IMAGE_EXTENSIONS.join(", ")));
    }
    Ok(name.to_owned())
}

fn destination(core: &Core, vault: &Vault, arguments: &Value) -> Result<PathBuf, String> {
    if arguments.get("folder").is_some_and(|folder| !folder.is_null() && !folder.is_string()) {
        return Err("Аргумент «folder» должен быть строкой".to_owned());
    }
    let folder = match optional_text(arguments, "folder") {
        None => attachments_dir(&core.settings.get_config().files.folder, &vault.root, None),
        Some(folder) if matches!(folder.as_str(), "." | "./" | "/") => vault.root.clone(),
        Some(folder) => vault.folder(&folder)?,
    };
    let existing = folder.ancestors().find(|ancestor| fs::symlink_metadata(ancestor).is_ok());
    if existing.is_none_or(|ancestor| strip_root(&canonical_path(&vault.root), &canonical_path(ancestor)).is_none()) {
        return Err(format!("Путь вне базы знаний: {}", folder.display()));
    }
    Ok(folder)
}

fn read_source(source: &str, opener: Option<ContentOpener>) -> Result<Vec<u8>, String> {
    let unreadable = |error: std::io::Error| match error.kind() {
        ErrorKind::NotFound => format!("Файл не найден: {source}"),
        _ => format!("Не удалось прочитать файл {source}: {error}"),
    };
    let file = if has_scheme(source, "content://") {
        let open = opener.ok_or_else(|| format!("Ссылки content:// читаются только через API для приложений на Android: {source}"))?;
        open(source).map_err(|error| format!("Не удалось прочитать {source}: {error}"))?
    } else {
        let path = local_path(source)?;
        if !fs::metadata(&path).map_err(unreadable)?.is_file() {
            return Err(format!("Это не файл: {source}"));
        }
        fs::File::open(&path).map_err(unreadable)?
    };
    let too_large = || format!("Картинка больше {} МБ: {source}", SIZE_LIMIT / 1024 / 1024);
    let expected = file.metadata().map_or(0, |metadata| metadata.len());
    if expected > SIZE_LIMIT {
        return Err(too_large());
    }
    let mut bytes = Vec::with_capacity(expected as usize);
    file.take(SIZE_LIMIT + 1).read_to_end(&mut bytes).map_err(unreadable)?;
    if bytes.len() as u64 > SIZE_LIMIT {
        return Err(too_large());
    }
    Ok(bytes)
}

fn has_scheme(source: &str, scheme: &str) -> bool {
    source.get(..scheme.len()).is_some_and(|head| head.eq_ignore_ascii_case(scheme))
}

fn local_path(source: &str) -> Result<PathBuf, String> {
    let path = if has_scheme(source, "file://") {
        url::Url::parse(source).ok().and_then(|url| url.to_file_path().ok())
    } else {
        Some(PathBuf::from(source)).filter(|path| path.is_absolute())
    };
    path.ok_or_else(|| format!("Нужен полный путь к файлу картинки: {source}"))
}

fn check_image(name: &str, source: &str, bytes: &[u8]) -> Result<(), String> {
    let vector = has_extension(Path::new(name), &["svg"]);
    let fits = if vector { is_svg(bytes) } else { is_raster(bytes) };
    if fits {
        return Ok(());
    }
    let expected = if vector { "SVG".to_owned() } else { "PNG, JPEG, GIF, WebP или BMP".to_owned() };
    Err(format!("Содержимое файла {source} — не картинка {expected}"))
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
    let header = bytes.get(14..18).and_then(|field| field.try_into().ok()).map(u32::from_le_bytes);
    bytes.starts_with(b"BM") && matches!(header, Some(12 | 16 | 40 | 52 | 56 | 64 | 108 | 124))
}

fn is_svg(bytes: &[u8]) -> bool {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| roxmltree::Document::parse_with_options(text, options).ok())
        .is_some_and(|document| document.root_element().tag_name().name() == "svg")
}

fn store(core: &Core, folder: &Path, path: &Path, relative: &str, bytes: &[u8]) -> Result<bool, String> {
    if fs::symlink_metadata(path).is_ok() {
        return same_file(path, relative, bytes);
    }
    fs::create_dir_all(folder).map_err(|error| format!("Не удалось создать папку для {relative}: {error}"))?;
    match gate::create_binary(core, path, bytes) {
        Ok(_) => Ok(true),
        Err(FileCommandError::AlreadyExists { .. }) => same_file(path, relative, bytes),
        Err(error) => Err(error.to_string()),
    }
}

fn same_file(path: &Path, relative: &str, bytes: &[u8]) -> Result<bool, String> {
    let same = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.len() == bytes.len() as u64)
        && fs::read(path).is_ok_and(|stored| stored == bytes);
    if same {
        Ok(false)
    } else {
        Err(format!("В базе уже есть другой файл с таким именем: {relative}"))
    }
}
