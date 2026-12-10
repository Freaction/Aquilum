use super::*;
use crate::app::{MenuCommand, Popup};
use crate::ui::editor::slash::{self, ALL};
use crate::ui::menu::{Menu, MenuChoice};

fn menu(h: &mut Harness) -> Option<(masonry::core::WidgetId, Vec<usize>)> {
    h.step();
    let Some(Popup::Menu { layer, commands }) = &h.app.popup else { return None };
    let offered: Vec<usize> = commands.iter().filter_map(|command| if let MenuCommand::Slash { index, .. } = command { Some(*index) } else { None }).collect();
    (h.root.has_widget(*layer) && !offered.is_empty()).then_some((*layer, offered))
}

fn shown(h: &mut Harness) -> bool {
    menu(h).is_some()
}

fn pick(h: &mut Harness, index: usize) {
    let (layer, offered) = menu(h).unwrap_or_else(|| panic!("меню команд не открылось: {:?}", h.body_text()));
    let item = offered.iter().position(|&each| each == index).expect("команда не предложена");
    h.act(layer, MenuChoice::Item(item));
}

fn press(h: &mut Harness, key: NamedKey) {
    assert!(h.app.menu_key(&mut h.root, &Key::Named(key), Modifiers::empty()).is_some(), "меню не приняло клавишу");
    h.deliver();
}

fn clear(h: &mut Harness) {
    h.app.note_ids.as_ref().unwrap().body.edit(&mut h.root, |mut body| crate::ui::editor::TextEditor::select_everything(&mut body));
    h.key(Key::Named(NamedKey::Backspace), Modifiers::empty());
    assert_eq!(h.body_text(), "");
}

fn typed_inside(command: &slash::Slash) -> String {
    let (mut text, caret) = command.text();
    text.insert(caret, 'x');
    text
}

#[test]
fn every_command_replaces_the_slash_and_typing_continues_inside_it() {
    let mut h = editing("", &[]);
    for (index, command) in ALL.iter().enumerate() {
        let early = typed_inside(command);
        h.type_text("/");
        assert!(shown(&mut h), "{}: меню не открылось", command.name());
        pick(&mut h, index);
        assert!(!shown(&mut h), "{}: меню не закрылось", command.name());
        h.type_text("x");
        let body = h.body_text();
        assert!(body == early || body == typed_inside(command), "{}: {body:?}", command.name());
        clear(&mut h);
    }
}

#[test]
fn the_search_field_takes_the_typing_and_enter_runs_the_first_match() {
    let mut h = editing("", &[]);
    h.type_text("/");
    let (layer, offered) = menu(&mut h).expect("меню команд не открылось");
    assert_eq!(offered, (0..ALL.len()).collect::<Vec<_>>());
    let field = h.root.get_widget(layer).and_then(|menu| menu.downcast::<Menu>()?.inner().search_field());
    assert_eq!(h.root.focused_widget(), field, "каретка не в поле поиска");
    let table = ALL.iter().position(|command| command.name() == crate::i18n::t("slash.table")).unwrap();
    let query: String = ALL[table].name().chars().take(4).collect();
    h.type_text(&query);
    assert_eq!(h.body_text(), "/", "набор ушёл в заметку, а не в поле");
    assert_eq!(Menu::chosen(&h.root, layer), Some(offered.iter().position(|&each| each == table).unwrap()));
    press(&mut h, NamedKey::Enter);
    assert!(!shown(&mut h));
    assert_eq!(h.body_text(), ALL[table].text().0);
}

#[test]
fn arrows_move_through_the_commands() {
    let mut h = editing("", &[]);
    h.type_text("/");
    assert!(shown(&mut h));
    press(&mut h, NamedKey::ArrowDown);
    press(&mut h, NamedKey::ArrowDown);
    press(&mut h, NamedKey::ArrowUp);
    press(&mut h, NamedKey::Enter);
    assert_eq!(h.body_text(), ALL[1].text().0);
}

#[test]
fn escape_closes_the_menu_and_keeps_what_was_typed_in_the_note() {
    let mut h = editing("", &[]);
    h.type_text("/");
    assert!(shown(&mut h));
    let query: String = ALL[0].name().chars().take(2).collect();
    h.type_text(&query);
    press(&mut h, NamedKey::Escape);
    assert!(!shown(&mut h));
    h.type_text("a");
    assert_eq!(h.body_text(), format!("/{query}a"));
    clear(&mut h);
    h.type_text("/");
    assert!(shown(&mut h));
    h.escape();
    assert!(!shown(&mut h));
    h.type_text("a");
    assert_eq!(h.body_text(), "/a", "по Escape из самого поля набор тоже возвращается в заметку");
}

#[test]
fn typing_that_finds_no_command_goes_on_in_the_note() {
    let mut h = editing("", &[]);
    h.type_text("/");
    assert!(shown(&mut h));
    h.type_text("/");
    assert!(!shown(&mut h), "меню не закрылось");
    h.type_text("x");
    assert_eq!(h.body_text(), "//x");
}

