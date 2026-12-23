use masonry::core::{NewWidget, PropertySet, Widget};
use masonry::layout::Length;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use masonry::properties::{BorderWidth, CornerRadius, Gap, Padding};
use masonry::widgets::Flex;

use super::{Binding, Parts};
use super::control::{LEADING, control_widget, status};
use super::row::SettingRow;
use super::schema::{Action, Block, Control, Row, Tone};
use crate::ui::scroll::ScrollArea;
use crate::ui::text::selectable;
use crate::ui::tokens::{number, size};
use crate::ui::widgets::{Countdown, Font, IconView, Label, Leading, LogoView, Rule, Scale};
use crate::ui::{icons, style};

pub(super) fn rows_column(rows: Vec<Row>, parts: &mut Parts) -> Flex {
    let mut column = Flex::column().cross_axis_alignment(CrossAxisAlignment::Stretch);
    let count = rows.len();
    for (i, row) in rows.into_iter().enumerate() {
        column = column.with_fixed(row_widget(row, parts));
        if i + 1 < count {
            column = column.with_fixed(Rule::divider());
        }
    }
    column
}

pub(super) fn block_widget(block: Block, parts: &mut Parts) -> NewWidget<Flex> {
    let title = selectable(&block.title, |t| t.text_secondary, Some(600.0), Leading::Px(size::SIZE_20 as f32));
    parts.entry(&title, None);
    let title = NewWidget::new(Flex::row().with(title, 1.0))
        .with_props(PropertySet::new().with(Padding {
            top: Length::px(size::GAP_XL),
            bottom: Length::px(size::GAP_LG),
            left: Length::px(size::GAP_LG),
            right: Length::px(size::GAP_LG),
        }));
    let card = NewWidget::new(rows_column(block.rows, parts)).with_class(style::CARD).with_props(
        PropertySet::new()
            .with(CornerRadius { radius: Length::px(size::RADIUS_2XL) })
            .with(Padding { top: Length::ZERO, bottom: Length::ZERO, left: Length::px(size::GAP_XL), right: Length::px(size::GAP_XL) }),
    );
    NewWidget::new(Flex::column().cross_axis_alignment(CrossAxisAlignment::Stretch).with_fixed(title).with_fixed(card))
}

fn row_widget(mut row: Row, parts: &mut Parts) -> NewWidget<dyn Widget> {
    let nested = std::mem::take(&mut row.nested);
    let name = selectable(&row.label, |t| t.text_secondary, None, LEADING);
    let description = row.description.as_ref().map(|text| if row.alert { status(text, Tone::Danger) } else { selectable(text, crate::ui::theme::hint, None, LEADING) });
    parts.entry(&name, description.as_ref());
    let below = match &row.code {
        Some(code) => Some(code_block(code)),
        None if !nested.is_empty() => Some(framed(rows_column(nested, parts), size::GAP_XL)),
        None => None,
    };
    let mut text = Flex::column().main_axis_alignment(MainAxisAlignment::Center).cross_axis_alignment(CrossAxisAlignment::Stretch);
    text = match &row.tag {
        Some((tag, tone)) => text.with_fixed(NewWidget::new(Flex::row().with_fixed(name).with_fixed(status(tag, *tone))).with_props(PropertySet::new().with(Gap::new(Length::px(size::GAP_LG))))),
        None => text.with_fixed(name),
    };
    if let Some(description) = description {
        text = text.with_fixed(if row.alert { alert(description) } else { description.erased() });
    }
    if let Some((at, format)) = row.countdown {
        text = text.with_fixed(Countdown::new(at, format, crate::ui::theme::hint, LEADING));
    }
    if let Control::Status { text: line, tone } = &row.control {
        text = text.with_fixed(status(line, *tone));
    }
    let text = NewWidget::new(text).with_props(PropertySet::new().with(Gap::new(Length::px(size::GAP_SM))));
    let text = match row.logo {
        Some(logo) => NewWidget::new(Flex::row().with_fixed(LogoView::new(logo)).with(text, 1.0)).with_props(PropertySet::new().with(Gap::new(Length::px(size::GAP_LG)))),
        None => text,
    };
    let control = match &row.press {
        Some(action) => {
            let sign = if matches!(action, Action::Menu(_)) { icons::MORE_HORIZONTAL } else { icons::CHEVRON_RIGHT };
            let chevron = IconView::new(sign, size::SIZE_20, size::SIZE_16, number::ICON_BUTTON_ICON_STROKE, |t| t.icon_muted);
            NewWidget::new(Flex::row().cross_axis_alignment(CrossAxisAlignment::Center).with_fixed(control_widget(&row, &mut parts.bindings)).with_fixed(chevron)).erased()
        }
        None => control_widget(&row, &mut parts.bindings),
    };
    let line = SettingRow::new(text, control, row.press.is_some());
    if let Some(action) = row.press.clone() {
        parts.bindings.insert(line.id(), Binding::Button(action));
    }
    let Some(below) = below else {
        return line.with_props(PropertySet::new().with(Padding::from_vh(Length::px(size::GAP_XL), Length::ZERO))).erased();
    };
    let line = line.with_props(PropertySet::new().with(Padding {
        top: Length::px(size::GAP_XL),
        bottom: Length::px(size::GAP_LG),
        left: Length::ZERO,
        right: Length::ZERO,
    }));
    let column = Flex::column().cross_axis_alignment(CrossAxisAlignment::Stretch).with_fixed(line).with_fixed(below);
    let column = NewWidget::new(column).with_props(PropertySet::new().with(Padding {
        top: Length::ZERO,
        bottom: Length::px(size::GAP_XL),
        left: Length::ZERO,
        right: Length::ZERO,
    }));
    if row.code.is_none() {
        parts.bindings.insert(column.id(), Binding::Group);
    }
    column.erased()
}

fn alert(description: NewWidget<Label>) -> NewWidget<dyn Widget> {
    let line = (crate::ui::theme::ui_font_settings().size * 1.21).round() as f64;
    let icon = IconView::new(icons::TRIANGLE_ALERT, line, size::ICON_BUTTON_ICON_SIZE, number::ICON_BUTTON_ICON_STROKE, |t| t.icon_danger);
    let row = Flex::row().cross_axis_alignment(CrossAxisAlignment::Start).with_fixed(icon).with(description, 1.0);
    NewWidget::new(row).with_props(PropertySet::new().with(Gap::new(Length::px(size::GAP_SM)))).erased()
}

fn framed(content: Flex, side: f64) -> NewWidget<Flex> {
    let edge = PropertySet::new().with(BorderWidth { width: Length::px(size::BORDER_1) }).with(CornerRadius { radius: Length::px(size::BLOCK_RADIUS) });
    NewWidget::new(content).with_props(edge.with(Padding::from_vh(Length::ZERO, Length::px(side)))).with_class(style::BLOCK)
}

fn code_block(code: &str) -> NewWidget<Flex> {
    let text = Label::new(code, |t| t.text_secondary)
        .selectable()
        .font(Font::Mono)
        .scale(Scale::Small)
        .leading(Leading::Times(number::FONT_LINE_HEIGHT_NORMAL as f32))
        .nowrap();
    let text = NewWidget::new(text).with_props(PropertySet::new().with(Padding::all(Length::px(size::GAP_LG))));
    framed(Flex::column().cross_axis_alignment(CrossAxisAlignment::Stretch).with_fixed(NewWidget::new(ScrollArea::horizontal(text))), 0.0)
}
