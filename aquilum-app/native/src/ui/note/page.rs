use masonry::core::{NewWidget, PropertySet, Widget, WidgetId};
use masonry::layout::Length;
use masonry::properties::types::CrossAxisAlignment;
use masonry::properties::Padding;
use masonry::widgets::{Flex, SizedBox};

use super::bar::{Bar, Head, bar};
use super::column::EditorColumn;
use super::metadata::metadata_widget;
use super::title::TitleField;
use crate::i18n::t;
use crate::ui::editor::TextEditor;
use crate::ui::handle::Handle;
use crate::ui::icons;
use crate::ui::keymap::Command;
use crate::ui::scroll::ScrollArea;
use crate::ui::style;
use crate::ui::tokens::size;
use crate::ui::widgets::{IconButton, Slot};

pub struct NoteView<'a> {
    pub file_name: &'a str,
    pub title: &'a str,
    pub body: crop::Rope,
    pub metadata: Option<bool>,
    pub can_back: bool,
    pub can_forward: bool,
    pub focus_mode: bool,
    pub compact: bool,
    pub wide: bool,
    pub hero: crate::ui::book::HeroView,
    pub resolver: Option<std::sync::Arc<dyn crate::ui::editor::resolve::Resolver>>,
    pub smart: crate::ui::editor::Smart,
    pub wake: std::sync::Arc<dyn Fn() + Send + Sync>,
}

pub struct NoteIds {
    pub bar: Bar,
    pub search: WidgetId,
    pub error_slot: Handle<Slot>,
    pub title_box: Handle<TitleField>,
    pub title: Handle<TextEditor>,
    pub metadata: Handle<Slot>,
    pub body: Handle<crate::ui::editor::TextEditor>,
    pub hero: (Handle<crate::ui::book::Hero>, crate::ui::book::HeroIds),
    pub hero_slot: Handle<Slot>,
    pub spacer: Handle<SizedBox>,
    pub wrapper: Handle<Flex>,
    pub column: Handle<EditorColumn>,
    pub scroll: Handle<ScrollArea<Flex>>,
    pub find: Handle<Slot>,
}

pub struct HeroParts {
    pub widget: NewWidget<dyn Widget>,
    pub hero: (Handle<crate::ui::book::Hero>, crate::ui::book::HeroIds),
    pub top: f64,
    pub inset: f64,
}

pub fn hero_parts(view: crate::ui::book::HeroView) -> HeroParts {
    let bare = view.cover.is_none() && view.book.is_none();
    let (hero, ids) = crate::ui::book::hero(view);
    let (top, inset) = if bare { (size::EDITOR_PADDING_Y, 0.0) } else { (size::SPACE_24, size::EDITOR_PADDING_X * 2.0) };
    HeroParts { hero: (Handle::of(&hero), ids), widget: hero.erased(), top, inset }
}

pub fn page(view: NoteView<'_>) -> (NewWidget<Flex>, NoteIds) {
    let search = NewWidget::new(IconButton::new(icons::SEARCH, t("editor.findInNote")).keys(Command::FindInNote));
    let search_id = search.id();
    let search = Slot::shown(search, !view.focus_mode);
    let actions = t("editor.noteActions");
    let head = Head { name: view.file_name, actions: Some(&actions), steps: (view.can_back, view.can_forward), focus_mode: view.focus_mode, compact: view.compact };
    let (toolbar, bar) = bar(head, Some(search));

    let error_slot = Slot::fit(NewWidget::new(SizedBox::empty()).erased());
    let error_slot_handle = Handle::of(&error_slot);

    let title_area = NewWidget::new(TextEditor::single_line(view.title).wrapping().styled(style::editor_title)).with_class(style::EDITOR_TEXT);
    let title = Handle::of(&title_area);
    let title_field = TitleField::new(title_area, view.title.is_empty());
    let title_box = Handle::of(&title_field);

    let metadata = Slot::fit(metadata_widget(view.metadata));
    let metadata_handle = Handle::of(&metadata);

    let body_area = crate::ui::editor::TextEditor::windowed(view.body)
        .styled(style::editor_text)
        .markdown()
        .report_edits()
        .past_end(size::EDITOR_PADDING_Y + size::EDITOR_SCROLL_PAST_END)
        .with_resolver(view.resolver.clone())
        .with_wake(std::sync::Arc::clone(&view.wake))
        .with_smart(view.smart);
    let body_area = NewWidget::new(body_area).with_class(style::EDITOR_TEXT);
    let body = Handle::of(&body_area);

    let content = Flex::column()
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .with_fixed(error_slot)
        .with_fixed(title_field)
        .with_fixed(metadata)
        .with(body_area, 1.0);
    let parts = hero_parts(view.hero);
    let hero = parts.hero;
    let hero_slot = Slot::fit(parts.widget);
    let hero_slot_handle = Handle::of(&hero_slot);
    let spacer = NewWidget::new(SizedBox::empty().height(Length::px(parts.top)));
    let spacer_handle = Handle::of(&spacer);
    let column = EditorColumn::new(NewWidget::new(content), parts.inset, view.wide);
    let column_handle = Handle::of(&column);
    let (pad_left, pad_right) = if view.compact {
        (size::SPACE_12, size::SPACE_4)
    } else {
        (size::EDITOR_PADDING_X, size::EDITOR_PADDING_X)
    };
    let wrapper = NewWidget::new(Flex::column().cross_axis_alignment(CrossAxisAlignment::Stretch).with_fixed(spacer).with(column, 1.0))
        .with_props(PropertySet::new().with(Padding {
            left: Length::px(pad_left),
            right: Length::px(pad_right),
            top: Length::ZERO,
            bottom: Length::ZERO,
        }));
    let wrapper_handle = Handle::of(&wrapper);
    let scroller = Flex::column().cross_axis_alignment(CrossAxisAlignment::Stretch).with_fixed(hero_slot).with(wrapper, 1.0);
    let scroller = NewWidget::new(scroller);
    let scroll = NewWidget::new(ScrollArea::new(scroller).fill(true).announcing());
    let scroll_handle = Handle::of(&scroll);
    let find = Slot::fit(NewWidget::new(SizedBox::empty()).erased());
    let find_handle = Handle::of(&find);
    let page = Flex::column()
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .with_fixed(toolbar)
        .with_fixed(find)
        .with(scroll, 1.0);
    let page = NewWidget::new(page).with_class(style::EDITOR);
    let ids = NoteIds {
        bar,
        search: search_id,
        error_slot: error_slot_handle,
        title_box,
        title,
        metadata: metadata_handle,
        body,
        hero,
        hero_slot: hero_slot_handle,
        spacer: spacer_handle,
        wrapper: wrapper_handle,
        column: column_handle,
        scroll: scroll_handle,
        find: find_handle,
    };
    (page, ids)
}
