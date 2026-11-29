use super::table::Table;
use crate::i18n::t;
use crate::placeholders::apply_placeholders;

enum Body {
    Text(&'static str, &'static str),
    Table,
}

pub struct Slash {
    id: &'static str,
    inline: bool,
    body: Body,
}

const fn block(id: &'static str, before: &'static str, after: &'static str) -> Slash {
    Slash { id, inline: false, body: Body::Text(before, after) }
}

pub const ALL: &[Slash] = &[
    block("heading1", "# ", ""),
    block("heading2", "## ", ""),
    block("heading3", "### ", ""),
    block("quote", "> ", ""),
    block("divider", "***\n", ""),
    block("bullets", "- ", ""),
    block("numbers", "1. ", ""),
    block("tasks", "- [ ] ", ""),
    block("code", "```\n", "\n```"),
    block("math", "$$\n", "\n$$"),
    block("callout", "> [!note] ", ""),
    Slash { id: "table", inline: false, body: Body::Table },
    block("dataview", "```dataview\nLIST", "\nLIMIT 10\n```"),
    block("flowchart", "```mermaid\nflowchart TD\n    A --> B", "\n```"),
    block("sequence", "```mermaid\nsequenceDiagram\n    A ->> B: 1", "\n```"),
    block("gantt", "```mermaid\ngantt\n    dateFormat YYYY-MM-DD\n    A : {{date:YYYY-MM-DD}}, 3d", "\n```"),
    block("mindmap", "```mermaid\nmindmap\n  A\n    B", "\n```"),
    Slash { id: "date", inline: true, body: Body::Text("{{date}}", "") },
    Slash { id: "datetime", inline: true, body: Body::Text("{{date}} {{time}}", "") },
];

impl Slash {
    pub fn name(&self) -> String {
        t(&format!("slash.{}", self.id))
    }

    pub fn text(&self) -> (String, usize) {
        let (before, after) = match self.body {
            Body::Text(before, after) => (apply_placeholders(before), apply_placeholders(after)),
            Body::Table => (Table::starter(), String::new()),
        };
        let caret = before.len();
        (before + &after, caret)
    }
}

pub fn matching(query: &str, block: bool) -> Vec<String> {
    let names: Vec<String> = ALL.iter().filter(|slash| block || slash.inline).map(Slash::name).collect();
    crate::rank::rank(&names, query)
}

pub fn named(name: &str) -> Option<&'static Slash> {
    ALL.iter().find(|slash| slash.name() == name)
}

#[cfg(test)]
mod tests;
