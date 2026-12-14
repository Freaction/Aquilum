use super::dropbox::{self, Dropbox};
use super::polled::{self, Polled};
use super::webdav::{self, Credentials};
use super::yandex::{self, Yandex};
use super::{Account, Client, Remote, RemoteError, SyncError};
use crate::web_agent::{agent, web_agent, TRANSFER_TIMEOUT};
use crate::search::paths::is_hidden_name;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cloud {
    Dropbox,
    Yandex,
    Mail,
    Nextcloud,
    Webdav,
}

impl Cloud {
    pub const ALL: [Cloud; 5] = [Cloud::Dropbox, Cloud::Yandex, Cloud::Mail, Cloud::Nextcloud, Cloud::Webdav];

    pub fn key(self) -> &'static str {
        match self {
            Self::Dropbox => "dropbox",
            Self::Yandex => "yandex",
            Self::Mail => "mail",
            Self::Nextcloud => "nextcloud",
            Self::Webdav => "webdav",
        }
    }

    pub fn address(self) -> Option<&'static str> {
        match self {
            Self::Dropbox | Self::Yandex => None,
            Self::Mail => Some(webdav::MAIL),
            Self::Nextcloud => Some(webdav::NEXTCLOUD),
            Self::Webdav => Some(webdav::ANY),
        }
    }

    pub fn folder(self, app_data: &Path) -> PathBuf {
        if self == Self::Dropbox { app_data.join("sync") } else { app_data.join(format!("sync-{}", self.key())) }
    }

    pub(super) fn account_file(self) -> String {
        format!("{}.json", self.key())
    }

    pub(super) fn client(self) -> Option<Client> {
        match self {
            Self::Dropbox => Some(dropbox::CLIENT),
            Self::Yandex => Some(yandex::CLIENT),
            _ => None,
        }
    }

    fn account(self, folder: &Path) -> Result<Account, SyncError> {
        let client = self.client().ok_or(RemoteError::Auth)?;
        Ok(Account::open(client, web_agent("sync"), folder.join(self.account_file()))?.ok_or(RemoteError::Auth)?)
    }

    fn login(self, folder: &Path) -> Result<Credentials, SyncError> {
        Ok(Credentials::open(&folder.join(self.account_file()))?)
    }

    pub(super) fn open(self, folder: &Path, name: &str) -> Result<Arc<dyn Remote>, SyncError> {
        let agent = agent("sync", TRANSFER_TIMEOUT);
        Ok(match self {
            Self::Dropbox => Arc::new(Dropbox::new(self.account(folder)?, agent, name)),
            Self::Yandex => Arc::new(Polled::new(Yandex::new(self.account(folder)?, agent, name), polled::CHECK)),
            _ => Arc::new(Polled::new(self.login(folder)?.store(agent, name)?, polled::CHECK)),
        })
    }

    pub(super) fn owner(self, folder: &Path) -> Result<String, SyncError> {
        Ok(match self {
            Self::Dropbox => dropbox::owner(self.account(folder)?, web_agent("sync"))?,
            Self::Yandex => yandex::owner(self.account(folder)?, web_agent("sync"))?,
            _ => self.login(folder)?.owner(),
        })
    }

    pub(super) fn vaults(self, folder: &Path) -> Result<Vec<String>, SyncError> {
        let agent = web_agent("sync");
        let names = match self {
            Self::Dropbox => dropbox::vaults(self.account(folder)?, agent)?,
            Self::Yandex => polled::folders(&Yandex::new(self.account(folder)?, agent, ""))?,
            _ => polled::folders(&self.login(folder)?.store(agent, "")?)?,
        };
        Ok(visible(names))
    }
}

fn visible(mut names: Vec<String>) -> Vec<String> {
    names.retain(|name| !is_hidden_name(OsStr::new(name)));
    names.sort_by(|left, right| crate::text::collate::compare(left, right));
    names
}

#[cfg(test)]
mod tests {
    use super::{visible, Cloud};
    use crate::sync::Phone;
    use std::path::Path;
    use url::Url;

    #[test]
    fn the_phone_returns_to_the_app_after_login_to_any_cloud() {
        let manifest = include_str!("../../../android/app/src/main/AndroidManifest.xml");
        for client in Cloud::ALL.into_iter().filter_map(Cloud::client) {
            let scheme = match client.phone {
                Phone::Connect(_) => format!("db-{}", client.id),
                Phone::Redirect(redirect) => Url::parse(redirect).unwrap().scheme().to_owned(),
            };
            assert!(manifest.contains(&format!("android:scheme=\"{scheme}\"")), "в манифесте нет схемы {scheme}");
        }
    }

    #[test]
    fn every_cloud_keeps_its_own_folder_and_dropbox_keeps_the_old_one() {
        let data = Path::new("data");
        assert_eq!(Cloud::Dropbox.folder(data), data.join("sync"));
        assert_eq!(Cloud::Yandex.folder(data), data.join("sync-yandex"));
        assert_ne!(Cloud::Dropbox.account_file(), Cloud::Yandex.account_file());
        assert!(!Cloud::Yandex.folder(data).starts_with(Cloud::Dropbox.folder(data)), "отключение Dropbox не должно задеть Яндекс");
    }

    #[test]
    fn vaults_are_the_visible_folders_in_reading_order() {
        let names = ["NeuroNet", ".obsidian", "aquilum", "._Мусор"].map(String::from).to_vec();
        assert_eq!(visible(names), ["aquilum", "NeuroNet"]);
    }
}
