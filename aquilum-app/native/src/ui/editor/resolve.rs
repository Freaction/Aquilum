use std::collections::HashMap;
use std::sync::Arc;

use masonry::kurbo::Point;
use masonry::peniko::ImageBrush;

use super::embed::media::EmbedLine;
use super::table::Command;

pub type Unresolved = HashMap<String, Option<String>>;

#[derive(Clone, Debug, PartialEq)]
pub enum Fetch<T> {
    Pending,
    Ready(T),
    Missing(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    Link { text: String, target: String },
    Progress(f64),
    Check { done: bool, target: String, line: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Table,
    List,
    Tasks,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub shape: Shape,
    pub title: Option<String>,
    pub columns: Vec<String>,
    pub rows: Arc<[Vec<Vec<Part>>]>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub title: String,
    pub linked: bool,
    pub author: String,
    pub cover: Option<ImageBrush>,
    pub pages: Option<(u32, u32)>,
    pub file: Option<std::path::PathBuf>,
    pub page: Option<std::path::PathBuf>,
    pub document: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Media {
    pub image: Option<ImageBrush>,
    pub natural: (u32, u32),
    pub vector: bool,
    pub video: bool,
    pub path: Option<std::path::PathBuf>,
}

#[derive(Clone, Debug)]
pub enum Request {
    TableMenu { at: Point, commands: Vec<(Command, bool)> },
    FileMenu { file: std::path::PathBuf, at: Point },
    Open { target: String, wiki: bool, new_tab: bool },
    View(ImageBrush, Option<std::path::PathBuf>),
    Watch { video: std::path::PathBuf, editor: masonry::core::WidgetId },
    ToggleTask { target: String, line: usize },
    Read { file: std::path::PathBuf, page: Option<std::path::PathBuf> },
    Suggest(Option<Suggestions>),
    Commands { editor: masonry::core::WidgetId, caret: masonry::kurbo::Rect, slash: usize },
    LinkTitle { editor: masonry::core::WidgetId, placeholder: String, url: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestions {
    pub editor: masonry::core::WidgetId,
    pub caret: masonry::kurbo::Rect,
    pub query: String,
    pub items: Vec<String>,
    pub selected: usize,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub enum Need {
    Media(String, bool, Option<u64>),
    Grid(String),
    Book(String),
}

#[derive(Default, Hash)]
pub struct Needs(Vec<(Need, u64)>);

impl Needs {
    pub const fn new() -> Needs {
        Needs(Vec::new())
    }

    pub fn media(&mut self, resolver: &dyn Resolver, line: &EmbedLine) -> Fetch<Media> {
        let width = line.params.whole();
        let (fetched, stamp) = resolver.media(&line.src, line.wiki, width);
        self.0.push((Need::Media(line.src.clone(), line.wiki, width.map(f64::to_bits)), stamp));
        fetched
    }

    pub fn grid(&mut self, resolver: &dyn Resolver, query: &str) -> Fetch<Grid> {
        let (fetched, stamp) = resolver.dataview(query);
        self.0.push((Need::Grid(query.to_owned()), stamp));
        fetched
    }

    pub fn book(&mut self, resolver: &dyn Resolver, target: &str) -> Fetch<Book> {
        let (fetched, stamp) = resolver.book(target);
        self.0.push((Need::Book(target.to_owned()), stamp));
        fetched
    }

    pub fn stale(&self, resolver: &dyn Resolver) -> bool {
        self.0.iter().any(|(need, stamp)| {
            let now = match need {
                Need::Media(source, wiki, width) => resolver.media(source, *wiki, width.map(f64::from_bits)).1,
                Need::Grid(query) => resolver.dataview(query).1,
                Need::Book(target) => resolver.book(target).1,
            };
            now != *stamp
        })
    }
}

pub trait Resolver: Send + Sync {
    fn dataview(&self, query: &str) -> (Fetch<Grid>, u64);
    fn media(&self, source: &str, wiki: bool, width: Option<f64>) -> (Fetch<Media>, u64);
    fn book(&self, target: &str) -> (Fetch<Book>, u64);
    fn request(&self, request: Request);
    fn sweep(&self) {}
    fn suggest(&self, _query: &str) -> Option<Vec<String>> {
        None
    }
    fn suggest_min(&self) -> Option<usize> {
        None
    }
    fn unresolved(&self) -> (Arc<Unresolved>, u64) {
        (Arc::default(), 0)
    }
    fn resolve(&self, _targets: Vec<String>) {}
    fn misspelled(&self, _word: &str) -> bool {
        false
    }
    fn video_memory(&self, _video: &std::path::Path) -> Option<crate::video::Memory> {
        None
    }
}
