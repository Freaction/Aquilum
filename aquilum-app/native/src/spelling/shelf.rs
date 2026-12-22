use std::path::Path;

use aquilum_core::spelling::folder;

use super::dictionaries::{self, Listed};
use super::engines::{Source, open};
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
        let system = if cfg!(test) { Vec::new() } else { chosen(platform::languages(), &locales) };
        let system = system.into_iter().map(|name| Listed { on: !cfg!(target_os = "linux") || usual(&name, &locales), name, files: None });
        let mut listed: Vec<Listed> = system.chain(dictionaries::list(&self.core.spelling_folders())).collect();
        listed.sort_by_cached_key(|one| (one.files.is_some(), one.title()));
        listed
    }

    pub(super) fn reconcile(&self, sources: &mut Option<Vec<Source>>) -> (Vec<Listed>, bool) {
        crate::disk::wait();
        let settings = self.core.settings.get_config().spelling;
        let fresh = self.core.marks(None);
        let mut changed = lock(&self.learned).take(fresh);
        let mut listed = self.listed();
        let mut kept = sources.take().unwrap_or_default();
        let mut wanted = Vec::new();
        for one in &mut listed {
            one.on = settings.dictionaries.get(&one.id()).copied().unwrap_or(one.on);
            if !settings.check || !one.on || one.missing() == Some("dic") {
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
