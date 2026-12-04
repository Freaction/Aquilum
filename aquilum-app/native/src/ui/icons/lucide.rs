use std::io::Read;
use std::sync::OnceLock;

use super::Shape;

struct Table {
    drawings: Vec<[&'static str; 3]>,
    names: Vec<(&'static str, u16)>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut text = String::new();
        flate2::read::DeflateDecoder::new(&include_bytes!("../../../assets/icons/lucide.bin")[..]).read_to_string(&mut text).expect("таблица иконок Lucide");
        let text: &'static str = Box::leak(text.into_boxed_str());
        let mut names = Vec::new();
        let drawings = (0u16..)
            .zip(text.lines())
            .map(|(index, line)| {
                let mut fields = line.splitn(3, '\t');
                let drawing = [(); 3].map(|_| fields.next().unwrap_or_default());
                names.extend(drawing[0].split(' ').map(|name| (name, index)));
                drawing
            })
            .collect();
        names.sort_unstable();
        Table { drawings, names }
    })
}

pub(super) fn find(name: &str) -> Option<u16> {
    let names = &table().names;
    names.binary_search_by(|(known, _)| known.cmp(&name)).ok().map(|at| names[at].1)
}

pub(super) fn names() -> impl Iterator<Item = &'static str> {
    table().drawings.iter().map(|[names, ..]| names.split(' ').next().unwrap_or_default())
}

pub(super) fn search(query: &str) -> Vec<u16> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let rank = |[names, keywords, _]: &[&str; 3]| {
        let at = |word: &&str| names.find(word).map(|at| (0, at)).or_else(|| keywords.find(word).map(|at| (1, at)));
        let exact = names.split(' ').any(|name| name == query.trim());
        words.iter().map(at).try_fold((0, 0), |(side, sum), found| found.map(|(own, at)| (side.max(own), sum + at))).map(|(side, at)| (!exact, side, at))
    };
    let mut found: Vec<((bool, u8, usize), u16)> = (0u16..).zip(&table().drawings).filter_map(|(index, drawing)| Some((rank(drawing)?, index))).collect();
    found.sort_by_key(|&(rank, _)| rank);
    found.into_iter().map(|(_, index)| index).collect()
}

pub(super) fn shapes(drawing: u16) -> impl Iterator<Item = (bool, Shape)> {
    table().drawings.get(usize::from(drawing)).map_or("", |[.., shapes]| shapes).split('|').map(|shape| {
        let (filled, shape) = shape.strip_prefix('f').map_or((false, shape), |rest| (true, rest));
        let mut numbers = shape.get(2..).unwrap_or_default().split(' ').map(|number| number.parse().unwrap_or(0.0));
        let mut next = || numbers.next().unwrap_or(0.0);
        let shape = match shape.as_bytes().first() {
            Some(b'c') => Shape::Circle { cx: next(), cy: next(), r: next() },
            Some(b'r') => Shape::Rect { x: next(), y: next(), w: next(), h: next(), rx: next() },
            _ => Shape::Path(shape),
        };
        (filled, shape)
    })
}
