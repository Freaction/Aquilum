use super::model::Align;

pub(super) const META: &str = "<!--q-table:";

pub fn is_meta(line: &str) -> bool {
    line.trim_start().starts_with(META)
}

pub(super) fn cells(line: &str) -> Option<Vec<String>> {
    if is_meta(line) || !line.contains('|') {
        return None;
    }
    let line = line.trim();
    let inner = line.strip_prefix('|').unwrap_or(line);
    let inner = match inner.strip_suffix('|') {
        Some(body) if !body.ends_with('\\') => body,
        _ => inner,
    };
    let mut out = Vec::new();
    let mut cell = String::new();
    let mut previous = ' ';
    for c in inner.chars() {
        if c == '|' && previous != '\\' {
            out.push(std::mem::take(&mut cell));
        } else {
            cell.push(c);
        }
        previous = c;
    }
    if out.is_empty() && !line.starts_with('|') {
        return None;
    }
    out.push(cell);
    Some(out)
}

pub(super) fn shape(cell: &str, keep_tail: bool) -> String {
    let lead = cell.trim_start();
    if keep_tail { lead.strip_suffix(' ').unwrap_or(lead).to_owned() } else { lead.trim_end().to_owned() }
}

pub(super) fn split_row(line: &str) -> Option<Vec<String>> {
    cells(line).map(|row| row.iter().map(|c| shape(c, false)).collect())
}

pub fn is_row(line: &str) -> bool {
    split_row(line).is_some()
}

fn separator_cell(cell: &str) -> bool {
    let c = cell.trim().trim_start_matches(':').trim_end_matches(':');
    !c.is_empty() && c.bytes().all(|b| b == b'-')
}

pub(super) fn is_separator_row(cells: &[String]) -> bool {
    !cells.is_empty() && cells.iter().all(|c| separator_cell(c))
}

pub fn is_separator(line: &str) -> bool {
    split_row(line).is_some_and(|cells| is_separator_row(&cells))
}

pub(super) fn align_of(cell: &str) -> Option<Align> {
    let v = cell.trim();
    match (v.starts_with(':'), v.ends_with(':')) {
        (true, true) => Some(Align::Center),
        (true, false) => Some(Align::Left),
        (false, true) => Some(Align::Right),
        _ => None,
    }
}

const BREAKS: [&str; 3] = ["<br>", "<br/>", "<br />"];

fn pieces(value: &str) -> impl Iterator<Item = (usize, &str)> {
    value.char_indices().map(move |(at, c)| {
        let piece = match c {
            '|' => "\\|",
            '\n' => BREAKS[0],
            '<' if value[at..].starts_with("<br") => "\\<",
            _ => &value[at..at + c.len_utf8()],
        };
        (at, piece)
    })
}

pub(super) fn escape(value: &str) -> String {
    pieces(value).map(|(_, piece)| piece).collect()
}

pub(super) fn source_len(value: &str, local: usize) -> usize {
    pieces(value).take_while(|(at, _)| *at < local).map(|(_, piece)| piece.len()).sum()
}

pub(super) fn local_at(value: &str, source: usize) -> usize {
    let mut len = 0;
    for (at, piece) in pieces(value) {
        len += piece.len();
        if len > source {
            return at;
        }
    }
    value.len()
}

pub(super) fn spans(line: &str) -> Vec<std::ops::Range<usize>> {
    let body = line.trim_end();
    let lead = body.len() - body.trim_start().len();
    let mut start = lead + usize::from(body[lead..].starts_with('|'));
    let mut spans = Vec::new();
    let first = start;
    let mut previous = ' ';
    for (at, c) in body.char_indices().filter(|(at, _)| *at >= first) {
        if c == '|' && previous != '\\' {
            spans.push(start..at);
            start = at + 1;
        }
        previous = c;
    }
    if start < body.len() {
        spans.push(start..body.len());
    }
    spans
}

pub(super) fn content_start(line: &str, span: &std::ops::Range<usize>) -> usize {
    let cell = &line[span.clone()];
    span.start + cell.len() - cell.trim_start().len()
}

pub(super) fn unescape(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    let mut rest = cell;
    while let Some(at) = rest.find(['\\', '<']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (text, len) = if rest.starts_with("\\|") {
            ("|", 2)
        } else if rest.starts_with("\\<br") {
            ("<br", 4)
        } else if let Some(tag) = BREAKS.iter().find(|tag| rest.starts_with(**tag)) {
            ("\n", tag.len())
        } else {
            (&rest[..1], 1)
        };
        out.push_str(text);
        rest = &rest[len..];
    }
    out.push_str(rest);
    out
}
