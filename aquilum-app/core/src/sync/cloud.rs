use super::dropbox::{self, Dropbox};
use super::yandex::{self, Yandex};
use super::{Account, Client, Remote, RemoteError, SyncError, Tokens};
use crate::web_agent::{agent, web_agent, TRANSFER_TIMEOUT};
use crate::search::paths::is_hidden_name;
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cloud {
    Dropbox,
    Yandex,
}

impl Cloud {
    pub const ALL: [Cloud; 2] = [Cloud::Dropbox, Cloud::Yandex];

    pub fn key(self) -> &'static str {
        match self {
            Self::Dropbox => "dropbox",
            Self::Yandex => "yandex",
        }
    }

    pub fn folder(self, app_data: &Path) -> PathBuf {
        if self == Self::Dropbox { app_data.join("sync") } else { app_data.join(format!("sync-{}", self.key())) }
    }

    pub(super) fn account_file(self) -> String {
        format!("{}.json", self.key())
    }

    pub(super) fn client(self) -> Client {
        match self {
            Self::Dropbox => dropbox::CLIENT,
            Self::Yandex => yandex::CLIENT,
        }
    }

    pub(super) fn account(self, folder: &Path) -> Result<Account, SyncError> {
        Ok(Account::open(self.client(), web_agent("sync"), folder.join(self.account_file()))?.ok_or(RemoteError::Auth)?)
    }

    pub(super) fn save(self, folder: &Path, tokens: Tokens) -> io::Result<()> {
        Account::new(self.client(), web_agent("sync"), folder.join(self.account_file()), tokens).map(drop)
    }

    pub(super) fn open(self, folder: &Path, name: &str) -> Result<Arc<dyn Remote>, SyncError> {
        let (account, agent) = (self.account(folder)?, agent("sync", TRANSFER_TIMEOUT));
        Ok(match self {
            Self::Dropbox => Arc::new(Dropbox::new(account, agent, name)),
            Self::Yandex => Arc::new(Yandex::new(account, agent, name)),
        })
    }

    pub(super) fn owner(self, folder: &Path) -> Result<String, SyncError> {
        let account = self.account(folder)?;
        Ok(match self {
            Self::Dropbox => dropbox::owner(account, web_agent("sync"))?,
            Self::Yandex => yandex::owner(account, web_agent("sync"))?,
        })
    }

    pub(super) fn vaults(self, folder: &Path) -> Result<Vec<String>, SyncError> {
        let account = self.account(folder)?;
        let names = match self {
            Self::Dropbox => dropbox::vaults(account, web_agent("sync"))?,
            Self::Yandex => yandex::vaults(account, web_agent("sync"))?,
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
        for cloud in Cloud::ALL {
            let client = cloud.client();
            let scheme = match client.phone {
                Phone::Connect(_) => format!("db-{}", client.id),
                Phone::Redirect(redirect) => Url::parse(redirect).unwrap().scheme().to_owned(),
            };
            assert!(manifest.contains(&format!("android:scheme=\"{scheme}\"")), "{}: в манифесте нет схемы {scheme}", cloud.key());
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
