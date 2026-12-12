use std::collections::HashMap;

use masonry::core::{NewWidget, PropertySet, Widget, WidgetId};
use masonry::layout::Length;
use masonry::properties::Gap;
use masonry::properties::types::CrossAxisAlignment;
use masonry::widgets::{Flex, FlexBasis, FlexParams, SizedBox};

use super::Binding;
use super::controls::{DropdownButton, InputBox, Segmented, Swatch, Switch};
use super::schema::{self, Action, ButtonIcon, Control, Indicator, Row, Tone};
use crate::i18n::t;
use crate::ui::editor::TextEditor;
use crate::ui::handle::Handle;
use crate::ui::text::selectable;
use crate::ui::tokens::size;
use crate::ui::widgets::{ControlSize, IconButton, IconView, Label, Leading, Paint, TextButton, Variant, kbd};
use crate::ui::{icons, style};

pub(super) const LEADING: Leading = Leading::Times(1.21);

pub(super) fn status(text: &str, tone: Tone) -> NewWidget<Label> {
    let paint: Paint = match tone {
        Tone::Muted => crate::ui::theme::hint,
        Tone::Secondary => |t| t.text_secondary,
        Tone::Danger => |t| t.text_danger,
        Tone::Success => |t| t.icon_success,
    };
    selectable(text, paint, None, LEADING)
}

fn text_field(value: &str, centered: bool) -> NewWidget<TextEditor> {
    let mut field = TextEditor::single_line(value).styled(|| style::ui_text(size::INPUT_CONTENT_HEIGHT as f32));
    if centered {
        field = field.centered();
    }
    NewWidget::new(field).with_class(style::FIELD)
}

fn plain_input(
    bindings: &mut HashMap<WidgetId, Binding>,
    field: NewWidget<TextEditor>,
    binding: Option<Binding>,
    commit: bool,
) -> NewWidget<dyn Widget> {
    let handle = Handle::of(&field);
    let bound = binding.is_some();
    if let Some(binding) = binding {
        bindings.insert(field.id(), binding);
    }
    let input = InputBox::new(field, size::INPUT_WIDTH);
    if commit && bound {
        bindings.insert(input.id(), Binding::Commit(handle));
    }
    input.erased()
}

fn stepper_input(bindings: &mut HashMap<WidgetId, Binding>, setter: Option<schema::Setter>, number: &schema::Number) -> NewWidget<dyn Widget> {
    let field = text_field(&schema::format_number(number.value), true);
    let field_id = field.id();
    let step = |icon, label: &str, enabled: bool| NewWidget::new(IconButton::new(icon, t(label)).inline()).disabled(!enabled);
    let minus = step(icons::MINUS, "common.decrease", number.value > number.min);
    let plus = step(icons::PLUS, "common.increase", number.value < number.max);
    let (minus_id, plus_id) = (minus.id(), plus.id());
    if let Some(setter) = setter {
        bindings.insert(field_id, Binding::Number { setter, number: number.clone(), minus: Some(minus_id), plus: Some(plus_id) });
        bindings.insert(minus_id, Binding::Step { field: field_id, direction: -1.0 });
        bindings.insert(plus_id, Binding::Step { field: field_id, direction: 1.0 });
    }
    let inner = Flex::row().cross_axis_alignment(CrossAxisAlignment::Center).with_fixed(minus).with(field, 1.0).with_fixed(plus);
    let inner = NewWidget::new(inner).with_props(PropertySet::new().with(Gap::new(Length::px(size::INPUT_GAP))));
    let control = ControlSize::M.fit();
    let width = 4.0 * size::FONT_SIZE_UI_BASE * 0.6 + 2.0 * control.field_content() + 2.0 * size::INPUT_GAP + 2.0 * control.field_padding().0;
    InputBox::new(inner, width.ceil()).erased()
}

fn color_input(bindings: &mut HashMap<WidgetId, Binding>, setter: Option<schema::Setter>, hex: &str) -> NewWidget<dyn Widget> {
    let field = text_field(&hex.to_uppercase(), false);
    let swatch = Swatch::new();
    if let Some(setter) = setter {
        bindings.insert(field.id(), Binding::Text { setter, commit: false, value: hex.to_owned() });
        bindings.insert(swatch.id(), Binding::Color(setter));
    }
    let inner = Flex::row().cross_axis_alignment(CrossAxisAlignment::Center).with_fixed(swatch).with(field, 1.0);
    let inner = NewWidget::new(inner).with_props(PropertySet::new().with(Gap::new(Length::px(size::GAP_MD))));
    InputBox::new(inner, size::INPUT_WIDTH).erased()
}

