use std::collections::HashMap;
use std::path::Path;

use aquilum_core::files::gate;
use crate::ui::editor::TextEditor;
use aquilum_core::files::trash::{cleanup_trash_impl, empty_trash_impl, ensure_trash_impl};
use masonry::app::RenderRoot;
use masonry::core::keyboard::{Key, Modifiers};
use masonry::core::{ErasedAction, WidgetId};
use masonry::kurbo::Point;
use crate::ui::editor::TextAction;

use super::{App, Outcome, Popup};

mod action;
mod apply;
mod bindings;
mod cleanup;
mod press;
mod refresh;
mod search;

use crate::system;
use crate::i18n::t;
use crate::ui::dialog::ConfirmDialog;
use crate::ui::menu::Menu;
use crate::ui::settings::controls::{Changed, ColorPicker, DropdownButton, FieldAction, Segmented, Switch};
use crate::ui::keymap::{self, Command, Scope};
use crate::ui::settings::schema::{self, Action, Context, Section, Setter, SignIn, Value, Wipe};
use crate::ui::settings::{self, Binding, SettingsDialog};
use crate::ui::widgets::Pressed;

pub(super) struct OpenMenu {
    pub(super) layer: WidgetId,
    button: WidgetId,
    devices: Option<Vec<crate::dictation::AudioDevice>>,
}

pub(super) enum Effect {
    Dock,
    None,
    Smart(crate::ui::editor::Smart),
    Rescale,
    Panel,
    Content,
    Open(Setter),
    Restyle(bool, bool),
    Everything,
}

impl App {
    pub(super) fn open_settings(&mut self, root: &mut RenderRoot) {
        let section = self.interface.settings_section().and_then(Section::from_key).unwrap_or(Section::Ui);
        self.present_settings(root, section, true);
    }

    fn settings_context(&self, section: Section, copied: Option<usize>, trash_page: usize) -> Context {
        self.dictation.watch(section == Section::Dictation);
        let workspace = self.tree.root().map(Path::to_path_buf);
        let known = workspace.as_deref().and_then(|root| self.workspace.core.ui_state.workspace(root));
        let home_page = known.as_ref().map(|known| known.home_page.clone()).unwrap_or_default();
        let large = self.workspace.core.sync.large().into_iter();
        let sync_large = large.filter(|large| workspace.as_deref().is_some_and(|root| root.join(&large.path).exists())).collect();
        Context {
            workspace,
            scale: self.interface.scale(),
            compact: self.interface.screen().compact,
            home_page,
            mcp: Some(self.workspace.core.mcp.status()),
            copied,
            trash_page,
            autostart: crate::autostart::available().then(crate::autostart::enabled),
            update: crate::updater::available().then(|| self.updater.status()),
            clouds: self.workspace.core.sync.each().map(|(cloud, service)| crate::ui::settings::schema::CloudState { cloud, status: service.status(), due: service.due(), last: service.last(), backup: service.backup() }).collect(),
            sign_in: self.sign_in.clone(),
            vault_sync: known.map(|known| known.sync),
            sync_large,
            sync_size: self.workspace.core.sync.size(),
            dictation: (section == Section::Dictation && aquilum_core::speech::supported()).then(|| self.dictation_state()),
            dictionaries: self.dictionaries.clone(),
            words: self.spelling.words(),
            heights: self.interface.heights().clone(),
        }
    }

    pub(in crate::app) fn show_settings(&mut self, root: &mut RenderRoot, section: Section) {
        self.present_settings(root, section, false);
    }

    fn present_settings(&mut self, root: &mut RenderRoot, section: Section, listing: bool) {
        self.sign_in = None;
        let config = self.workspace.core.settings.get_config();
        let ctx = self.settings_context(section, None, 0);
        if section == Section::Spelling {
            self.look_up_dictionaries();
        }
        let (layer, mut dialog) = settings::dialog(&config, &ctx, section);
        dialog.listing = listing;
        self.show_layer(root, layer, Point::ORIGIN, |_| Popup::Settings { dialog, menu: None });
        self.fit_settings(root);
    }

    pub(in crate::app) fn fit_settings(&mut self, root: &mut RenderRoot) {
        let screen = self.interface.screen();
        if let Some(Popup::Settings { dialog, .. }) = &mut self.popup {
            dialog.fit(root, screen);
        }
    }

    pub(super) fn rebuild(&mut self, root: &mut RenderRoot) {
        self.replace_root(root);
        self.reload_settings(root);
    }

    fn keep(&mut self, dialog: SettingsDialog, menu: Option<OpenMenu>, effect: Effect, root: &mut RenderRoot) -> Outcome {
        self.popup = Some(Popup::Settings { dialog, menu });
        self.finish(root, effect)
    }

    pub(in crate::app) fn finish(&mut self, root: &mut RenderRoot, effect: Effect) -> Outcome {
        self.apply_reader_settings(root);
        match effect {
            Effect::None => Outcome::default(),
            Effect::Dock => {
                self.refresh_dictation_controls(root);
                self.refresh_stats(root);
                Outcome::default()
            }
            Effect::Smart(smart) => {
                if let Some(ids) = &self.note_ids {
                    ids.body.edit(root, |mut body| TextEditor::set_smart(&mut body, smart));
                }
                Outcome::default()
            }
            Effect::Rescale => Outcome { rescale: true, ..Outcome::default() },
            Effect::Panel => {
                self.refresh_analysis(root);
                Outcome::default()
            }
            Effect::Content => {
                self.refresh_settings(root);
                self.refresh_analysis(root);
                Outcome::default()
            }
            Effect::Open(field) => {
                self.typing = Some((field, String::new(), 0));
                self.refresh_settings(root);
                self.reveal_group(root);
                Outcome::default()
            }
            Effect::Restyle(fonts, rows) => {
                self.restyle(root, fonts, None);
                if rows {
                    self.refresh_settings(root);
                }
                Outcome::default()
            }
            Effect::Everything => {
                self.rebuild(root);
                Outcome::default()
            }
        }
    }

    pub fn settings_key(&mut self, root: &mut RenderRoot, key: &Key, modifiers: Modifiers) -> Option<Outcome> {
        let direction = match keymap::command(&[Scope::Number], key, modifiers)? {
            Command::Increase => 1.0,
            Command::Decrease => -1.0,
            _ => return None,
        };
        let field = root.focused_widget()?;
        let &Binding::Number { setter, .. } = self.popup_bindings()?.get(&field)? else { return None };
        let mut bindings = std::mem::take(self.popup_bindings()?);
        let effect = self.step_number(root, &mut bindings, field, direction);
        if let Some(Binding::Number { number, .. }) = bindings.get(&field) {
            let text = schema::format_number(number.value);
            self.typing = Some((setter, text.clone(), text.len()));
        }
        if let Some(slot) = self.popup_bindings() {
            *slot = bindings;
        }
        Some(self.finish(root, effect))
    }

    fn popup_bindings(&mut self) -> Option<&mut HashMap<WidgetId, Binding>> {
        match &mut self.popup {
            Some(Popup::Settings { dialog, menu: None }) => Some(&mut dialog.bindings),
            _ => None,
        }
    }
}
