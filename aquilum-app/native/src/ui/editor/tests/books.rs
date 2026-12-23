use std::sync::Arc;

use masonry::app::RenderRoot;

use super::support::{PAGE, TAG, click, scrolled};
use crate::ui::editor::TextEditor;
use crate::ui::editor::resolve::{Book, Fetch, Grid, Media, Request, Resolver};
use crate::ui::scroll::ScrollArea;

const BOOKS: usize = 60;

struct Shelf;

impl Resolver for Shelf {
    fn dataview(&self, _query: &str) -> (Fetch<Grid>, u64) {
        (Fetch::Pending, 0)
    }
    fn media(&self, _source: &str, _wiki: bool, _width: Option<f64>) -> (Fetch<Media>, u64) {
        (Fetch::Pending, 0)
    }
    fn book(&self, target: &str) -> (Fetch<Book>, u64) {
        (Fetch::Ready(Book { title: target.to_owned(), linked: true, author: "Автор".into(), cover: None, pages: None, file: None, page: None, document: None }), 0)
    }
    fn request(&self, _request: Request) {}
}

fn top(root: &RenderRoot, offset: usize) -> f64 {
    let w = root.get_widget_with_tag(TAG).unwrap();
    w.ctx().window_transform().translation().y + w.inner().top_of(offset).unwrap()
}

#[test]
fn a_click_on_a_book_deep_in_a_long_group_opens_the_whole_group_under_the_pointer() {
    let lines: Vec<String> = (0..BOOKS).map(|i| format!("> [!book] [[Книга {i}]]\n")).collect();
    let text = format!("Прочитанные книги\n\n{}\nпосле\n", lines.concat());
    let start = |i: usize| text.find(&lines[i]).unwrap();
    let end = text.find("после").unwrap() - 1;
    let mut root = scrolled(TextEditor::new(&text).markdown().with_resolver(Some(Arc::new(Shelf))), 600, 400);
    let row = (top(&root, end) - top(&root, start(0))) / BOOKS as f64;
    let local = root.get_widget_with_tag(TAG).unwrap().inner().top_of(start(0)).unwrap();
    let page = root.get_widget_with_tag(PAGE).unwrap().id();
    root.edit_widget(page, |mut w| ScrollArea::set_offset(&mut w.downcast::<ScrollArea<TextEditor>>(), local + 30.0 * row - 150.0));
    for _ in 0..3 {
        let _ = root.redraw();
    }
    let pressed = top(&root, start(0)) + 30.0 * row;
    click(&mut root, 30.0, pressed + row / 2.0);
    let caret = root.get_widget_with_tag(TAG).unwrap().inner().caret_offset();
    assert_eq!(caret, start(30), "щелчок по тридцатой книге поставил каретку не в её строку");
    let source = top(&root, end) - top(&root, start(0));
    assert!(source < BOOKS as f64 * row / 2.0, "открылась не вся группа: высота {source}, карточкой была {}", BOOKS as f64 * row);
    let moved = top(&root, start(30)) - pressed;
    assert!(moved.abs() <= 1.0, "строка книги уехала из-под указателя на {moved}");
}
