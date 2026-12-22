use std::path::Path;

use aquilum_core::spelling::folder;

use super::dictionaries::{self, Listed};
use super::engines::{Source, open};
use super::fetched;
use super::languages::{chosen, usual};
use super::*;

impl Spelling {
    pub fn used(&self) -> bool {
        !lock(&self.verdicts).words.is_empty()
    }

    pub fn rest(self: &Arc<Self>) {
        let spelling = Arc::clone(self);
        TURN.push(move || lock(&spelling.sources).iter_mut().flatten().for_each(|source| source.checker = None));
    }

    pub fn refresh(&self) -> (Vec<Listed>, bool) {
        let (listed, changed) = self.reconcile(&mut lock(&self.sources));
        if changed {
            lock(&self.verdicts).stale();
            self.touch();
        }
        (listed, changed)
    }

    fn listed(&self) -> Vec<Listed> {
        let locales: Vec<String> = sys_locale::get_locales().collect();
        let languages = if cfg!(test) { Vec::new() } else { chosen(platform::languages(), &locales) };
        let mut listed = dictionaries::list(&self.core.spelling_folders());
        if cfg!(target_os = "android") {
            listed.extend(fetched::listed(&self.core.dictionaries, &languages));
        } else {
            listed.extend(languages.into_iter().map(|name| Listed { on: !cfg!(target_os = "linux") || usual(&name, &locales), name, files: None, fetched: false }));
        }
        let switched = self.core.settings.get_config().spelling.dictionaries;
        listed.iter_mut().for_each(|one| one.on = switched.get(&one.id()).copied().unwrap_or(one.on));
        listed.sort_by_cached_key(|one| (one.uploaded(), one.title()));
        listed
    }

    pub fn fetch(&self) -> bool {
        static TURN: Mutex<()> = Mutex::new(());
        let _turn = lock(&TURN);
        let wanted = if self.core.settings.get_config().spelling.check { self.listed() } else { Vec::new() };
        let load = |one: &Listed| fetched::fetch(&self.core.dictionaries, &one.name).map_err(|error| report!("словарь {} не скачан: {error}", one.name));
        wanted.iter().filter(|one| one.awaited()).map(load).filter(Result::is_ok).count() > 0
    }

    pub(super) fn reconcile(&self, sources: &mut Option<Vec<Source>>) -> (Vec<Listed>, bool) {
        crate::disk::wait();
        let check = self.core.settings.get_config().spelling.check;
        let fresh = self.core.marks(None);
        let mut changed = lock(&self.learned).take(fresh);
        let listed = self.listed();
        let mut kept = sources.take().unwrap_or_default();
        let mut wanted = Vec::new();
        for one in &listed {
            if !check || !one.on || one.missing() == Some("dic") {
                continue;
            }
            let loaded = kept.iter().position(|source| source.name == one.name && source.files == one.files).map(|at| kept.swap_remove(at));
            changed |= loaded.is_none();
            wanted.extend(loaded.or_else(|| open(one)));
        }
        *sources = Some(wanted);
        (listed, changed || !kept.is_empty())
    }

    pub fn import(&self, root: &Path, file: &Path) -> Result<(), String> {
        dictionaries::import(&folder(root), file)
    }

    pub fn remove(&self, name: &str) {
        self.core.spelling_folders().iter().for_each(|folder| dictionaries::remove(folder, name));
    }
}
