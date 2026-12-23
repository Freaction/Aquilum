use masonry::app::RenderRoot;
use masonry::core::{ErasedAction, WidgetId};

use super::file_menu::FileMenu;
use super::{App, Outcome, Popup};
use crate::ui::dialog::DialogAnswer;
use crate::ui::editor::TextAction;
use crate::ui::menu::MenuChoice;
use crate::ui::settings::Pane;
use crate::ui::viewer::ViewerAction;
use crate::ui::widgets::Pressed;

impl Popup {
    fn cancel(&self) -> (WidgetId, ErasedAction) {
        let dialog = |layer: WidgetId| (layer, Box::new(DialogAnswer::Cancel) as ErasedAction);
        let menu = |layer: WidgetId| (layer, Box::new(MenuChoice::Dismissed) as ErasedAction);
        match self {
            Popup::FileMenu(FileMenu { layer, .. }) | Popup::Menu { layer, .. } | Popup::SortMenu { layer, .. } | Popup::TabsMenu { layer, .. } => menu(*layer),
            Popup::Settings { menu: Some(open), .. } => menu(open.layer),
            Popup::Settings { dialog: settings, .. } => match &settings.confirm {
                Some((confirm, _)) => dialog(confirm.layer),
                None if settings.pane() == Pane::Detail => (settings.back, Box::new(Pressed)),
                None if settings.pane() == Pane::List && settings.terms.is_some() => (settings.filter.field.id(), Box::new(TextAction::Cancelled)),
                None => dialog(settings.layer),
            },
            Popup::Confirm(ids, _) => dialog(ids.layer),
            Popup::Workspaces(state) => state.cancel(),
            Popup::Search(state) => dialog(state.layer),
            Popup::Templates(state) => dialog(state.layer),
            Popup::Viewer { layer } => (*layer, Box::new(ViewerAction::Closed)),
        }
    }
}

impl App {
    pub(in crate::app) fn back(&mut self, root: &mut RenderRoot) -> Outcome {
        if self.editor_menu.is_some() {
            self.close_editor_menu(root);
            return Outcome::default();
        }
        if let Some((layer, action)) = self.popup.as_ref().map(Popup::cancel) {
            if action.downcast_ref::<MenuChoice>().is_some() {
                root.remove_layer(layer);
            }
            return self.on_action(root, layer, action);
        }
        if self.interface.screen().drawer.is_some() {
            self.set_drawer(root, None);
        } else if self.renaming_tab.is_some() {
            self.cancel_tab_rename(root);
        } else if self.find.is_some() {
            self.close_find(root);
        } else {
            let outcome = self.navigate(root, -1);
            if !outcome.title {
                crate::system::leave();
            }
            return outcome;
        }
        Outcome::default()
    }
}
