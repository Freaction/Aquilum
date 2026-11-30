use std::path::{Path, PathBuf};

pub fn percent_decode(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = text.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

pub fn join(base: &Path, relative: &str) -> PathBuf {
    let mut joined = base.to_path_buf();
    for part in relative.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                joined.pop();
            }
            part => joined.push(part),
        }
    }
    joined
}

pub fn relative(root: &Path, path: &Path) -> Option<String> {
    let rest = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = rest.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

pub fn absolute(root: &Path, relative: &str) -> PathBuf {
    root.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR))
}

/// The folder behind a tree the Android folder picker returns, such as
/// `content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FObsidian`.
/// `primary` is the shared storage at `storage`; another volume (an SD card, a USB drive) is mounted
/// at `/storage/<id>`. Trees from other providers, like cloud drives, have no path.
#[cfg(any(target_os = "android", test))]
pub fn tree_folder(tree: &str, storage: &Path) -> Option<PathBuf> {
    let id = tree.strip_prefix("content://com.android.externalstorage.documents/tree/")?;
    let id = percent_decode(id.split('/').next()?);
    let (volume, rest) = id.split_once(':').filter(|(volume, _)| !volume.is_empty())?;
    let base = if volume == "primary" { storage.to_path_buf() } else { Path::new("/storage").join(volume) };
    Some(join(&base, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_joins_and_round_trips() {
        assert_eq!(percent_decode("a%20b%D1%8F"), "a bя");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%FF"), "%FF");
        let root = Path::new("vault");
        assert_eq!(join(&root.join("notes"), "../img/./a.png"), root.join("img").join("a.png"));
        let path = absolute(root, "папка/заметка.md");
        assert_eq!(relative(root, &path).as_deref(), Some("папка/заметка.md"));
        assert_eq!(relative(root, root), None);
    }

    #[test]
    fn android_trees_map_to_device_folders() {
        let storage = Path::new("/storage/emulated/0");
        let tree = |id: &str| format!("content://com.android.externalstorage.documents/tree/{id}");
        assert_eq!(tree_folder(&tree("primary%3ADocuments%2FObsidian"), storage), Some(storage.join("Documents").join("Obsidian")));
        assert_eq!(tree_folder(&tree("primary%3A"), storage), Some(storage.to_path_buf()));
        let card = Path::new("/storage").join("1A2B-3C4D").join("Заметки");
        assert_eq!(tree_folder(&tree("1A2B-3C4D%3A%D0%97%D0%B0%D0%BC%D0%B5%D1%82%D0%BA%D0%B8"), storage), Some(card));
        assert_eq!(tree_folder("content://com.google.android.apps.docs.storage/tree/abc", storage), None);
        assert_eq!(tree_folder(&tree("%3ADocuments"), storage), None);
    }
}
