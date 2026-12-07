use std::ops::Range;

use crate::paths::percent_decode;

pub const SCHEME: &str = "aquilum-reader:";
pub const LEGACY_SCHEME: &str = "quantum-reader:";
const BOOK: &str = "book=";

pub fn strip_scheme(url: &str) -> Option<&str> {
    url.strip_prefix(SCHEME).or_else(|| url.strip_prefix(LEGACY_SCHEME))
}

pub fn is_reader(url: &str) -> bool {
    strip_scheme(url.trim()).is_some()
}

fn kept(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'*' | b'-' | b'.' | b'_')
}

pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for &byte in text.as_bytes() {
        match byte {
            byte if kept(byte) => out.push(char::from(byte)),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn decode(value: &str) -> String {
    percent_decode(&value.replace('+', " "))
}

pub fn href(cfi: &str, book: Option<&str>) -> String {
    let mut params = Vec::new();
    if let Some(book) = book.map(str::trim).filter(|b| !b.is_empty()) {
        params.push(format!("{BOOK}{}", encode(book)));
    }
    params.push(format!("cfi={}", encode(cfi)));
    format!("{SCHEME}{}", params.join("&"))
}

pub fn parse_href(url: &str) -> Option<(String, Option<String>)> {
    let rest = strip_scheme(url.trim())?;
    if let Some(cfi) = rest.strip_prefix("cfi=") {
        let cfi = percent_decode(cfi);
        return (!cfi.is_empty()).then_some((cfi, None));
    }
    let mut cfi = None;
    let mut book = None;
    for pair in rest.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = decode(value);
        match decode(key).as_str() {
            "cfi" if cfi.is_none() => cfi = Some(value),
            "book" if book.is_none() => book = Some(value.trim().to_owned()).filter(|b| !b.is_empty()),
            _ => {}
        }
    }
    Some((cfi.filter(|c| !c.is_empty())?, book))
}

pub fn books(text: &str) -> Vec<(Range<usize>, String)> {
    let mut found: Vec<_> = [SCHEME, LEGACY_SCHEME]
        .into_iter()
        .flat_map(|scheme| text.match_indices(scheme).map(move |(at, _)| at + scheme.len()))
        .filter(|&start| !text[start..].starts_with("cfi="))
        .filter_map(|start| {
            let len = text[start..].bytes().take_while(|&byte| kept(byte) || matches!(byte, b'%' | b'+' | b'&' | b'=')).count();
            let mut at = start;
            text[start..start + len].split('&').find_map(|pair| {
                let value = pair.strip_prefix(BOOK).map(|value| (at + BOOK.len()..at + pair.len(), decode(value).trim().to_owned()));
                at += pair.len() + 1;
                value
            })
        })
        .filter(|(_, book)| !book.is_empty())
        .collect();
    found.sort_by_key(|(range, _)| range.start);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_in_a_book_survives_the_round_trip() {
        let url = href("epubcfi(/6/4!/4/2/1:0,/1:12)", Some("Files/книга 1.fb2"));
        assert!(is_reader(&url) && is_reader(&format!(" {url} ")));
        assert_eq!(parse_href(&url), Some(("epubcfi(/6/4!/4/2/1:0,/1:12)".to_owned(), Some("Files/книга 1.fb2".to_owned()))));
        assert_eq!(parse_href(&href("x", None)), Some(("x".to_owned(), None)));
    }

    #[test]
    fn the_old_scheme_and_the_short_form_are_read() {
        assert_eq!(parse_href("quantum-reader:cfi=epubcfi%28%2F6%2F2%29"), Some(("epubcfi(/6/2)".to_owned(), None)));
        assert_eq!(parse_href("aquilum-reader:cfi="), None);
        assert_eq!(parse_href("https://example.com"), None);
        assert!(!is_reader("aquilum"));
    }

    #[test]
    fn the_book_of_every_quote_is_found_where_it_is_written() {
        let first = format!("> [!quote] Начало [1]({})\n", href("epubcfi(/6/2)", Some("Files/Война и мир.epub")));
        let text = format!("{first}> [!quote] Без книги [2]({})\n> [!quote] Старая [3](quantum-reader:book=old%2Fa.fb2&cfi=x) [4](aquilum-reader:cfi=z&book=нет)\n", href("y", None));
        let found = books(&text);
        assert_eq!(found.iter().map(|(_, book)| book.as_str()).collect::<Vec<_>>(), ["Files/Война и мир.epub", "old/a.fb2"]);
        assert_eq!(&text[found[0].0.clone()], encode("Files/Война и мир.epub"));
        assert_eq!(&text[found[1].0.clone()], "old%2Fa.fb2");
        assert!(found[0].0.start > first.find(SCHEME).unwrap(), "диапазон только значения, без схемы");
    }
}
