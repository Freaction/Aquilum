use std::path::{Path, PathBuf};

use aquilum_core::Core;
use aquilum_core::files::attachments::{attachments_dir, normalize_folder, resolve_attachments_impl};
use aquilum_core::files::gate;
use aquilum_core::search::wiki::target::is_attachment;
use aquilum_core::files::error::FileCommandError;

use crate::file_ops::{first_free, sanitize_file_name};

pub fn notes_dir(core: &Core, workspace: &Path) -> PathBuf {
    crate::paths::absolute(workspace, &normalize_folder(&core.settings.get_config().files.notes, ""))
}

fn split_name(name: &str, fallback_ext: &str) -> (String, String) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => {
            let ext = name[dot + 1..].to_lowercase();
            (name[..dot].to_owned(), if ext.is_empty() { fallback_ext.to_owned() } else { ext })
        }
        _ => (name.to_owned(), fallback_ext.to_owned()),
    }
}

#[derive(Clone, Copy)]
pub enum Source<'a> {
    Path(&'a Path),
    Bytes(&'a [u8], &'a str),
}

pub fn import(core: &Core, workspace: &Path, beside: Option<&Path>, source: Source<'_>, fallback_name: &str, fallback_ext: &str) -> Result<String, FileCommandError> {
    let folder = attachments_dir(&core.settings.get_config().files.folder, workspace, beside);
    std::fs::create_dir_all(&folder)?;
    let original = match &source {
        Source::Path(path) => path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        Source::Bytes(_, name) => (*name).to_owned(),
    };
    let (stem, ext) = split_name(&original, fallback_ext);
    let base = match sanitize_file_name(&stem) {
        name if name.is_empty() => fallback_name.to_owned(),
        name => name,
    };
    let name = |i: usize| if i == 0 { format!("{base}.{ext}") } else { format!("{base} {i}.{ext}") };
    let target = first_free(|i| folder.join(name(i)), |target| match &source {
        Source::Path(path) => gate::copy(core, path, target),
        Source::Bytes(bytes, _) => gate::create_binary(core, target, bytes).map(drop),
    })?;
    #[cfg(target_os = "android")]
    if let Source::Path(path) = source {
        crate::android::documents::release(path);
    }
    Ok(crate::paths::relative(workspace, &target).unwrap_or_default())
}

pub fn resolve(workspace: Option<&Path>, value: &str) -> Option<std::path::PathBuf> {
    let value = value.trim();
    if value.is_empty() || value.starts_with("http") || value.starts_with("data:") || value.starts_with("blob:") {
        return None;
    }
    let value = value.strip_prefix("file:///").or_else(|| value.strip_prefix("file://")).unwrap_or(value);
    let path = Path::new(value);
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    Some(crate::paths::join(workspace?, value))
}

pub fn locate(root: &Path, document: &Path, source: &str) -> Option<PathBuf> {
    let source = source.trim();
    let source = source.strip_prefix("file:///").or_else(|| source.strip_prefix("file://")).unwrap_or(source);
    let decoded = crate::paths::percent_decode(source);
    let path = Path::new(&decoded);
    if path.is_absolute() {
        return path.is_file().then(|| path.to_path_buf());
    }
    let mut bases = std::iter::once(root).chain(document.ancestors().skip(1).take_while(|d| d.starts_with(root)));
    bases.find_map(|base| Some(crate::paths::join(base, &decoded)).filter(|p| p.is_file()))
}

pub fn indexed(root: &Path, document: &Path, name: &str) -> Option<PathBuf> {
    let near = document.parent().unwrap_or(root);
    resolve_attachments_impl(root, near, vec![name.to_owned()]).into_iter().next().flatten().map(|p| root.join(p)).filter(|p| p.is_file())
}

pub fn find(root: &Path, document: &Path, source: &str) -> Option<PathBuf> {
    locate(root, document, source).or_else(|| is_attachment(source).then(|| indexed(root, document, &crate::paths::percent_decode(source.trim()))).flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_and_names() {
        assert_eq!(split_name("Обложка.PNG", "jpg"), ("Обложка".into(), "png".into()));
        assert_eq!(split_name(".hidden", "jpg"), (".hidden".into(), "jpg".into()));
        let root = Path::new("C:/vault");
        assert_eq!(resolve(Some(root), "Files/a b.png").unwrap(), root.join("Files").join("a b.png"));
        assert_eq!(resolve(Some(root), "pattern:x").unwrap(), root.join("pattern:x"));
        assert!(resolve(Some(root), "https://x").is_none());
    }
}
