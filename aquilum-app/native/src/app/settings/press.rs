use super::*;
use aquilum_core::speech::Tier;

impl App {
    pub(super) fn press(&mut self, root: &mut RenderRoot, dialog: &mut SettingsDialog, action: Action) -> Effect {
        let core = &self.workspace.core;
        let workspace = self.tree.root().map(Path::to_path_buf);
        match action {
            Action::DictationDownload => {
                let tier = Tier::from_key(&core.settings.get_config().dictation.model);
                let job = self.dictation.download(tier);
                self.own(job);
                self.spoken.track_download(self.dictation.progress());
                self.refresh_dictation_controls(root);
                Effect::Content
            }
            Action::DictationCancel => {
                self.dictation.cancel();
                Effect::None
            }
            Action::DictationRemove => {
                if let Err(error) = self.dictation.remove() {
                    report!("модели диктовки не удалены: {error}");
                }
                self.refresh_dictation_controls(root);
                Effect::Content
            }
            Action::PickDictionary => {
                if let Some(workspace) = workspace {
                    self.respell(move |spelling| Some(spelling.import(&workspace, &crate::native_dialog::pick_file("Hunspell", crate::spelling::EXTENSIONS)?)));
                }
                Effect::None
            }
            Action::RemoveDictionary(name) => {
                self.dictionaries.0.retain(|listed| listed.id() != name);
                let mut config = self.workspace.core.settings.get_config();
                if config.spelling.dictionaries.remove(&name).is_some() {
                    self.save_config(config);
                }
                self.respell(move |spelling| {
                    spelling.remove(&name);
                    Some(Ok(()))
                });
                Effect::Content
            }
            Action::OpenTrash => {
                if let Some(workspace) = workspace {
                    match ensure_trash_impl(&workspace) {
                        Ok(path) => system::open(&path),
                        Err(error) => report!("корзина не открыта: {error:?}"),
                    }
                }
                Effect::None
            }
            Action::Wipe(wipe) => {
                let (layer, confirm) = ConfirmDialog::new(&t(&wipe.key("clearTitle")), &t(&wipe.key("clearDescription")), &t("common.cancel"), &t(&wipe.key("clearConfirm")));
                root.add_layer(layer, Point::ORIGIN);
                root.focus_on(Some(confirm.layer));
                dialog.confirm = Some((confirm, wipe));
                Effect::None
            }
            Action::SyncConnect(cloud, backup) => {
                if let Some(first) = schema::sync::first_field(cloud) {
                    self.sign_in = Some(SignIn { cloud, backup, fields: Default::default() });
                    return Effect::Open(Setter::SignIn(first));
                }
                match core.sync.get(cloud).connect(core, system::login_links(), backup) {
                    Ok(url) => system::open_url(&url),
                    Err(error) => report!("вход в {cloud:?} не начат: {error}"),
                }
                Effect::Content
            }
            Action::SyncSignIn => {
                if let Some(SignIn { cloud, backup, fields: [address, user, password] }) = &self.sign_in
                    && let Err(error) = core.sync.get(*cloud).sign_in(core, address, user, password, *backup)
                {
                    report!("вход в {cloud:?} не начат: {error}");
                }
                Effect::Content
            }
            Action::SyncDisconnect(cloud) => {
                self.sign_in.take_if(|draft| draft.cloud == cloud);
                if let Err(error) = core.sync.get(cloud).disconnect() {
                    report!("{cloud:?} не отключён до конца: {error}");
                }
                Effect::Content
            }
            Action::SyncDeletions(cloud, deletions) => {
                core.sync.resolve(cloud, deletions);
                Effect::Content
            }
            Action::SyncMakeMain(cloud) => {
                core.sync.make_main(core, cloud);
                Effect::Content
            }
            Action::SyncPause(cloud, paused) => {
                if let Err(error) = core.sync.get(cloud).pause(paused) {
                    eprintln!("синхронизация: пауза не переключена: {error}");
                }
                Effect::Content
            }
            Action::Trash(path) => {
                let Some(workspace) = workspace else { return Effect::None };
                if let Err(error) = gate::trash(core, &workspace, &workspace.join(path)) {
                    report!("файл не убран в корзину: {error:?}");
                }
                Effect::Content
            }
            Action::SyncSend(paths) => {
                core.sync.allow(paths);
                Effect::Content
            }
            Action::Reveal(path) => {
                if let Some(workspace) = workspace {
                    system::reveal(&workspace.join(path));
                }
                Effect::None
            }
            Action::Restore(id) => {
                let Some(workspace) = workspace else { return Effect::None };
                if let Err(error) = gate::restore_deletion(core, &workspace, &id) {
                    report!("заметка не восстановлена: {error:?}");
                }
                Effect::Content
            }
            Action::TrashPage(page) => {
                dialog.trash_page = page;
                Effect::Content
            }
            Action::CreateTemplates => {
                let Some(workspace) = workspace else { return Effect::None };
                crate::app::templates::write_starters(core, &schema::templates_path(&workspace, &core.settings.get_config().templates.folder));
                Effect::Content
            }
            Action::CheckUpdates => {
                self.updater.check();
                Effect::Content
            }
            Action::InstallUpdate => {
                self.updater.install();
                Effect::Content
            }
            Action::NewToken => self.apply(Setter::Config(|c, _| c.mcp.token = schema::new_token()), Value::Bool(true)),
            Action::Copy(index, code) => {
                if crate::clipboard::copy(code) {
                    dialog.copied = Some(index);
                }
                Effect::Content
            }
            Action::OpenUrl(url) => {
                system::open_url(&url);
                Effect::None
            }
            Action::Menu(_) => Effect::None,
            Action::AppSettings(package) => {
                system::open(&format!("package:{package}"));
                Effect::None
            }
        }
    }
}
