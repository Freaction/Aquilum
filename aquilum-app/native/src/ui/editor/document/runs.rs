use super::super::highlight::Lang;
use super::super::markdown::{Block, Callout, Part, Reveal};
use super::Document;

impl Document {
    /// Последняя строка вставки (таблица, рисунок, картинка, группа книг), которая начинается на строке `i`, и когда показывать её исходник.
    pub(super) fn run_end(&self, i: usize) -> Option<(usize, Reveal)> {
        let count = self.lines.count();
        let block = |j: usize| &self.blocks.get(j).1;
        let until = |pred: &dyn Fn(&Block) -> bool| (i..count).find(|j| pred(block(*j)));
        match block(i) {
            Block::Table { first: true, .. } => until(&|b| matches!(b, Block::Table { last: true, .. })).map(|e| (e, Part::Table.reveal())),
            Block::Code { first: true, lang, .. } => {
                let part = self.drawn(*lang)?;
                until(&|b| matches!(b, Block::Code { last: true, .. })).map(|e| (e, part.reveal()))
            }
            Block::Image if self.resolver.is_some() => Some((i, Part::Image.reveal())),
            Block::Callout { kind: Callout::Book, .. } if self.resolver.is_some() => {
                let mut end = i;
                let mut next = i + 1;
                while next < count {
                    if self.book(next) || self.quoted(next) && !self.blank(next) {
                        end = next;
                        next += 1;
                        continue;
                    }
                    let after = (next..count).find(|j| !self.blank(*j));
                    match after.filter(|j| self.book(*j)) {
                        Some(j) => next = j,
                        None => break,
                    }
                }
                Some((end, Part::Book.reveal()))
            }
            _ => None,
        }
    }

    /// Первая строка вставки, в которую входит строка `i`, или сама `i`. Раскладка начинается с неё:
    /// начатая с середины, она приняла бы хвост группы книг или блока за отдельную вставку.
    pub(super) fn run_start(&self, i: usize) -> usize {
        let covers = |head: usize| self.run_end(head).is_some_and(|(end, _)| end >= i);
        let code = match self.blocks.get(i).1 {
            Block::Code { lang, .. } if self.drawn(lang).is_some() => (0..=i).rev().find(|&j| matches!(self.blocks.get(j).1, Block::Code { first: true, .. })),
            _ => None,
        };
        self.book_head(i).or(code.filter(|&head| covers(head))).unwrap_or(i)
    }

    fn book_head(&self, i: usize) -> Option<usize> {
        let from = (0..=i).rev().take_while(|&j| self.blocks.get(j).0.quote > 0 || self.blank(j)).last()?;
        let mut head = (from..=i).find(|&j| self.book(j))?;
        loop {
            let (end, _) = self.run_end(head)?;
            if end >= i {
                return Some(head);
            }
            head = (end + 1..=i).find(|&j| self.book(j))?;
        }
    }

    fn drawn(&self, lang: Option<Lang>) -> Option<Part> {
        match lang? {
            Lang::Mermaid => Some(Part::Mermaid),
            Lang::Math => Some(Part::Math),
            Lang::Dataview if self.resolver.is_some() => Some(Part::Dataview),
            _ => None,
        }
    }

    fn book(&self, j: usize) -> bool {
        matches!(self.blocks.get(j).1, Block::Callout { kind: Callout::Book, .. })
    }

    fn quoted(&self, j: usize) -> bool {
        self.blocks.get(j).0.quote > 0 && !matches!(self.blocks.get(j).1, Block::Callout { .. })
    }

    fn blank(&self, j: usize) -> bool {
        self.text[self.lines.range(j)].trim_matches(|c: char| c.is_whitespace() || c == '>').is_empty()
    }
}
