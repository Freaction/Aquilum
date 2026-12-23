use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use masonry::core::{BrushIndex, StyleSet};
use masonry::parley::{FontContext, LayoutContext, PositionedLayoutItem};

use super::images::FakeMedia;
use crate::ui::editor::document::Document;
use crate::ui::editor::embed::View;
use crate::ui::editor::markdown::brushes::LINK_MISSING;
use crate::ui::editor::markdown::{Boxed, Fonts};
use crate::ui::editor::resolve::{Book, Fetch, Grid, Media, Request, Resolver, Unresolved};

static PICTURE: LazyLock<Fetch<Media>> = LazyLock::new(|| FakeMedia.media("a.png", true, None).0);

#[derive(Default)]
struct Later {
    ready: AtomicBool,
    used: Mutex<HashMap<String, bool>>,
    dropped: Mutex<Vec<String>>,
    missing: Mutex<(Arc<Unresolved>, u64)>,
}

impl Resolver for Later {
    fn dataview(&self, _query: &str) -> (Fetch<Grid>, u64) {
        (Fetch::Pending, 0)
    }
    fn media(&self, source: &str, _wiki: bool, _width: Option<f64>) -> (Fetch<Media>, u64) {
        self.used.lock().unwrap().insert(source.to_owned(), true);
        match self.ready.load(Ordering::Relaxed) {
            true => (PICTURE.clone(), 7),
            false => (Fetch::Pending, 0),
        }
    }
    fn book(&self, _target: &str) -> (Fetch<Book>, u64) {
        (Fetch::Pending, 0)
    }
    fn request(&self, _request: Request) {}
    fn unresolved(&self) -> (Arc<Unresolved>, u64) {
        self.missing.lock().unwrap().clone()
    }
    fn sweep(&self) {
        let mut dropped = self.dropped.lock().unwrap();
        self.used.lock().unwrap().retain(|source, used| {
            if !*used {
                dropped.push(source.clone());
            }
            std::mem::replace(used, false)
        });
    }
}

struct Page {
    fcx: FontContext,
    lcx: LayoutContext<BrushIndex>,
    styles: StyleSet,
}

impl Page {
    fn new() -> Page {
        Page { fcx: FontContext::default(), lcx: LayoutContext::new(), styles: StyleSet::new(16.0) }
    }

    fn open(&mut self, text: &str, resolver: Arc<Later>) -> Document {
        self.open_in(text, resolver, (0.0, 10_000.0))
    }

    fn open_in(&mut self, text: &str, resolver: Arc<Later>, keep: (f64, f64)) -> Document {
        let mut doc = Document::new(text);
        doc.set_markdown(Some(Fonts::new(16.0, Default::default())));
        doc.resolver = Some(resolver);
        doc.keep = keep;
        self.lay(&mut doc);
        doc
    }

    fn lay(&mut self, doc: &mut Document) {
        doc.layout(&mut self.fcx, &mut self.lcx, &self.styles, Some(600.0), None, None);
    }
}

fn docs(doc: &Document) -> Vec<&Document> {
    let mut all = vec![doc];
    for p in doc.paragraphs() {
        if let Some(View::Table(table)) = p.embed.map(|e| &e.view) {
            all.extend(table.cells.iter().flat_map(|cell| docs(&cell.doc)));
        }
    }
    all
}

fn pictures(doc: &Document) -> usize {
    docs(doc)
        .into_iter()
        .flat_map(|doc| doc.paragraphs())
        .map(|p| p.decor().boxes.iter().filter(|b| matches!(b, Boxed::Image { .. })).count() + usize::from(matches!(p.embed.map(|e| &e.view), Some(View::Media(media)) if media.image.is_some())))
        .sum()
}

fn missing(doc: &Document) -> usize {
    let runs = |p: crate::ui::editor::document::Paragraph<'_>| p.laid().map_or(0, |layout| layout.lines().flat_map(|line| line.items().collect::<Vec<_>>()).filter(|item| matches!(item, PositionedLayoutItem::GlyphRun(run) if run.style().brush == LINK_MISSING)).count());
    docs(doc).into_iter().flat_map(|doc| doc.paragraphs()).map(runs).sum()
}

fn ready() -> Arc<Later> {
    let later = Arc::new(Later::default());
    later.ready.store(true, Ordering::Relaxed);
    later
}

