use super::*;

fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> chrono::NaiveDateTime {
    chrono::NaiveDate::from_ymd_opt(year, month, day).unwrap().and_hms_opt(hour, minute, second).unwrap()
}

fn sunday() -> chrono::NaiveDateTime {
    at(2026, 10, 11, 9, 5, 7)
}

#[test]
fn default_and_custom_formats_in_russian() {
    let now = sunday();
    assert_eq!(apply_at("Сегодня {{date}}, время {{time}}", &now, true, None), "Сегодня 2026-10-11, время 09:05");
    assert_eq!(apply_at("{{ Date : dddd, D MMMM YYYY [в] H:mm:ss }}", &now, true, None), "воскресенье, 11 октября 2026 в 9:05:07");
    assert_eq!(apply_at("{{date:100%}} {{title}} {{date:}}", &now, true, None), "100% {{title}} 2026-10-11");
    assert_eq!(apply_at("{{date:YY.M.D}} {{time:HH-mm}}", &now, true, None), "26.10.11 09-05");
}

#[test]
fn day_of_year_weekday_and_week_tokens_follow_moment() {
    let now = sunday();
    assert_eq!(apply_at("{{date:dd ddd dddd E d}}", &now, true, None), "вс вс воскресенье 7 0");
    assert_eq!(apply_at("{{date:W WW Q DDD DDDD}}", &now, true, None), "41 41 4 284 284");
    assert_eq!(apply_at("{{date:DDD DDDD W WW}}", &at(2026, 1, 5, 0, 0, 0), true, None), "5 005 2 02");
}

#[test]
fn twelve_hour_clock_and_ordinals() {
    assert_eq!(apply_at("{{time:h:mm A}} {{time:hh a}}", &sunday(), true, None), "9:05 утра 09 утра");
    assert_eq!(apply_at("{{time:h A}}", &at(2026, 1, 1, 0, 0, 0), true, None), "12 ночи");
    assert_eq!(apply_at("{{time:h A}}", &at(2026, 1, 1, 13, 0, 0), true, None), "1 дня");
    assert_eq!(apply_at("{{time:h A}}", &at(2026, 1, 1, 20, 0, 0), true, None), "8 вечера");
    assert_eq!(apply_at("{{date:Do}}", &sunday(), true, None), "11-го");
    assert_eq!(apply_at("{{time:h:mm A}} {{time:hh a}}", &sunday(), false, None), "9:05 AM 09 am");
    assert_eq!(apply_at("{{time:h a}} {{time:H A}}", &at(2026, 1, 1, 0, 0, 0), false, None), "12 am 0 AM");
    for (day, expected) in [(1, "1st"), (2, "2nd"), (3, "3rd"), (4, "4th"), (11, "11th"), (12, "12th"), (13, "13th"), (21, "21st"), (22, "22nd"), (23, "23rd")] {
        assert_eq!(apply_at("{{date:Do}}", &at(2026, 10, day, 0, 0, 0), false, None), expected);
    }
}

#[test]
fn names_follow_the_language() {
    let now = sunday();
    assert_eq!(apply_at("{{date:dddd, MMMM Do YYYY h:mm a}}", &now, false, None), "Sunday, October 11th 2026 9:05 am");
    assert_eq!(apply_at("{{date:ddd MMM D dd}}", &now, false, None), "Sun Oct 11 Su");
    assert_eq!(apply_at("{{date:ddd MMM D dd}}", &now, true, None), "вс окт. 11 вс");
}

#[test]
fn a_russian_month_is_genitive_only_in_a_pattern_with_a_day_before_it() {
    let may = at(2026, 5, 7, 0, 0, 0);
    for (pattern, expected) in [
        ("D MMMM", "7 мая"),
        ("DD MMMM", "07 мая"),
        ("Do MMM", "7-го мая"),
        ("D [of] MMMM", "7 of мая"),
        ("D[ ]MMMM", "7 мая"),
        ("MMMM D", "май 7"),
        ("MMMM", "май"),
        ("MMM", "май"),
        ("DD.MM MMMM", "07.05 май"),
        ("D.MMMM", "7.май"),
    ] {
        assert_eq!(apply_at(&format!("{{{{date:{pattern}}}}}"), &may, true, None), expected, "{pattern}");
    }
    assert_eq!(apply_at("{{date:D MMMM}}", &at(2026, 3, 7, 0, 0, 0), true, None), "7 марта");
    assert_eq!(apply_at("{{date:MMMM}}", &at(2026, 3, 7, 0, 0, 0), true, None), "март");
}

#[test]
fn brackets_and_unknown_letters_pass_through() {
    let now = sunday();
    assert_eq!(apply_at("{{date:[Дата:] D}}", &now, true, None), "Дата: 11");
    assert_eq!(apply_at("{{date:[YYYY] YYYY}}", &now, true, None), "YYYY 2026");
    assert_eq!(apply_at("{{date:Q-я четверть}}", &now, true, None), "4-я четверть");
    assert_eq!(apply_at("{{date:YYYY-MM-DDTHH:mm:ss}}", &now, true, None), "2026-10-11T09:05:07");
}

#[test]
fn title_is_the_note_name_and_unknown_names_stay() {
    let now = sunday();
    let at = |text: &str, title| apply_at(text, &now, true, title);
    assert_eq!(at("# {{title}}\n{{ Title }} {{TITLE}}", Some("План")), "# План\nПлан План");
    assert_eq!(at("{{title}} {{date}}", None), "{{title}} 2026-10-11", "без заметки название остаётся как есть");
    assert_eq!(at("{{title:x}} {{name}} {{}} {{title", Some("План")), "{{title:x}} {{name}} {{}} {{title");
    assert_eq!(at("{{title}}{{title}}", Some("{{date}} }}")), "{{date}} }}{{date}} }}", "название не разбирается второй раз");
    assert_eq!(at("", Some("План")), "");
}
