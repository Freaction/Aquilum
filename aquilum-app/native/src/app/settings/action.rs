use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};
use masonry::kurbo::Point;

use super::bindings::same_setter;
use super::{App, Effect, OpenMenu, Outcome, Popup};
use crate::ui::dialog::DialogAnswer;
use crate::ui::menu::{Menu, MenuChoice};
use crate::ui::settings::Binding;
use crate::ui::settings::row::SettingRow;
use crate::ui::settings::controls::{Changed, DropdownButton, Picked};
use crate::ui::settings::schema::{Action, Value};
use crate::ui::widgets::Pressed;

impl App {
    pub(in crate::app) fn on_settings_action(&mut self, root: &mut RenderRoot, id: WidgetId, action: &ErasedAction) -> Outcome {
        self.typing = None;
        let Some(Popup::Settings { mut dialog, menu }) = self.popup.take_if(|popup| matches!(popup, Popup::Settings { .. })) else { return Outcome::default() };
        let mut effect = Effect::None;

        if let Some((confirm, wipe)) = dialog.confirm.take() {
            let Some(answer) = confirm.answer(id, action) else {
                dialog.confirm = Some((confirm, wipe));
                self.popup = Some(Popup::Settings { dialog, menu });
                return Outcome::default();
            };
            crate::ui::dialog::close(root, confirm.layer);
            root.focus_on(Some(dialog.layer));
            if answer == DialogAnswer::Confirm {
                self.wipe(root, wipe);
                effect = Effect::Content;
            }
            return self.keep(dialog, menu, effect, root);
        }

        if let Some(picked) = action.downcast_ref::<Picked>() {
            let Some(menu) = menu else {
                self.popup = Some(Popup::Settings { dialog, menu: None });
                return Outcome::default();
            };
            let hex = match picked {
                Picked::Color(hex) => {
                    self.preview_color(root, &mut dialog, menu.button, hex);
                    self.popup = Some(Popup::Settings { dialog, menu: Some(menu) });
                    return Outcome::default();
                }
                Picked::Closed(hex) => hex.clone(),
            };
            root.focus_on(Some(dialog.layer));
            if let Some(&Binding::Color(setter)) = dialog.bindings.get(&menu.button) {
                effect = self.apply(setter, Value::Text(hex));
            }
            return self.keep(dialog, None, effect, root);
        }

        if let Some(menu) = menu {
            if !root.has_widget(menu.button) {
                if root.has_widget(menu.layer) { root.remove_layer(menu.layer); }
                self.popup = Some(Popup::Settings { dialog, menu: None });
                self.refresh_settings(root);
                return Outcome::default();
            }
            if id == menu.button && matches!(action.downcast_ref::<Changed>(), Some(Changed::OpenColor(_))) {
                root.remove_layer(menu.layer);
                root.focus_on(Some(dialog.layer));
                if let Some(&Binding::Color(setter)) = dialog.bindings.get(&menu.button) {
                    let typed = dialog.bindings.values().find_map(|b| match b {
                        Binding::Text { setter: s, value, .. } if same_setter(*s, setter) => Some(value.clone()),
                        _ => None,
                    });
                    if let Some(hex) = typed {
                        effect = self.apply(setter, Value::Text(hex));
                    }
                }
                return self.keep(dialog, None, effect, root);
            }
            if id == menu.button && matches!(action.downcast_ref::<Changed>(), Some(Changed::OpenMenu(_))) {
                root.remove_layer(menu.layer);
                root.edit_widget(menu.button, |mut w| DropdownButton::set_open(&mut w.downcast(), false));
                root.focus_on(Some(dialog.layer));
                self.popup = Some(Popup::Settings { dialog, menu: None });
                return Outcome::default();
            }
            if action.downcast_ref::<MenuChoice>().is_some() && matches!(dialog.bindings.get(&menu.button), Some(Binding::Dropdown { .. })) {
                root.edit_widget(menu.button, |mut w| DropdownButton::set_open(&mut w.downcast(), false));
            }
            match action.downcast_ref::<MenuChoice>() {
                Some(MenuChoice::Item(index)) => {
                    root.remove_layer(menu.layer);
                    if let Some(Binding::Button(Action::Menu(items))) = dialog.bindings.get(&menu.button) {
                        let chosen = items[*index].action.clone();
                        effect = self.press(root, &mut dialog, chosen);
                    } else if let Some(Binding::Dropdown { setter, options, selected }) = dialog.bindings.get_mut(&menu.button) {
                        *selected = *index;
                        let label = options.get(*index).cloned().unwrap_or_default();
                        let setter = *setter;
                        root.edit_widget(menu.button, |mut w| DropdownButton::set_label(&mut w.downcast(), &label));
                        let value = match &menu.devices {
                            Some(devices) => Value::Text(index.checked_sub(1).and_then(|at| devices.get(at)).map(|device| device.id.clone()).unwrap_or_default()),
                            None => Value::Index(*index),
                        };
                        effect = self.apply(setter, value);
                    }
                    root.focus_on(Some(dialog.layer));
                    self.popup = Some(Popup::Settings { dialog, menu: None });
                }
                Some(MenuChoice::Dismissed) => {
                    root.focus_on(Some(dialog.layer));
                    self.popup = Some(Popup::Settings { dialog, menu: None });
                }
                None | Some(MenuChoice::Hover(_) | MenuChoice::Sub(..)) => self.popup = Some(Popup::Settings { dialog, menu: Some(menu) }),
            }
            let outcome = self.finish(root, effect);
            if matches!(&self.popup, Some(Popup::Settings { menu: None, .. })) {
                self.refresh_settings(root);
            }
            return outcome;
        }

        let closing = (id == dialog.layer && matches!(action.downcast_ref::<DialogAnswer>(), Some(DialogAnswer::Cancel)))
            || (dialog.is_close(id) && action.downcast_ref::<Pressed>().is_some());
        if closing {
            self.dictation.watch(false);
            crate::ui::dialog::close(root, dialog.layer);
            return Outcome::default();
        }

        let query = dialog.filter.typed(root, id, action);
        let tab = dialog.pressed(id, action);
        let back = id == dialog.back && action.downcast_ref::<Pressed>().is_some();
        if query.is_some() || tab.is_some() || back {
            if let Some(query) = query {
                self.find_settings(root, &mut dialog, &query);
            } else if let Some(tab) = tab {
                self.open_settings_tab(root, &mut dialog, &tab);
            } else {
                dialog.show_list(root, true);
            }
            self.popup = Some(Popup::Settings { dialog, menu: None });
            return Outcome::default();
        }

        let (mut effect, mut menu) = self.on_binding(root, &mut dialog.bindings, id, action);
        if action.downcast_ref::<Pressed>().is_some()
            && let Some(Binding::Button(button)) = dialog.bindings.get(&id)
        {
            match button.clone() {
                Action::Menu(items) => {
                    let labels: Vec<&str> = items.iter().map(|item| item.label.as_str()).collect();
                    let list = Menu::new("", &labels);
                    let anchor = |button: masonry::core::WidgetRef<'_, dyn masonry::core::Widget>| button.downcast::<SettingRow>().and_then(|row| row.children().last().map(|sign| sign.ctx().bounding_box()));
                    let (layer, trigger) = (list.id(), root.get_widget(id).map(|button| anchor(button).unwrap_or_else(|| button.ctx().bounding_box())));
                    root.add_layer(list, Point::ZERO);
                    self.place_layer(root, layer, trigger.unwrap_or_default());
                    root.focus_on(Some(layer));
                    menu = Some(OpenMenu { layer, button: id, devices: None });
                }
                button => effect = self.press(root, &mut dialog, button),
            }
        }
        self.keep(dialog, menu, effect, root)
    }
}
