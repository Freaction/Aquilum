use std::sync::{Arc, Mutex};

use masonry::app::{RenderRoot, RenderRootSignal};
use masonry::core::keyboard::{Key, Modifiers, NamedKey};
use masonry::core::{NewWidget, PointerButton, PointerButtonEvent, PointerEvent, PointerState};
use masonry::kurbo::{Point, Rect};

use super::support::{TAG, click, command_key, drag, drag_touch, editor_id, hold_touch, named, press, swipe, tap, tap_touch, text, typing, wheel};
use crate::test_dir::{MOUSE, command, moved, pointer_at};
use crate::ui::editor::TextEditor;
use crate::ui::editor::resolve::{Book, Fetch, Grid, Media, Request, Resolver};

#[derive(Default)]
struct Probe(Mutex<Vec<String>>);

impl Probe {
    fn seen(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

impl Resolver for Probe {
    fn dataview(&self, _query: &str) -> (Fetch<Grid>, u64) {
        (Fetch::Pending, 0)
    }
    fn media(&self, _source: &str, _wiki: bool, _width: Option<f64>) -> (Fetch<Media>, u64) {
        (Fetch::Pending, 0)
    }
    fn book(&self, _target: &str) -> (Fetch<Book>, u64) {
        (Fetch::Pending, 0)
    }
    fn request(&self, request: Request) {
        let seen = match request {
            Request::Open { target, .. } => format!("открыть {target}"),
            Request::TableMenu { commands, .. } => format!("меню {:?}", commands.iter().filter(|(_, on)| *on).map(|(command, _)| command).collect::<Vec<_>>()),
            _ => return,
        };
        self.0.lock().unwrap().push(seen);
    }
}

fn bench(source: &str) -> (RenderRoot, Arc<Probe>) {
    let probe = Arc::new(Probe::default());
    let (resolver, copies): (Arc<dyn Resolver>, _) = (probe.clone(), probe.clone());
    let editor = TextEditor::new(source).markdown().with_resolver(Some(resolver));
    let mut root = RenderRoot::new(
        NewWidget::new(editor).with_tag(TAG).erased(),
        move |signal| {
            if let RenderRootSignal::ClipboardStore(text) = signal {
                copies.0.lock().unwrap().push(format!("копия {text}"));
            }
        },
        crate::test_dir::options(600, 600, 1.0),
    );
    root.focus_on(Some(editor_id(&root)));
    let _ = root.redraw();
    (root, probe)
}

const TAIL: &str = " | b |\n| --- | --- |\n| 1 | 2 |\n<!--q-table:{\"merges\":[],\"cols\":[400,150]}-->\nпосле";

fn table(value: &str) -> String {
    format!("| {value}{TAIL}")
}

fn focused(root: &RenderRoot) -> Option<&TextEditor> {
    let widget = root.get_widget(root.focused_widget()?)?;
    Some(widget.downcast::<TextEditor>()?.inner())
}

fn focus(root: &RenderRoot) -> (String, usize, String) {
    let editor = focused(root).expect("фокус не в редакторе");
    (editor.text(), editor.caret_offset(), editor.selected())
}

fn in_cell(root: &RenderRoot) -> bool {
    root.focused_widget() != Some(editor_id(root))
}

fn cell_box(root: &RenderRoot) -> Rect {
    assert!(in_cell(root), "ячейка не открыта");
    root.get_widget(root.focused_widget().unwrap()).unwrap().ctx().bounding_box()
}

fn cell_value(root: &RenderRoot) -> String {
    let source = text(root);
    let lines: Vec<&str> = source.lines().take_while(|line| *line != "после").collect();
    crate::ui::editor::table::parse(&lines).expect("таблица разобралась").value(0, 0).to_owned()
}

fn entered(value: &str, cell: bool) -> (RenderRoot, Arc<Probe>) {
    let (mut root, probe) = bench(&if cell { table(value) } else { value.to_owned() });
    if cell {
        click(&mut root, 420.0, 55.0);
    } else {
        let id = editor_id(&root);
        root.edit_widget(id, |mut w| TextEditor::select_byte_range(&mut w.downcast(), value.len(), value.len()));
        let _ = root.redraw();
    }
    assert_eq!(focus(&root), (value.to_owned(), value.len(), String::new()), "каретка не встала в конец {value:?}");
    assert_eq!(in_cell(&root), cell);
    probe.seen();
    (root, probe)
}

fn at(root: &RenderRoot, x: f64) -> (f64, f64) {
    let widget = root.get_widget(root.focused_widget().unwrap()).unwrap();
    let y = widget.downcast::<TextEditor>().unwrap().inner().caret_rect().center().y;
    let point = widget.ctx().window_transform() * Point::new(x, y);
    (point.x, point.y)
}

fn outcome(root: &RenderRoot, probe: &Probe, cell: bool) -> ((String, usize, String), Vec<String>) {
    let focus = focus(root);
    if cell {
        assert_eq!(cell_value(root), focus.0, "ячейка в файле разошлась с открытой ячейкой");
    }
    (focus, probe.seen())
}

const VALUES: [&str; 6] = ["[[Цель]] и текст", "- [ ] дело", "**жирный** и `код`", "[сайт](https://example.com) хвост", "1. пункт", "> цитата"];

const GRID: &str = "| a | b |\n| --- | --- |\n| 1 | [[Цель]] |\n| x | y |\n<!--q-table:{\"merges\":[],\"cols\":[150,150]}-->\nпосле";

fn centers(root: &mut RenderRoot) -> Vec<Point> {
    click(root, 60.0, 55.0);
    let mut centers = vec![cell_box(root).center()];
    for _ in 1..6 {
        named(root, NamedKey::Tab);
        centers.push(cell_box(root).center());
    }
    named(root, NamedKey::Escape);
    assert_eq!(text(root), GRID, "обход ячеек изменил таблицу");
    centers
}

mod closed;
mod cursor;
mod editing;
mod gestures;
mod pictures;
