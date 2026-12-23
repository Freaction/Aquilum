use std::sync::Arc;

use masonry::app::RenderRoot;
use masonry::core::{BrushIndex, NewWidget, PointerEvent};
use masonry::kurbo::{Point, Rect};

use super::support::{TAG, editor_id, focused, unfocused};
use crate::test_dir::{MOUSE, Signals, TOUCH, moved, pointer_at, primary, tip_frame, watched};
use crate::ui::editor::TextEditor;
use crate::ui::editor::resolve::{Book, Fetch, Grid, Media, Request, Resolver, Unresolved};
use crate::ui::keymap::gesture::TIP_DELAY;

const TEXT: &str = "Текст [[Работа:Отчёт]] и [[Нет такой]] и [[Есть]] и [[Дом:План|план]]";
const NO_BASE: &str = "Базы «Работа» нет в списке";
const TWINS: &str = "Несколько баз называются «Дом»";

struct Gaps(Arc<Unresolved>);

impl Resolver for Gaps {
    fn dataview(&self, _query: &str) -> (Fetch<Grid>, u64) {
        (Fetch::Pending, 0)
    }
    fn media(&self, _source: &str, _wiki: bool, _width: Option<f64>) -> (Fetch<Media>, u64) {
        (Fetch::Pending, 0)
    }
    fn book(&self, _target: &str) -> (Fetch<Book>, u64) {
        (Fetch::Pending, 0)
    }
    fn request(&self, _request: Request) {}
    fn unresolved(&self) -> (Arc<Unresolved>, u64) {
        (Arc::clone(&self.0), 1)
    }
}

fn editor() -> TextEditor {
    let gaps = Unresolved::from([("Работа:Отчёт".to_owned(), Some(NO_BASE.to_owned())), ("Нет такой".to_owned(), None), ("Дом:План".to_owned(), Some(TWINS.to_owned()))]);
    let resolver: Arc<dyn Resolver> = Arc::new(Gaps(Arc::new(gaps)));
    TextEditor::new(TEXT).markdown().with_resolver(Some(resolver))
}

fn warnings(root: &RenderRoot) -> Vec<(Rect, String)> {
    root.get_widget_with_tag(TAG).expect("редактор").inner().warnings()
}

fn brush(root: &RenderRoot, part: &str) -> Option<BrushIndex> {
    root.get_widget_with_tag(TAG).expect("редактор").inner().brush_at(TEXT.find(part).expect("часть текста"))
}

fn hover(root: &mut RenderRoot, at: Point) {
    root.handle_pointer_event(moved(MOUSE, pointer_at(at.x, at.y, 1.0)));
}

fn shown_after_delay(root: &mut RenderRoot, signals: &Signals) -> Option<String> {
    std::thread::sleep(TIP_DELAY);
    tip_frame(root, signals).0.map(|(text, _)| text)
}

#[test]
fn only_links_with_a_warning_get_an_icon_and_every_missing_link_is_dimmed_alike() {
    let root = unfocused(editor(), 900, 200);

    let found = warnings(&root);
    assert_eq!(found.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>(), [NO_BASE, TWINS]);
    assert!(found.iter().all(|(icon, _)| icon.width() > icon.height() && icon.height() > 4.0), "{found:?}");
    assert!(found[0].0.x1 <= found[1].0.x0, "значки идут за своими ссылками по порядку: {found:?}");
    assert_eq!(brush(&root, "Работа"), brush(&root, "Нет такой"));
    assert_eq!(brush(&root, "Работа"), brush(&root, "план"));
    assert_ne!(brush(&root, "Работа"), brush(&root, "Есть"));
}

#[test]
fn the_icon_steps_aside_while_the_caret_is_inside_its_link() {
    let mut root = focused(editor(), 900, 200);
    let id = editor_id(&root);
    let inside = TEXT.find("Отчёт").unwrap();
    root.edit_widget(id, |mut w| TextEditor::select_byte_range(&mut w.downcast(), inside, inside));
    let _ = root.redraw();
    assert_eq!(warnings(&root).iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>(), [TWINS]);

    root.edit_widget(id, |mut w| TextEditor::select_byte_range(&mut w.downcast(), 0, 0));
    let _ = root.redraw();
    assert_eq!(warnings(&root).len(), 2);
}

#[test]
fn hovering_an_icon_shows_its_warning_and_moving_away_or_pressing_hides_it() {
    let (mut root, signals) = watched(NewWidget::new(editor()).with_tag(TAG).erased(), 900, 200);
    let found = warnings(&root);
    let (first, second) = (found[0].0.center(), found[1].0.center());

    hover(&mut root, first);
    assert!(tip_frame(&mut root, &signals).0.is_none(), "подсказка без задержки");
    assert_eq!(shown_after_delay(&mut root, &signals).as_deref(), Some(NO_BASE));

    hover(&mut root, Point::new(first.x + 1.0, first.y));
    assert!(!tip_frame(&mut root, &signals).1, "сдвиг в пределах значка не прячет подсказку");

    hover(&mut root, second);
    assert!(tip_frame(&mut root, &signals).1, "переход к другому значку не убрал прежнюю подсказку");
    assert_eq!(shown_after_delay(&mut root, &signals).as_deref(), Some(TWINS));

    hover(&mut root, Point::new(2.0, second.y));
    assert!(tip_frame(&mut root, &signals).1, "подсказка осталась над обычным текстом");
    assert_eq!(shown_after_delay(&mut root, &signals), None);

    hover(&mut root, first);
    assert_eq!(shown_after_delay(&mut root, &signals).as_deref(), Some(NO_BASE));
    root.handle_pointer_event(PointerEvent::Down(primary(pointer_at(first.x, first.y, 1.0))));
    assert!(tip_frame(&mut root, &signals).1, "нажатие не убрало подсказку");
}

#[test]
fn a_finger_on_an_icon_never_starts_a_tooltip() {
    let (mut root, signals) = watched(NewWidget::new(editor()).with_tag(TAG).erased(), 900, 200);
    let icon = warnings(&root)[0].0.center();
    root.handle_pointer_event(moved(TOUCH, pointer_at(icon.x, icon.y, 1.0)));
    assert_eq!(shown_after_delay(&mut root, &signals), None);
}
