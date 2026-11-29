use super::*;

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

fn key_char(c: char) -> bool {
    word_char(c) || c == ' '
}

impl TextEditor {
    fn in_frontmatter(&self) -> bool {
        self.focus < self.doc.front()
    }

    fn typed_before(&self, line_start: usize) -> std::borrow::Cow<'_, str> {
        match (self.doc.slice(line_start..self.focus), self.composed_text()) {
            (typed, "") => typed.into(),
            (typed, composing) => [typed, composing].concat().into(),
        }
    }

    pub(super) fn property_suggest(&self) -> Option<Suggest> {
        if self.single_line || !self.selection().is_empty() || !self.in_frontmatter() {
            return None;
        }
        let caret = self.focus;
        let Range { start: line_start, end: line_end } = self.doc.line_at(caret);
        let before = self.typed_before(line_start);
        let (start, to, items, source) = match before.split_once(':') {
            Some((key, value)) if crate::frontmatter::is_key(key, crate::frontmatter::PAGE_COVER) => {
                let start = key.len() + 1 + (value.len() - value.trim_start().len());
                (start, line_end, crate::cover::suggest_patterns(&before[start..]), Source::Value)
            }
            Some(_) => return None,
            None => {
                let key = before.trim_start();
                if key.is_empty() || !key.starts_with(char::is_alphanumeric) || !key.chars().all(key_char) || !self.doc.slice(caret..line_end).trim().is_empty() {
                    return None;
                }
                (before.len() - key.len(), caret, crate::frontmatter::suggest_keys(key), Source::Key)
            }
        };
        Some(Suggest { from: line_start + start, to, query: before[start..].to_owned(), items, selected: 0, source })
    }

    pub(super) fn suggest_context(&self) -> Option<(usize, usize, String, Source)> {
        if self.single_line || self.doc.markdown.is_none() || !self.selection().is_empty() {
            return None;
        }
        let caret = self.focus;
        let paragraph = self.doc.paragraph(self.doc.at_offset(caret));
        if paragraph.block.is_code() {
            return None;
        }
        let Range { start: line_start, end: line_end } = paragraph.range();
        let before = self.typed_before(line_start);
        if before.matches('`').count() % 2 == 1 {
            return None;
        }
        if let Some(open) = before.rfind(OPEN) {
            let query = &before[open + OPEN.len()..];
            if !query.contains(CLOSE) {
                if query.contains(['|', '#']) {
                    return None;
                }
                let after = self.doc.slice(caret..line_end);
                let stop = after.char_indices().find(|&(at, c)| matches!(c, '|' | '#') || after[at..].starts_with(CLOSE)).map(|(at, _)| at);
                return Some((line_start + open + OPEN.len(), caret + stop.unwrap_or(0), query.to_owned(), Source::Link { wrap: false, close: stop.is_none() }));
            }
        }
        if self.in_frontmatter() {
            return None;
        }
        if let Some(slash) = before.rfind('/').filter(|&slash| before[..slash].chars().next_back().is_none_or(char::is_whitespace))
            && before[slash + 1..].chars().all(char::is_alphanumeric)
            && !matches!(paragraph.block, Block::Table { .. })
        {
            let block = slash == 0 && self.doc.slice(caret..line_end).trim().is_empty();
            return Some((line_start + slash, caret, before[slash + 1..].to_owned(), Source::Slash { block }));
        }
        let start = before.char_indices().rev().take_while(|&(_, c)| word_char(c)).last().map(|(i, _)| i)?;
        if before[..start].ends_with('#') {
            return None;
        }
        Some((line_start + start, caret, before[start..].to_owned(), Source::Link { wrap: true, close: true }))
    }
}
