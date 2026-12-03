use super::shared::Shared;
use super::state::SyncStatus;
use super::{Cloud, Large, Size, SyncError, SyncService};
use crate::app_core::{Core, CoreEvent};
use crate::settings::models::SyncSettings;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

pub struct Clouds(Vec<(Cloud, SyncService)>);

impl Clouds {
    pub fn new(app_data: &Path) -> Self {
        Self(Cloud::ALL.iter().map(|&cloud| (cloud, SyncService::new(app_data, cloud))).collect())
    }

    pub fn get(&self, cloud: Cloud) -> &SyncService {
        self.0.iter().find(|(each, _)| *each == cloud).map(|(_, service)| service).expect("облако в списке")
    }

    pub fn all(&self) -> impl Iterator<Item = &SyncService> {
        self.0.iter().map(|(_, service)| service)
    }

    pub fn each(&self) -> impl Iterator<Item = (Cloud, &SyncService)> {
        self.0.iter().map(|(cloud, service)| (*cloud, service))
    }

    fn syncing(&self) -> impl Iterator<Item = &SyncService> {
        self.all().filter(|service| !service.backup() && service.status().connected())
    }

    pub fn main(&self) -> Option<&SyncService> {
        self.syncing().next().or_else(|| self.all().find(|service| service.backup()))
    }

    fn leads(&self, service: &SyncService) -> bool {
        !service.backup() || self.syncing().next().is_none()
    }

    pub fn signed_in(&self) -> bool {
        self.all().any(|service| service.status().connected())
    }

    pub fn large(&self) -> Vec<Large> {
        self.main().map(SyncService::large).unwrap_or_default()
    }

    pub fn size(&self) -> Size {
        self.main().map(SyncService::size).unwrap_or_default()
    }

    pub fn make_main(&self, core: &Arc<Core>, cloud: Cloud) {
        let mut roles: Vec<(Arc<Shared>, bool)> =
            self.each().filter(|(_, service)| service.status().connected()).map(|(each, service)| (Arc::clone(&service.shared), each != cloud)).collect();
        roles.sort_by_key(|(_, backup)| !backup);
        roles.iter().for_each(|(shared, backup)| shared.hold(*backup));
        let core = Arc::downgrade(core);
        let assign = move || {
            let failed = roles.iter().try_for_each(|(shared, backup)| shared.assign(*backup)).err().map(|error| error.to_string());
            for (shared, _) in &roles {
                shared.change(|state| state.problem = failed.clone().map(SyncStatus::Failed));
                shared.request(Duration::ZERO);
            }
            if let Some(core) = core.upgrade() {
                core.emit(CoreEvent::SyncChanged);
            }
        };
        let _ = crate::threads::background("смена основного облака", assign);
    }

    pub fn allow_deletions(&self, cloud: Cloud) {
        let service = self.get(cloud);
        service.allow_deletions();
        if !service.backup() {
            self.all().filter(|other| other.backup()).for_each(SyncService::allow_deletions);
        }
    }

    pub fn allow(&self, paths: Vec<String>) {
        self.all().for_each(|service| service.allow(paths.clone()));
    }

    pub fn vaults(&self) -> Result<Vec<String>, SyncError> {
        let mut names = Vec::new();
        for service in self.all().filter(|service| service.status().connected()) {
            names.extend(service.vaults()?);
        }
        names.sort_by(|left, right| crate::text::collate::compare(left, right));
        names.dedup();
        Ok(names)
    }

    pub fn start(&self, core: &Weak<Core>) {
        let peers: Vec<_> = self.all().map(|service| Arc::clone(&service.shared)).collect();
        self.all().for_each(|service| service.start(Weak::clone(core), peers.clone()));
    }

    pub fn close(&self) {
        self.all().for_each(SyncService::close);
    }

    pub fn prune(&self, keep: &HashSet<String>) {
        self.all().for_each(|service| service.prune(keep));
    }

    pub fn set_vault(&self, vault: Option<(PathBuf, SyncSettings)>, offset_seconds: i64) {
        self.all().for_each(|service| service.set_vault(vault.clone(), offset_seconds));
    }

    pub fn touched(&self, paths: &[PathBuf], rescan: bool, delay: Duration) -> bool {
        self.all().filter(|service| self.leads(service) && service.touched(paths, rescan)).inspect(|service| service.request(delay)).count() > 0
    }

    pub fn request(&self, delay: Duration) {
        self.all().filter(|service| self.leads(service)).for_each(|service| service.request(delay));
    }
}
