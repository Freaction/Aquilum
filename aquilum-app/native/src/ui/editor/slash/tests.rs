use super::ALL;

#[test]
fn every_command_has_a_distinct_name_in_every_language() {
    for russian in [true, false] {
        let section = &crate::i18n::locale(russian)["slash"];
        let names: Vec<&str> = ALL.iter().map(|slash| section[slash.id].as_str().unwrap_or_else(|| panic!("нет перевода slash.{}", slash.id))).collect();
        let mut distinct = names.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), names.len(), "одинаковые названия: {names:?}");
        assert_eq!(section.as_object().map(serde_json::Map::len), Some(ALL.len()), "лишние переводы: {section}");
    }
}

#[test]
fn only_dates_go_into_the_line_and_the_rest_take_a_line_of_their_own() {
    let inline: Vec<&str> = ALL.iter().filter(|slash| slash.inline).map(|slash| slash.id).collect();
    assert_eq!(inline, ["date", "datetime"]);
}

#[test]
fn a_block_right_under_a_line_of_text_is_the_same_block() {
    use crate::ui::editor::document::Document;
    use crate::ui::editor::markdown::{Block, Fonts};
    let blocks = |source: &str, skip: usize| -> Vec<Block> {
        let mut doc = Document::new(source);
        doc.set_markdown(Some(Fonts::new(16.0, Default::default())));
        (skip..doc.paragraphs().count()).map(|line| doc.block(line).clone()).collect()
    };
    for slash in ALL.iter().filter(|slash| !slash.inline) {
        let (text, _) = slash.text();
        assert_eq!(blocks(&format!("текст\n{text}"), 1), blocks(&text, 0), "{}", slash.id);
    }
}

#[test]
fn every_text_is_ready_to_insert() {
    for slash in ALL {
        let (text, caret) = slash.text();
        assert!(!text.is_empty() && !text.contains("{{"), "{}: {text:?}", slash.id);
        assert!(text.is_char_boundary(caret) && caret <= text.len(), "{}: {caret}", slash.id);
        assert_eq!(text.matches("```").count() % 2, 0, "{}: незакрытый блок", slash.id);
        assert_eq!(text.matches("$$").count() % 2, 0, "{}: незакрытая формула", slash.id);
    }
}

#[test]
fn the_dataview_template_is_a_valid_query() {
    let (text, _) = ALL.iter().find(|slash| slash.id == "dataview").unwrap().text();
    let query = text.strip_prefix("```dataview\n").and_then(|rest| rest.strip_suffix("\n```")).expect("блок dataview");
    aquilum_core::search::dataview::check_query(query).unwrap_or_else(|error| panic!("{query:?}: {error}"));
}

#[test]
fn dates_follow_the_template_placeholders() {
    let today = crate::placeholders::apply_placeholders("{{date}}", None);
    let date = ALL.iter().find(|slash| slash.id == "date").unwrap().text();
    let (datetime, caret) = ALL.iter().find(|slash| slash.id == "datetime").unwrap().text();
    assert_eq!(date, (today.clone(), today.len()));
    assert!(datetime.starts_with(&format!("{today} ")) && datetime.len() > today.len() + 1 && caret == datetime.len(), "{datetime:?}");
}
