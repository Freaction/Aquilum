use aquilum_core::text::calendar::{EN, Names, RU};
use chrono::{Datelike, Timelike};
use std::fmt::Write;

use crate::i18n;

const DEFAULT_DATE: &str = "YYYY-MM-DD";
const DEFAULT_TIME: &str = "HH:mm";
const LONGEST_TOKEN: usize = 4;

struct Locale {
    names: &'static Names,
    russian: bool,
    genitive: bool,
}

pub fn apply_placeholders(text: &str, title: Option<&str>) -> String {
    apply_at(text, &chrono::Local::now(), i18n::is_russian(), title)
}

fn apply_at<T: Datelike + Timelike>(text: &str, now: &T, russian: bool, title: Option<&str>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            out.push_str("{{");
            rest = after;
            continue;
        };
        let inner = &after[..end];
        let (kind, pattern) = inner.split_once(':').map_or((inner, None), |(k, p)| (k, Some(p)));
        let is = |name: &str| kind.trim().eq_ignore_ascii_case(name);
        let default = [("date", DEFAULT_DATE), ("time", DEFAULT_TIME)].into_iter().find(|(name, _)| is(name));
        match (default, title) {
            (Some((_, default)), _) if !pattern.is_some_and(|p| p.contains('}')) => {
                let pattern = pattern.map(str::trim).filter(|p| !p.is_empty()).unwrap_or(default);
                format_moment(&mut out, pattern, now, russian);
            }
            (None, Some(title)) if is("title") && pattern.is_none() => out.push_str(title),
            _ => out.push_str(&rest[start..start + 2 + end + 2]),
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

fn month_follows_day(pattern: &str) -> bool {
    pattern.match_indices('D').any(|(at, _)| {
        let mut rest = &pattern[at + 1..];
        rest = rest.strip_prefix(['o', 'D']).unwrap_or(rest);
        let mut gaps = 0;
        loop {
            if let Some(next) = rest.strip_prefix(char::is_whitespace) {
                rest = next;
            } else if let Some(literal) = rest.strip_prefix('[').and_then(|inside| inside.split_once(']')).filter(|(text, _)| !text.contains('[')) {
                rest = literal.1;
            } else {
                break;
            }
            gaps += 1;
        }
        gaps > 0 && rest.starts_with("MMM")
    })
}

fn ordinal(day: u32, russian: bool) -> &'static str {
    match (russian, day % 10, day % 100) {
        (true, ..) => "-го",
        (false, _, 11..=13) => "th",
        (false, 1, _) => "st",
        (false, 2, _) => "nd",
        (false, 3, _) => "rd",
        (false, ..) => "th",
    }
}

fn meridiem(hour: u32, upper: bool, russian: bool) -> &'static str {
    match (russian, hour, upper) {
        (true, 0..=3, _) => "ночи",
        (true, 4..=11, _) => "утра",
        (true, 12..=16, _) => "дня",
        (true, ..) => "вечера",
        (false, 12.., true) => "PM",
        (false, _, true) => "AM",
        (false, 12.., false) => "pm",
        (false, ..) => "am",
    }
}

fn part<T: Datelike + Timelike>(out: &mut String, token: &str, now: &T, locale: &Locale) -> bool {
    let names = locale.names;
    let (month, weekday, hour12) = (now.month0() as usize, now.weekday().num_days_from_monday() as usize, (now.hour() + 11) % 12 + 1);
    let _ = match token {
        "YYYY" => write!(out, "{:04}", now.year()),
        "YY" => write!(out, "{:02}", now.year().rem_euclid(100)),
        "Q" => write!(out, "{}", now.month0() / 3 + 1),
        "MMMM" => out.write_str((if locale.genitive { names.months_of } else { names.months })[month]),
        "MMM" => out.write_str((if locale.genitive { names.months_short_of } else { names.months_short })[month]),
        "MM" => write!(out, "{:02}", now.month()),
        "M" => write!(out, "{}", now.month()),
        "Do" => write!(out, "{}{}", now.day(), ordinal(now.day(), locale.russian)),
        "DDDD" => write!(out, "{:03}", now.ordinal()),
        "DDD" => write!(out, "{}", now.ordinal()),
        "DD" => write!(out, "{:02}", now.day()),
        "D" => write!(out, "{}", now.day()),
        "dddd" => out.write_str(names.weekdays[weekday]),
        "ddd" => out.write_str(names.weekdays_short[weekday]),
        "dd" => out.write_str(names.weekdays_min[weekday]),
        "d" => write!(out, "{}", now.weekday().num_days_from_sunday()),
        "E" => write!(out, "{}", now.weekday().number_from_monday()),
        "WW" => write!(out, "{:02}", now.iso_week().week()),
        "W" => write!(out, "{}", now.iso_week().week()),
        "HH" => write!(out, "{:02}", now.hour()),
        "H" => write!(out, "{}", now.hour()),
        "hh" => write!(out, "{hour12:02}"),
        "h" => write!(out, "{hour12}"),
        "mm" => write!(out, "{:02}", now.minute()),
        "m" => write!(out, "{}", now.minute()),
        "ss" => write!(out, "{:02}", now.second()),
        "s" => write!(out, "{}", now.second()),
        "A" | "a" => out.write_str(meridiem(now.hour(), token == "A", locale.russian)),
        _ => return false,
    };
    true
}

fn format_moment<T: Datelike + Timelike>(out: &mut String, pattern: &str, now: &T, russian: bool) {
    let locale = Locale { names: if russian { &RU } else { &EN }, russian, genitive: russian && month_follows_day(pattern) };
    let mut rest = pattern;
    while let Some(c) = rest.chars().next() {
        if c == '['
            && let Some(close) = rest.find(']')
        {
            out.push_str(&rest[1..close]);
            rest = &rest[close + 1..];
            continue;
        }
        let token = (1..=LONGEST_TOKEN).rev().filter_map(|len| rest.get(..len)).find(|token| part(out, token, now, &locale));
        match token {
            Some(token) => rest = &rest[token.len()..],
            None => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
}

#[cfg(test)]
#[path = "placeholders_tests.rs"]
mod tests;
