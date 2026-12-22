use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;

use super::{State, file, write};
use crate::paths::relative;
use crate::state_file::load;
use crate::ui::file_tree::{Decor, ON, Sort};

type Names = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Tree {
    workspaces: BTreeMap<String, Vec<String>>,
    sorts: BTreeMap<String, Sort>,
    colors: Names,
    icons: Names,
    bookmarks: Names,
    offsets: BTreeMap<String, f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Visits {
    entries: Vec<String>,
    index: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Interface {
    metadata_expanded: Vec<String>,
}

pub fn split(data_dir: &Path) {
    let files = ["expanded-folders.json", "navigation.json"].map(|name| data_dir.join(name));
    if !files.iter().any(|file| file.exists()) {
        return;
    }
    let tree: Tree = load(&files[0]).unwrap_or_default();
    let visits: BTreeMap<String, Visits> = load(&files[1]).unwrap_or_default();
    let open: Interface = load(&data_dir.join("interface.json")).unwrap_or_default();
    let roots: BTreeSet<&String> = tree.workspaces.keys().chain(tree.colors.keys()).chain(tree.icons.keys()).chain(visits.keys()).collect();
    let mut left = 0;
    for key in roots {
        let root = Path::new(key);
        if root.is_dir() && !file(root).exists() {
            let marked = |names: Vec<String>| names.into_iter().map(|path| (path, ON.to_owned())).collect();
            let decor = [
                (Decor::Color, tree.colors.get(key).cloned().unwrap_or_default()),
                (Decor::Icon, tree.icons.get(key).cloned().unwrap_or_default()),
                (Decor::Bookmark, marked(tree.bookmarks.get(key).into_iter().flat_map(BTreeMap::keys).cloned().collect())),
                (Decor::Properties, marked(open.metadata_expanded.iter().filter_map(|path| relative(root, Path::new(path))).collect())),
            ];
            let visited = visits.get(key);
            write(root, &State {
                expanded: tree.workspaces.get(key).cloned().unwrap_or_default(),
                sort: tree.sorts.get(key).copied().unwrap_or_default(),
                decor: decor.into_iter().filter(|(_, names)| !names.is_empty()).collect(),
                offsets: [tree.offsets.get(key).copied().unwrap_or_default(), 0.0],
                visited: visited.map(|visits| visits.entries.clone()).unwrap_or_default(),
                visit: visited.and_then(|visits| usize::try_from(visits.index).ok()),
                ..State::default()
            });
        }
        left += usize::from(!file(root).exists());
    }
    if left == 0 {
        for file in files.iter().filter(|file| file.exists()) {
            if let Err(error) = std::fs::remove_file(file) {
                report!("{} не удалён: {error}", file.display());
            }
        }
    }
}
