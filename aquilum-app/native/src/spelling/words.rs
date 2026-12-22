use std::ops::Range;

use super::languages::spaced;

fn cased(c: char) -> (bool, bool) {
    match c {
        'a'..='z' | 'а'..='я' | 'ё' => (true, false),
        'A'..='Z' | 'А'..='Я' | 'Ё' => (false, true),
        ' '..='~' => (false, false),
        _ => (c.is_lowercase(), c.is_uppercase()),
    }
}

fn letter(c: char) -> bool {
    cased(c) != (false, false) || !c.is_ascii() && c.is_alphabetic()
}

fn joins(c: char) -> bool {
    letter(c) || c.is_numeric() || accent(c) || sign(c) || matches!(c, '\'' | '’' | 'ʼ' | '-' | '\u{ad}' | '_' | '.' | ':' | '@' | '/' | '\\' | '#' | '&' | '=' | '~' | '+' | '%' | '*' | '<' | '>')
}

fn accent(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
}

fn sign(c: char) -> bool {
    matches!(c, '\u{900}'..='\u{963}' | '\u{966}'..='\u{dff}' | '\u{200c}' | '\u{200d}')
}

fn cyrillic(c: char) -> bool {
    matches!(c, '\u{400}'..='\u{52f}')
}

fn plain(token: &str) -> Option<String> {
    let mut word = String::with_capacity(token.len());
    let (mut letters, mut small, mut whispered, mut shouted) = (0, false, false, false);
    for c in token.chars() {
        match c {
            '\u{ad}' => {}
            '\u{300}' | '\u{301}' if word.ends_with(cyrillic) => {}
            '’' | 'ʼ' => word.push('\''),
            '\'' | '-' => {
                small = false;
                word.push(c);
            }
            c if letter(c) && spaced(c) => {
                let (lower, upper) = cased(c);
                if small && upper {
                    return None;
                }
                (small, whispered, shouted) = (lower, whispered || lower, shouted || upper);
                letters += 1;
                word.push(c);
            }
            c if sign(c) && !c.is_numeric() => word.push(c),
            _ => return None,
        }
    }
    (letters > 1 && (whispered || !shouted)).then_some(word)
}

pub fn listed(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';')).filter(|word| !word.is_empty()).map(str::to_owned).collect()
}

pub fn words(text: &str) -> impl Iterator<Item = (Range<usize>, String)> {
    text.split(|c| !joins(c)).filter(|run| !run.contains('<')).filter_map(move |run| {
        let token = run.trim_matches(|c: char| !c.is_alphanumeric() && !accent(c) && !sign(c));
        let start = token.as_ptr() as usize - text.as_ptr() as usize;
        plain(token).map(|word| (start..start + token.len(), word))
    })
}
