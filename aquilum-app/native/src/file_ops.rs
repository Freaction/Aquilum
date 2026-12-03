use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use aquilum_core::Core;
pub use aquilum_core::files::entries::first_free;
use aquilum_core::files::error::FileCommandError;
use aquilum_core::files::gate;
use aquilum_core::history::Source;
use aquilum_core::search::paths::is_markdown;

pub const UNTITLED_NOTE: &str = "Без названия";

fn numbered(path: &Path, index: usize) -> PathBuf {
    if index == 0 {
        return path.to_path_buf();
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (stem, extension) = match name.rfind('.') {
        Some(dot) => name.split_at(dot),
        None => (name.as_str(), ""),
    };
    path.with_file_name(format!("{stem} ({index}){extension}"))
}

pub enum Step {
    Moved(PathBuf, PathBuf),
    Made(PathBuf),
    Removed(PathBuf),
    Trashed(PathBuf),
}

#[derive(Clone, Default)]
pub struct Journal(Arc<Mutex<Vec<Vec<Step>>>>);

const KEPT: usize = 50;

impl Journal {
    pub fn record(&self, steps: Vec<Step>) {
        let journal = self.clone();
        crate::disk::run(move || journal.push(steps));
    }

    fn push(&self, steps: Vec<Step>) {
        let mut groups = self.0.lock().expect("журнал отмены");
        if !steps.is_empty() {
            if groups.len() == KEPT {
                groups.remove(0);
            }
            groups.push(steps);
        }
    }

    pub fn any(&self) -> bool {
        !self.0.lock().expect("журнал отмены").is_empty()
    }

    pub fn undo(&self, core: &Arc<Core>, workspace: PathBuf) {
        crate::disk::wait();
        let (journal, core) = (self.clone(), Arc::clone(core));
        crate::disk::run(move || {
            let Some(steps) = journal.0.lock().expect("журнал отмены").pop() else { return };
            for step in steps.iter().rev() {
                if let Err(error) = revert(&core, &workspace, step) {
                    report!("действие с файлами не отменено: {error}");
                }
            }
        });
    }
}

fn revert(core: &Core, workspace: &Path, step: &Step) -> Result<(), FileCommandError> {
    match step {
        Step::Moved(from, to) => gate::rename(core, to, from).map(drop),
        Step::Made(path) if path.is_dir() => gate::remove_folder(core, path),
        Step::Made(path) => gate::trash(core, workspace, path).map(drop),
        Step::Removed(path) => gate::make_folder(core, path),
        Step::Trashed(trashed) => gate::restore(core, workspace, trashed).map(drop),
    }
}

fn background(core: &Arc<Core>, journal: Option<&Journal>, targets: Vec<PathBuf>, failure: &'static str, op: impl Fn(&Core, &Path) -> Result<Step, FileCommandError> + Send + 'static) {
    let (core, journal) = (Arc::clone(core), journal.cloned());
    crate::disk::run(move || {
        let steps = targets.iter().filter_map(|target| op(&core, target).inspect_err(|error| report!("{} {failure}: {error}", target.display())).ok()).collect();
        journal.inspect(|journal| journal.push(steps));
    });
}

pub fn duplicate(core: &Core, path: &Path) -> Result<PathBuf, FileCommandError> {
    first_free(|i| numbered(path, i + 1), |copy| gate::copy(core, path, copy))
}

pub fn duplicate_all(core: &Arc<Core>, journal: &Journal, targets: Vec<PathBuf>) {
    background(core, Some(journal), targets, "не продублирован", |core, path| duplicate(core, path).map(Step::Made));
}

pub fn sanitize_file_name(value: &str) -> String {
    let replaced: String = value
        .chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) || u32::from(c) < 0x20 { ' ' } else { c })
        .collect();
    let collapsed = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_end_matches(['.', ' ']);
    let limited: String = trimmed.chars().take(120).collect::<String>().trim().to_owned();
    let lower = limited.to_lowercase();
    let reserved = ["con", "prn", "aux", "nul"].contains(&lower.as_str())
        || (lower.chars().count() == 4
            && (lower.starts_with("com") || lower.starts_with("lpt"))
            && lower.chars().last().is_some_and(|c| ('1'..='9').contains(&c)));
    if reserved { format!("{limited} note") } else { limited }
}

pub fn title_target(from: &Path, input: &str) -> Option<(PathBuf, String)> {
    if is_markdown(from) {
        return rename_target(from, input);
    }
    let extension = from.extension()?.to_string_lossy().into_owned();
    rename_target(from, &format!("{}.{extension}", sanitize_file_name(input)))
}

pub fn rename_target(from: &Path, input: &str) -> Option<(PathBuf, String)> {
    let note = is_markdown(from);
    let current = if note { from.file_stem() } else { from.file_name() }.map(|n| n.to_string_lossy().into_owned());
    let name = sanitize_file_name(input);
    if name.is_empty() || Some(&name) == current.as_ref() {
        return None;
    }
    let to = from.with_file_name(if note { format!("{name}.md") } else { name.clone() });
    Some((to, name))
}