#[test]
fn a_slash_after_text_offers_the_same_commands_and_a_block_takes_its_own_line() {
    let mut h = editing("", &[]);
    let all: Vec<usize> = (0..ALL.len()).collect();
    let date = ALL.iter().position(|command| command.inline).unwrap();
    h.type_text("Выгрузка /");
    assert_eq!(menu(&mut h).map(|(_, offered)| offered), Some(all.clone()), "после текста меню другое");
    pick(&mut h, date);
    assert_eq!(h.body_text(), format!("Выгрузка {}", ALL[date].text().0), "дата встаёт в строку");
    for (index, command) in ALL.iter().enumerate().filter(|(_, command)| !command.inline) {
        clear(&mut h);
        h.type_text("текст /");
        assert_eq!(menu(&mut h).map(|(_, offered)| offered), Some(all.clone()), "{}", command.name());
        pick(&mut h, index);
        h.type_text("x");
        assert_eq!(h.body_text(), format!("текст\n{}", typed_inside(command)), "{}", command.name());
    }
    clear(&mut h);
    h.type_text("до после");
    h.key(Key::Named(NamedKey::Home), Modifiers::empty());
    for _ in 0..3 {
        h.key(Key::Named(NamedKey::ArrowRight), Modifiers::empty());
    }
    h.type_text("/");
    pick(&mut h, 0);
    h.type_text("x");
    assert_eq!(h.body_text(), format!("до\n{}\nпосле", typed_inside(&ALL[0])), "текст после каретки остаётся своей строкой");
    clear(&mut h);
    h.type_text("  /");
    pick(&mut h, 0);
    assert_eq!(h.body_text(), format!("  {}", ALL[0].text().0), "в строке из одних пробелов команда встаёт на место");
}

#[test]
fn a_slash_inside_words_code_links_tables_metadata_or_doubled_opens_nothing() {
    for typed in ["a/", "//", "http://", "`код /", "[[a /"] {
        let mut h = editing("", &[]);
        h.type_text(typed);
        assert!(!shown(&mut h), "{typed:?}");
        assert!(h.body_text().starts_with(typed), "{typed:?}: {:?}", h.body_text());
    }
    for (text, moves) in [("```\n\n```", &[NamedKey::ArrowDown][..]), ("---\ntags: \n---\nтекст", &[NamedKey::ArrowDown, NamedKey::End]), ("| a | b |\n|---|---|\n| c | d |\n", &[])] {
        let mut h = editing(text, moves);
        h.type_text("/");
        assert!(!shown(&mut h), "{text:?}");
        assert!(h.body_text().contains('/'), "{text:?}: {:?}", h.body_text());
    }
}

#[test]
fn the_title_field_never_offers_commands() {
    let mut h = editing("", &[]);
    let title = h.app.note_ids.as_ref().unwrap().title;
    title.focus_all(&mut h.root);
    h.type_text("/");
    assert!(!shown(&mut h));
}

#[test]
fn a_query_composed_on_the_phone_filters_and_a_tap_runs_the_match() {
    let mut h = editing("", &[]);
    let command = 4;
    let query: String = ALL[command].name().chars().take(3).collect();
    h.type_text("/");
    assert!(shown(&mut h));
    compose(&mut h, &query);
    h.deliver();
    let (layer, _) = menu(&mut h).expect("меню команд не открылось");
    let first = Menu::chosen(&h.root, layer).expect("ничего не найдено");
    h.act(layer, MenuChoice::Item(first));
    assert_eq!(h.body_text(), ALL[command].text().0);
}

#[test]
fn one_undo_brings_back_the_typed_slash() {
    let mut h = editing("", &[]);
    h.type_text("/");
    pick(&mut h, 0);
    assert_ne!(h.body_text(), "/");
    super::super::wide::choose(&mut h, crate::app::note_page::menu::NoteCommand::Undo);
    assert_eq!(h.body_text(), "/");
}



#[test]
fn a_click_outside_closes_the_menu_and_typing_goes_on_in_the_note() {
    let mut h = editing("", &[]);
    h.type_text("/");
    let (layer, _) = menu(&mut h).expect("меню команд не открылось");
    let list = h.root.get_widget(layer).unwrap().ctx().bounding_box();
    let body = h.root.get_widget(h.app.editor_id().unwrap()).unwrap().ctx().bounding_box();
    h.click(body.x1 - 4.0, list.y1 + 40.0);
    assert!(!shown(&mut h), "меню не закрылось щелчком мимо");
    h.type_text("a");
    assert_eq!(h.body_text(), "/a", "после щелчка мимо набор не вернулся в заметку");
}

#[test]
fn a_slash_in_a_table_cell_offers_only_what_a_cell_can_hold_and_a_list_takes_its_own_line() {
    let mut h = editing("| a | b |\n| --- | --- |\n| c | d |\n<!--q-table:{\"merges\":[],\"cols\":[150,150]}-->\n\nконец", &[]);
    let cell = {
        let editor = h.app.note_ids.as_ref().unwrap().body.get(&h.root).unwrap();
        editor.ctx().window_transform() * masonry::kurbo::Point::new(60.0, editor.inner().top_of(0).unwrap() + 52.0)
    };
    super::menu::press(&mut h, cell, PointerButton::Primary, 1);
    h.type_text(" /");
    let (_, offered) = menu(&mut h).expect("меню команд в ячейке не открылось");
    let names = |indices: &[usize]| indices.iter().map(|&i| ALL[i].name()).collect::<Vec<_>>();
    let fits: Vec<usize> = (0..ALL.len()).filter(|&i| !ALL[i].text().0.contains('\n') && ALL[i].text().1 == ALL[i].text().0.len()).collect();
    assert_eq!(names(&offered), names(&fits), "в ячейке предложено не то");
    assert!(fits.len() < ALL.len() - 5, "{:?}", names(&fits));
    let bullets = (0..ALL.len()).find(|&i| ALL[i].text().0 == "- ").unwrap();
    pick(&mut h, bullets);
    h.type_text("x");
    assert!(h.body_text().starts_with("| a<br>- x | b |"), "{:?}", h.body_text());
}