const TABLE: &str = "| Изображение | Слот |\n|---|---|\n";

#[test]
fn a_picture_that_loads_later_shows_everywhere_without_a_click() {
    let cases = [
        "![[a.png]]".to_owned(),
        "![x](a.png)".to_owned(),
        "текст ![x](a.png) дальше".to_owned(),
        "> ![](a.png)".to_owned(),
        "> текст ![](a.png)".to_owned(),
        "> [!note]\n> ![[a.png]]".to_owned(),
        "- ![[a.png|120]]".to_owned(),
        "1. ![alt](a.png)".to_owned(),
        "<img src=\"a.png\" width=\"150\" />".to_owned(),
        "[![x](a.png)](https://example.com)".to_owned(),
        "![[a.png|right]]".to_owned(),
        format!("{TABLE}| ![[a.png]] | [[Оружие]] |"),
        format!("{TABLE}| ![[a.png\\|64]] | [[Оружие]] |"),
        format!("{TABLE}| ![x](a.png) | Лук |"),
        format!("{TABLE}| текст ![x](a.png) | Лук |"),
        format!("{TABLE}| ![[a.png]] | ![[b.png]] |\n| ![[c.png]] | текст |"),
        format!("{TABLE}| ![[a.png]] | Лук |\n<!--q-table:{{\"merges\":[],\"cols\":[200,150]}}-->"),
        format!("| ![[a.png]] | Слот |\n|---|---|\n| Лук | Плащ |"),
        format!("{TABLE}| текст<br>![[a.png]] | Лук |"),
        format!("до\n\n{TABLE}| ![[a.png]] | Лук |\n\nпосле"),
        format!("{TABLE}| ![[a.png]] | Лук |\n\n{TABLE}| ![[b.png]] | Плащ |"),
        format!("{TABLE}| **Лук** ![x](a.png) | `код` |"),
    ];
    let mut page = Page::new();
    for text in &cases {
        let at_once = page.open(text, ready());
        assert!(pictures(&at_once) > 0, "картинка не показана, даже когда готова сразу: {text}");
        let later = Arc::new(Later::default());
        let mut doc = page.open(text, later.clone());
        assert_eq!(pictures(&doc), 0, "картинка ещё не загружена: {text}");
        later.ready.store(true, Ordering::Relaxed);
        page.lay(&mut doc);
        assert_eq!(pictures(&doc), pictures(&at_once), "догрузившаяся картинка не показана без щелчка: {text}");
        assert_eq!(doc.height(), at_once.height(), "высота не та, что при сразу готовой картинке: {text}");
    }
}

#[test]
fn pictures_of_a_table_taller_than_the_screen_stay_in_the_cache_while_it_stands_still() {
    let rows: String = (0..12).map(|i| format!("| ![[{i}.png]] | Слот {i} |\n")).collect();
    let mut page = Page::new();
    for (text, keep) in [(format!("{TABLE}{rows}\nпосле"), (0.0, 300.0)), (format!("{TABLE}{rows}"), (0.0, 10_000.0)), ("до\n\n![[a.png]]\n\nтекст ![x](b.png)".to_owned(), (0.0, 10_000.0))] {
        let later = ready();
        let mut doc = page.open_in(&text, later.clone(), keep);
        for _ in 0..3 {
            page.lay(&mut doc);
        }
        assert_eq!(*later.dropped.lock().unwrap(), Vec::<String>::new(), "показанная картинка выпала из кэша: {keep:?}");
    }
}

#[test]
fn a_link_to_a_note_that_appears_later_lights_up_everywhere_without_a_click() {
    let mut page = Page::new();
    for text in ["[[Оружие]]".to_owned(), "> [[Оружие]]".to_owned(), format!("{TABLE}| ![[a.png]] | [[Оружие]] |"), format!("{TABLE}| текст [[Оружие]] | Лук |")] {
        let later = ready();
        *later.missing.lock().unwrap() = (Arc::new(HashMap::from([("Оружие".to_owned(), None)])), 1);
        let mut doc = page.open(&text, later.clone());
        assert!(missing(&doc) > 0, "ссылка на несуществующую заметку не тусклая: {text}");
        *later.missing.lock().unwrap() = (Arc::default(), 2);
        page.lay(&mut doc);
        assert_eq!(missing(&doc), 0, "ссылка на появившуюся заметку осталась тусклой без щелчка: {text}");
    }
}
