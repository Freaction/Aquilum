use super::service::{start_over, SyncService};
use super::shared::{mark, FRESH};
use super::state::{State, SyncStatus};
use super::webdav::Credentials;
use super::{Problem, RemoteError, SyncError};
use crate::app_core::{Core, CoreEvent};
use crate::files::missing_ok;
use crate::web_agent::web_agent;
use serde::Serialize;
use std::fs;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

impl SyncService {
    pub fn connect(&self, core: &Arc<Core>, links: Option<Receiver<String>>, backup: bool) -> io::Result<String> {
        let client = self.shared.cloud.client().ok_or_else(|| io::Error::other("в это облако входят по паролю"))?;
        self.stop_login();
        let login = client.login(links)?;
        let url = login.url.clone();
        self.enter(core, backup, move |stop| login.finish(&web_agent("sync"), stop))?;
        Ok(url)
    }

    pub fn sign_in(&self, core: &Arc<Core>, address: &str, user: &str, password: &str, backup: bool) -> io::Result<()> {
        let login = Credentials::new(self.shared.cloud.address().unwrap_or_default(), address, user, password);
        self.stop_login();
        self.enter(core, backup, move |_| login?.checked(web_agent("sync")))
    }

    fn enter<T: Serialize>(&self, core: &Arc<Core>, backup: bool, secret: impl FnOnce(&AtomicBool) -> Result<T, RemoteError> + Send + 'static) -> io::Result<()> {
        mark(&self.shared.folder, backup.then_some(FRESH))?;
        let cancel = Arc::new(AtomicBool::new(false));
        let (shared, core, stop) = (Arc::clone(&self.shared), Arc::downgrade(core), Arc::clone(&cancel));
        let mut state = self.shared.lock();
        let waiting = crate::threads::background("вход в облако", move || {
            let secret = secret(&stop).map_err(SyncError::from);
            let connected = secret.and_then(|secret| Ok(start_over(shared.cloud, &shared.folder, secret, backup, |folder| shared.cloud.owner(folder).ok())?));
            match &connected {
                Ok(true) => shared.report("вход в тот же аккаунт, записи сверки сохранены"),
                Ok(false) => shared.report("вход в новый или другой аккаунт, сверка начнётся заново"),
                Err(error) if !stop.load(Ordering::Relaxed) => shared.report(&format!("вход не удался: {error}")),
                Err(_) => {}
            }
            shared.change(|state| {
                state.login = None;
                match connected {
                    Ok(_) => state.restart(),
                    Err(_) if stop.load(Ordering::Relaxed) => {}
                    Err(error) => state.problem = Some(SyncStatus::Failed(Problem::of(&error))),
                }
            });
            if let Some(core) = core.upgrade() {
                core.emit(CoreEvent::SyncChanged);
            }
        })?;
        state.problem = None;
        state.login = Some((cancel, waiting));
        Ok(())
    }

    pub fn disconnect(&self) -> io::Result<()> {
        self.stop_login();
        let removed = missing_ok(fs::remove_file(self.shared.folder.join(self.shared.cloud.account_file()))).and(mark(&self.shared.folder, None));
        self.shared.change(State::restart);
        removed
    }

    pub(super) fn stop_login(&self) {
        let login = self.shared.lock().login.take();
        if let Some((cancel, waiting)) = login {
            cancel.store(true, Ordering::Relaxed);
            let _ = waiting.join();
        }
    }
}
