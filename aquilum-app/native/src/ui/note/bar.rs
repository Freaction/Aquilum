use masonry::app::RenderRoot;
use masonry::core::{NewWidget, PropertySet, Widget, WidgetId};
use masonry::layout::Length;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use masonry::properties::{Gap, Padding};
use masonry::widgets::{Flex, SizedBox};

use crate::i18n::t;
use crate::ui::handle::Handle;
use crate::ui::icons;
use crate::ui::keymap::Command;
use crate::ui::style;
use crate::ui::tokens::size;
use crate::ui::widgets::{BAR_HEIGHT, Caption, ControlSize, IconButton, Slot, TextButton, Variant};

pub struct Head<'a> {
    pub name: &'a str,
    pub actions: Option<&'a str>,
    pub steps: (bool, bool),
    pub focus_mode: bool,
    pub compact: bool,
}

#[derive(Clone, Copy)]
pub enum Button {
    Step(isize),
    Focus,
    More,
}

pub struct Bar {
    pub back: WidgetId,
    pub forward: WidgetId,
    pub focus: WidgetId,
    pub more: Option<WidgetId>,
    pub name: Handle<Caption>,
    focus_button: Handle<TextButton>,
    focus_shown: Handle<Slot>,
    name_shown: Handle<Slot>,
    hidden: Vec<Handle<Slot>>,
}

impl Bar {
    pub fn set_focus(&self, root: &mut RenderRoot, focus: bool, compact: bool) {
        self.focus_button.edit(root, |mut b| TextButton::set_pressed(&mut b, focus));
        self.focus_shown.edit(root, |mut v| Slot::set_shown(&mut v, !compact));
        self.name_shown.edit(root, |mut v| Slot::set_shown(&mut v, !focus && !compact));
        for shown in &self.hidden {
            shown.edit(root, |mut v| Slot::set_shown(&mut v, !focus));
        }
    }

    pub fn button(&self, id: WidgetId) -> Option<Button> {
        let buttons = [(Some(self.back), Button::Step(-1)), (Some(self.forward), Button::Step(1)), (Some(self.focus), Button::Focus), (self.more, Button::More)];
        buttons.into_iter().find(|(button, _)| *button == Some(id)).map(|(_, pressed)| pressed)
    }
}

pub fn page(view: NewWidget<impl Widget>, head: Head<'_>) -> (NewWidget<dyn Widget>, Bar) {
    let (bar, ids) = bar(head, None);
    let page = Flex::column().cross_axis_alignment(CrossAxisAlignment::Stretch).with_fixed(bar).with(view, 1.0);
    (NewWidget::new(page).with_class(style::EDITOR).erased(), ids)
}

pub fn bar(head: Head<'_>, search: Option<NewWidget<Slot>>) -> (NewWidget<SizedBox>, Bar) {
    let Head { name, actions, steps: (can_back, can_forward), focus_mode, compact } = head;
    let gap = || PropertySet::new().with(Gap::new(Length::px(size::SPACE_4)));
    let back = NewWidget::new(IconButton::new(icons::ARROW_LEFT, t("editor.back")).keys(Command::Back)).disabled(!can_back);
    let forward = NewWidget::new(IconButton::new(icons::ARROW_RIGHT, t("editor.forward")).keys(Command::Forward)).disabled(!can_forward);
    let (back_id, forward_id) = (back.id(), forward.id());
    let steps = Flex::row().cross_axis_alignment(CrossAxisAlignment::Center).with_fixed(back).with_fixed(forward);
    let steps = Slot::shown(NewWidget::new(steps).with_props(gap()), !focus_mode);
    let mut hidden = vec![Handle::of(&steps)];
    let focus = NewWidget::new(TextButton::new(t("editor.focusMode"), Variant::Ghost).keys(Command::FocusMode).size(ControlSize::Xs).pressed(focus_mode));
    let focus_id = focus.id();
    let focus_button = Handle::of(&focus);
    let focus = Slot::shown(focus, !compact);
    let focus_shown = Handle::of(&focus);
    let caption = NewWidget::new(Caption::new(name));
    let name = Handle::of(&caption);
    let caption = Slot::shown(caption, !focus_mode && !compact);
    let name_shown = Handle::of(&caption);
    let mut right = Flex::row().cross_axis_alignment(CrossAxisAlignment::Center).with_fixed(focus);
    if let Some(search) = search {
        hidden.push(Handle::of(&search));
        right = right.with_fixed(search);
    }
    let more = actions.map(|actions| NewWidget::new(IconButton::new(icons::MORE_HORIZONTAL, actions.to_owned())));
    let more_id = more.as_ref().map(NewWidget::id);
    if let Some(more) = more {
        right = right.with_fixed(more);
    }
    let toolbar = Flex::row().main_axis_alignment(MainAxisAlignment::SpaceBetween).cross_axis_alignment(CrossAxisAlignment::Center);
    let toolbar = toolbar.with_fixed(steps).with(caption, 1.0).with_fixed(NewWidget::new(right).with_props(gap()));
    let toolbar = NewWidget::new(SizedBox::new(NewWidget::new(toolbar)).height(Length::px(BAR_HEIGHT)))
        .with_props(PropertySet::new().with(Padding::all(Length::px(size::SPACE_4))).with(Gap::new(Length::px(size::SPACE_8))))
        .with_class(style::EDITOR);
    (toolbar, Bar { back: back_id, forward: forward_id, focus: focus_id, more: more_id, name, focus_button, focus_shown, name_shown, hidden })
}