pub fn rename(core: &Arc<Core>, journal: &Journal, from: PathBuf, to: PathBuf, failed: impl FnOnce() + Send + 'static) {
    let (core, journal) = (Arc::clone(core), journal.clone());
    crate::disk::run(move || match gate::rename(&core, &from, &to) {
        Ok(_) => journal.push(vec![Step::Moved(from, to)]),
        Err(error) => {
            report!("{} не переименован: {error}", from.display());
            failed();
        }
    });
}

/// Сначала дожидается начатых сохранений: иначе заметка (в том числе фоновая, с диктовкой) допишется по старому пути после переноса.
pub fn move_all(core: &Arc<Core>, journal: &Journal, sources: Vec<PathBuf>, target: PathBuf, made: Option<PathBuf>) {
    crate::disk::wait();
    let (core, journal) = (Arc::clone(core), journal.clone());
    crate::disk::run(move || {
        let moved = sources.iter().filter_map(|source| move_into(&core, source, &target).inspect_err(|error| report!("{} не перенесён: {error}", source.display())).ok());
        journal.push(made.map(Step::Made).into_iter().chain(moved).collect());
    });
}

pub fn dissolve(core: &Arc<Core>, journal: &Journal, folders: Vec<PathBuf>) {
    crate::disk::wait();
    let (core, journal) = (Arc::clone(core), journal.clone());
    crate::disk::run(move || {
        let mut steps = Vec::new();
        for folder in folders {
            let (Some(parent), Ok(entries)) = (folder.parent(), std::fs::read_dir(&folder)) else { continue };
            for source in entries.flatten().map(|entry| entry.path()) {
                match move_into(&core, &source, parent) {
                    Ok(step) => steps.push(step),
                    Err(error) => report!("{} не вынут из папки: {error}", source.display()),
                }
            }
            match gate::remove_folder(&core, &folder) {
                Ok(()) => steps.push(Step::Removed(folder)),
                Err(error) => report!("{} не расформирована: {error}", folder.display()),
            }
        }
        journal.push(steps);
    });
}

fn move_into(core: &Core, source: &Path, target: &Path) -> Result<Step, FileCommandError> {
    let destination = target.join(source.file_name().unwrap_or_default());
    first_free(|i| numbered(&destination, i), |candidate| gate::rename(core, source, candidate)).map(|to| Step::Moved(source.to_path_buf(), to))
}

pub fn create_note(core: &Core, folder: &Path, title: Option<&str>, content: &str) -> Result<PathBuf, FileCommandError> {
    std::fs::create_dir_all(folder)?;
    let sanitized = title.map(sanitize_file_name).filter(|t| !t.is_empty());
    let base = sanitized.as_deref().unwrap_or(UNTITLED_NOTE);
    first_free(|i| folder.join(format!("{}.md", counted(base, i))), |path| gate::create(core, path, &content, Source::Me, None))
}

fn counted(base: &str, index: usize) -> String {
    if index == 0 { base.to_owned() } else { format!("{base} {index}") }
}

pub fn create_folder(parent: &Path, base: &str, first: usize) -> Result<PathBuf, FileCommandError> {
    first_free(
        |i| parent.join(counted(base, i + first)),
        |path| match std::fs::create_dir(path) {
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Err(FileCommandError::AlreadyExists { path: path.to_string_lossy().into_owned() }),
            result => result.map_err(FileCommandError::from),
        },
    )
}

pub fn trash_all(core: &Arc<Core>, journal: Option<&Journal>, workspace: PathBuf, targets: Vec<PathBuf>) {
    background(core, journal, targets, "не удалён", move |core, target| gate::trash(core, &workspace, target).map(Step::Trashed));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitized_names() {
        assert_eq!(sanitize_file_name("  Новая:  заметка?. "), "Новая заметка");
        assert_eq!(sanitize_file_name("con"), "con note");
        assert_eq!(sanitize_file_name("COM3"), "COM3 note");
        assert_eq!(sanitize_file_name("com0"), "com0");
        assert_eq!(sanitize_file_name("ёё"), "ёё");
        assert_eq!(sanitize_file_name("a\tb"), "a b");
    }

    #[test]
    fn new_folders_are_numbered_from_the_requested_index() {
        let parent = crate::test_dir::tempdir();
        let made = |base: &str, first| create_folder(parent.path(), base, first).unwrap().file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!([made("База знаний", 1), made("База знаний", 1), made("База знаний", 0)], ["База знаний 1", "База знаний 2", "База знаний"]);
        std::fs::create_dir(parent.path().join("папка 1")).unwrap();
        assert_eq!(made("Папка", 1), if cfg!(any(windows, target_os = "macos")) { "Папка 2" } else { "Папка 1" });
    }

    #[test]
    fn folder_renames_drop_path_separators() {
        let (to, name) = rename_target(Path::new("/база/Проекты"), " Новые/старые: ").unwrap();
        assert_eq!((to, name.as_str()), (PathBuf::from("/база/Новые старые"), "Новые старые"));
        assert_eq!(rename_target(Path::new("/база/Проекты"), " Проекты "), None);
    }

    #[test]
    fn numbered_names() {
        assert_eq!(numbered(Path::new("/база/Заметка.md"), 1), Path::new("/база/Заметка (1).md"));
        assert_eq!(numbered(Path::new("/база/папка"), 2), Path::new("/база/папка (2)"));
        assert_eq!(numbered(Path::new("/база/.скрытый"), 1), Path::new("/база/ (1).скрытый"));
    }
}
