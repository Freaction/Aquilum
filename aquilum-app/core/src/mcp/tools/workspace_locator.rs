use super::super::vault::Vault;
use crate::search::paths::{base_name, canonical_path, roots_ending_with, same_path};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use crate::app_core::Core;

const GUEST_SCAN_TIMEOUT: Duration = Duration::from_secs(5);
const POLL_INTERVAL: Duration = Duration::from_millis(10);

pub fn workspace_vault<'a>(core: &'a Core, input: &str) -> Result<Vault<'a>, String> {
    let root = known_workspace(core, input)?;
    let visible = core
        .search
        .active_root()
        .is_some_and(|active| same_path(&active, &root));
    Ok(Vault { root, visible, search: &core.search })
}

pub fn open_guest(core: &Core, root: &Path) -> Result<(), String> {
    let service = &core.search;
    let workspace = root.to_string_lossy();
    service
        .open_guest(&workspace)
        .map_err(|error| error.to_string())?;
    if wait_until(GUEST_SCAN_TIMEOUT, || !service.status(Some(&workspace)).updating) {
        Ok(())
    } else {
        Err(format!(
            "База знаний {workspace} ещё индексируется, поиск по ней пока неполон — повторите запрос через несколько секунд"
        ))
    }
}

pub fn known_workspace(core: &Core, input: &str) -> Result<PathBuf, String> {
    let root = if Path::new(input).is_absolute() {
        let known = core.ui_state.workspace(Path::new(input)).ok_or_else(|| unknown_workspace(input))?;
        canonical_path(Path::new(&known.path))
    } else {
        workspace_by_tail(&known_paths(core)?, input)?
    };
    if !root.is_dir() {
        return Err(format!("Папка базы знаний не найдена: {}", root.to_string_lossy()));
    }
    Ok(root)
}

pub fn known_paths(core: &Core) -> Result<Vec<PathBuf>, String> {
    core.ui_state
        .workspace_roots()
        .map_err(|error| format!("{error:?}"))
}

pub fn address(known: &[PathBuf], root: &Path) -> String {
    base_name(known, root).unwrap_or_else(|| root.to_string_lossy().into_owned())
}

pub fn wait_until(timeout: Duration, ready: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if ready() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

fn workspace_by_tail(known: &[PathBuf], input: &str) -> Result<PathBuf, String> {
    match roots_ending_with(known, input).as_slice() {
        [root] => Ok((*root).clone()),
        [] => Err(unknown_workspace(input)),
        many => Err(format!(
            "Под «{input}» подходят несколько баз, уточните: {}",
            many.iter()
                .map(|root| address(known, root))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn unknown_workspace(input: &str) -> String {
    format!("База знаний «{input}» не открывалась в Aquilum — доступные базы покажет list_workspaces")
}

#[cfg(test)]
mod tests {
    use super::{address, workspace_by_tail};
    use std::path::PathBuf;

    fn known() -> Vec<PathBuf> {
        [
            "D:/Games/zombie voxel/Knowledge base",
            "D:/My programs/Aquilum/knowledge base",
            "D:/База знаний копия/NeuroNet",
            "C:/Users/Dmitriy/OneDrive/Документы/NeuroNet",
            "C:/Users/Dmitriy/Desktop/Solo",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect()
    }

    #[test]
    fn the_address_is_the_shortest_unique_tail() {
        let known = known();
        let addresses = known.iter().map(|root| address(&known, root)).collect::<Vec<_>>();
        assert_eq!(
            addresses,
            [
                "zombie voxel/Knowledge base",
                "Aquilum/knowledge base",
                "База знаний копия/NeuroNet",
                "Документы/NeuroNet",
                "Solo",
            ]
        );
    }

    #[test]
    fn a_tail_selects_one_workspace_or_names_the_candidates() {
        let known = known();
        assert_eq!(workspace_by_tail(&known, "zombie voxel/knowledge base").unwrap(), known[0]);
        assert_eq!(workspace_by_tail(&known, "solo").unwrap(), known[4]);
        let ambiguous = workspace_by_tail(&known, "NeuroNet").unwrap_err();
        assert!(
            ambiguous.contains("База знаний копия/NeuroNet") && ambiguous.contains("Документы/NeuroNet"),
            "{ambiguous}"
        );
        assert!(workspace_by_tail(&known, "Нет такой").is_err());
        assert!(
            workspace_by_tail(&known, "voxel/Knowledge").is_err(),
            "хвост сравнивается целыми папками"
        );
    }
}
