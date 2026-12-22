use std::borrow::Cow;
use tinyasr::merge::{dressed, merge, Pick, Rule};

const RULE: Rule = Rule { alike: 0.52, letters: 2 };

pub(super) fn merged(fine: String, draft: String) -> String {
    let (said, heard) = (words(&fine), words(&draft));
    if said.len() * 5 < heard.len() * 3 { return draft; }
    let text: Vec<Cow<str>> = merge(&said, &heard, RULE).into_iter().map(|pick| match pick {
        Pick::Said(at) => said[at].into(),
        Pick::Heard(at) => heard[at].into(),
        Pick::Instead(ours, theirs) => dressed(heard[ours], said[theirs]).into(),
    }).collect();
    text.join(" ")
}

fn words(text: &str) -> Vec<&str> {
    let mut words: Vec<&str> = Vec::new();
    let mut start = 0;
    for part in text.split_whitespace() {
        let from = part.as_ptr() as usize - text.as_ptr() as usize;
        if part.contains(char::is_alphanumeric) {
            start = from;
            words.push(part);
        } else if let Some(last) = words.last_mut() {
            *last = &text[start..from + part.len()];
        }
    }
    words
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
