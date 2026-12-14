use masonry::core::{NewWidget, WidgetId};
use masonry::widgets::Flex;

use super::icons;
use super::widgets::{ControlSize, IconButton, TextButton, Variant};
use crate::i18n::{t, t_with};

pub struct UpdateBar {
    pub install: WidgetId,
    pub close: WidgetId,
}

pub fn update_bar(version: &str) -> (NewWidget<Flex>, UpdateBar) {
    let install = NewWidget::new(TextButton::new(t("update.install"), Variant::Primary).size(ControlSize::S));
    let close = NewWidget::new(IconButton::new(icons::X, t("common.close")));
    let ids = UpdateBar { install: install.id(), close: close.id() };
    (super::notice::notice(&t_with("settings.system.updatesAvailable", &[("version", version)]), |row| row.with_fixed(install).with_fixed(close)), ids)
}
