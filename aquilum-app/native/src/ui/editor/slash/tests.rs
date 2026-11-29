use super::{ALL, matching};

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
fn inside_a_line_only_dates_are_offered() {
    assert_eq!(matching("", true).len(), ALL.len());
    let inline: Vec<&str> = ALL.iter().filter(|slash| slash.inline).map(|slash| slash.id).collect();
    assert_eq!(inline, ["date", "datetime"]);
    assert_eq!(matching("", false), ALL.iter().filter(|slash| slash.inline).map(super::Slash::name).collect::<Vec<_>>());
}

#[test]
fn a_query_keeps_only_matching_names_and_nonsense_keeps_none() {
    let first = ALL[0].name();
    let prefix: String = first.chars().take(3).collect();
    let found = matching(&prefix.to_uppercase(), true);
    assert_eq!(found.first(), Some(&first), "{found:?}");
    assert!(found.iter().all(|name| name.to_lowercase().contains(&prefix.to_lowercase())), "{found:?}");
    assert!(matching("щщщzzz", true).is_empty());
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
    let today = crate::placeholders::apply_placeholders("{{date}}");
    let date = ALL.iter().find(|slash| slash.id == "date").unwrap().text();
    let (datetime, caret) = ALL.iter().find(|slash| slash.id == "datetime").unwrap().text();
    assert_eq!(date, (today.clone(), today.len()));
    assert!(datetime.starts_with(&format!("{today} ")) && datetime.len() > today.len() + 1 && caret == datetime.len(), "{datetime:?}");
}