fn buttons_row(buttons: &[schema::Button], indicator: Option<Indicator>, bindings: &mut HashMap<WidgetId, Binding>) -> NewWidget<dyn Widget> {
    let mut flex = Flex::row().cross_axis_alignment(CrossAxisAlignment::Center);
    if let Some(indicator) = indicator {
        let (icon, color): (_, crate::ui::widgets::Paint) = match indicator {
            Indicator::Syncing => (icons::REFRESH_CW, |t| t.icon_warning),
            Indicator::Failed => (icons::TRIANGLE_ALERT, |t| t.icon_muted),
        };
        let view = IconView::new(icon, size::SIZE_32, size::SIZE_20, 1.2, color);
        flex = flex.with_fixed(if indicator == Indicator::Syncing { IconView::spinning(view) } else { view });
    }
    for button in buttons {
        let (widget, grow) = match button.icon {
            Some(icon) => {
                let icon = match icon {
                    ButtonIcon::Folder => icons::FOLDER,
                    ButtonIcon::Trash => icons::TRASH,
                    ButtonIcon::Upload => icons::UPLOAD,
                    ButtonIcon::Copy => icons::COPY,
                    ButtonIcon::Copied => icons::CHECK,
                    ButtonIcon::More => icons::MORE_HORIZONTAL,
                };
                (NewWidget::new(IconButton::new(icon, &button.label)).disabled(!button.enabled).erased(), 0.0)
            }
            None => {
                let text = TextButton::new(&button.label, Variant::Secondary);
                let text = if matches!(button.action, Action::OpenUrl(_)) { text.icon_after(icons::ARROW_UP_RIGHT) } else { text };
                (NewWidget::new(text).disabled(!button.enabled).erased(), 1.0)
            }
        };
        bindings.insert(widget.id(), Binding::Button(button.action.clone()));
        flex = flex.with(widget, FlexParams::new(grow, FlexBasis::Auto, None));
    }
    NewWidget::new(flex).with_props(PropertySet::new().with(Gap::new(Length::px(size::GAP_MD)))).erased()
}

pub(super) fn control_widget(row: &Row, bindings: &mut HashMap<WidgetId, Binding>) -> NewWidget<dyn Widget> {
    let setter = row.setter;
    match &row.control {
        Control::Switch(on) => {
            let widget = Switch::new(*on, &row.label);
            if let Some(setter) = setter {
                bindings.insert(widget.id(), Binding::Switch(setter));
            }
            widget.erased()
        }
        Control::Locked(on) => Switch::locked(*on, &row.label).erased(),
        Control::Buttons(buttons) => buttons_row(buttons, None, bindings),
        Control::Indicated(buttons, indicator) => buttons_row(buttons, Some(*indicator), bindings),
        Control::Status { .. } => NewWidget::new(SizedBox::empty()).erased(),
        Control::Segmented { options, selected } => {
            let widget = Segmented::new(options.clone(), *selected);
            if let Some(setter) = setter {
                bindings.insert(widget.id(), Binding::Choice(setter));
            }
            widget.erased()
        }
        Control::Dropdown { options, selected } => {
            let widget = DropdownButton::new(options.get(*selected).map_or("", String::as_str));
            if let Some(setter) = setter {
                bindings.insert(widget.id(), Binding::Dropdown { setter, options: options.clone(), selected: *selected });
            }
            widget.erased()
        }
        Control::Number(number) if number.stepper => stepper_input(bindings, setter, number),
        Control::Number(number) => {
            let field = text_field(&schema::format_number(number.value), false);
            let binding = setter.map(|setter| Binding::Number { setter, number: number.clone(), minus: None, plus: None });
            plain_input(bindings, field, binding, number.commit)
        }
        Control::Text { value, commit } => {
            let binding = setter.map(|setter| Binding::Text { setter, commit: *commit, value: value.clone() });
            plain_input(bindings, text_field(value, false), binding, *commit)
        }
        Control::Color(hex) => color_input(bindings, setter, hex),
        Control::Kbd(keys) => kbd(keys, size::SPACE_4, |t| t.search_key_hint_color).erased(),
    }
}
