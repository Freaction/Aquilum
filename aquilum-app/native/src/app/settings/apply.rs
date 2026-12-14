use super::*;

impl App {
    pub(in crate::app) fn apply(&mut self, setter: Setter, value: Value) -> Effect {
        match setter {
            Setter::Scale => {
                let Value::Number(percent) = value else { return Effect::None };
                if self.interface.set_scale(percent / 100.0) { Effect::Rescale } else { Effect::None }
            }
            Setter::Autostart => {
                let Value::Bool(on) = value else { return Effect::None };
                if !crate::autostart::set(on) {
                    report!("автозапуск не изменён");
                }
                Effect::Content
            }
            Setter::HomePage => {
                let (Value::Text(page), Some(root)) = (value, self.tree.root()) else { return Effect::None };
                if let Err(error) = self.workspace.core.ui_state.set_home_page(&root.to_string_lossy(), page.trim()) {
                    report!("домашняя страница не сохранена: {error:?}");
                }
                self.refresh_home();
                Effect::None
            }
            Setter::Microphone | Setter::Playback => self.choose_dictation_device(matches!(setter, Setter::Microphone), value),
            Setter::SignIn(at) => {
                if let (Some(draft), Value::Text(text)) = (&mut self.sign_in, value) {
                    draft.fields[at] = text;
                }
                Effect::None
            }
            Setter::VaultSync(set) => {
                let Some(root) = self.tree.root().map(Path::to_path_buf) else { return Effect::None };
                self.update_sync(&root, |sync| set(sync, &value));
                Effect::Content
            }
            Setter::Config(set) => {
                let core = &self.workspace.core;
                let before = core.settings.get_config();
                let mut after = before.clone();
                set(&mut after, &value);
                let dictation_changed = before.dictation.show_button != after.dictation.show_button || before.dictation.source != after.dictation.source;
                let language_changed = before.ui.language != after.ui.language;
                let colors_changed = before.ui.theme != after.ui.theme || before.ui.night != after.ui.night || before.ui.primary_color != after.ui.primary_color;
                let fonts_changed = before.ui.font != after.ui.font
                    || before.editor.font != after.editor.font
                    || before.editor.line_height != after.editor.line_height
                    || before.editor.max_width_ch != after.editor.max_width_ch;
                let mcp_changed = before.mcp != after.mcp;
                let retention = before.trash.retention_days != after.trash.retention_days || before.history.retention_days != after.history.retention_days;
                let analysis_changed = before.analysis != after.analysis || before.search != after.search;
                let methods_toggled = crate::links::Method::enabled(&before).is_empty() != crate::links::Method::enabled(&after).is_empty();
                let smart = crate::ui::editor::Smart::from_config(&after);
                let smart_changed = smart != crate::ui::editor::Smart::from_config(&before);
                crate::ui::motion::set(after.ui.animations);
                let rows_changed = before.ui.animations != after.ui.animations
                    || (before.ui.theme == "night") != (after.ui.theme == "night")
                    || before.analysis.enable_bm25f != after.analysis.enable_bm25f
                    || before.updates.auto != after.updates.auto
                    || before.templates.folder != after.templates.folder
                    || before.dictation.model != after.dictation.model
                    || mcp_changed
                    || retention;
                if let Err(error) = core.settings.update_config(after) {
                    report!("настройки не сохранены: {error}");
                    return Effect::None;
                }
                if mcp_changed {
                    core.apply_mcp_settings();
                }
                if retention {
                    self.cleanup_retention();
                }
                if language_changed || methods_toggled {
                    Effect::Everything
                } else if fonts_changed || colors_changed {
                    Effect::Restyle(fonts_changed, rows_changed)
                } else if dictation_changed {
                    Effect::Dictation
                } else if rows_changed {
                    Effect::Content
                } else if analysis_changed {
                    Effect::Panel
                } else if smart_changed {
                    Effect::Smart(smart)
                } else {
                    Effect::None
                }
            }
        }
    }

    pub(super) fn refresh_analysis(&mut self, root: &mut RenderRoot) {
        if self.panel_mode() == crate::links::Mode::Analysis {
            self.request_panel(root);
        }
    }
}
