use super::*;
use crate::ui::editor::{TextAction, TextEditor};
use crate::ui::scroll::ScrollArea;
use crate::ui::settings::Binding;
use crate::ui::settings::controls::InputBox;
use masonry::core::WidgetId;
use masonry::kurbo::Rect;

type Area = InputBox<ScrollArea<TextEditor>>;

fn opened(words: usize) -> Harness {
    let mut h = Harness::new();
    let root = h.vault.path().to_path_buf();
    h.app.spelling.learn(&root, Vec::new(), (0..words).map(|at| format!("слово{at:04}")).collect());
    crate::disk::wait();
    h.app.open_settings(&mut h.root);
    h.open_section(Section::Spelling);
    h
}

fn area(h: &Harness) -> (WidgetId, Rect) {
    let id = h.binding("поле своих слов", |b| matches!(b, Binding::Area(..)));
    (id, h.root.get_widget(id).unwrap().ctx().bounding_box())
}

fn field(h: &Harness) -> WidgetId {
    h.binding("текст своих слов", |b| matches!(b, Binding::Text { .. }))
}

fn offset(h: &Harness) -> f64 {
    let area = h.root.get_widget(area(h).0).unwrap();
    let scroll = area.downcast::<Area>().unwrap().children()[0].downcast::<ScrollArea<TextEditor>>().map(|scroll| scroll.inner().offset());
    scroll.unwrap()
}

fn pull(h: &mut Harness, by: f64, pointer: PointerInfo) {
    let (_, frame) = area(h);
    let corner = (frame.x1 - 6.0, frame.y1 - 6.0);
    h.drag_with(corner, (corner.0, corner.1 + by), pointer);
}

#[test]
fn the_corner_stretches_the_field_and_the_height_is_remembered() {
    let mut h = opened(3);
    let (_, before) = area(&h);
    assert!(before.width() > 400.0 && before.height() > 80.0, "поле тесное: {before:?}");
    for pointer in [MOUSE, TOUCH] {
        let (_, frame) = area(&h);
        pull(&mut h, 60.0, pointer);
        assert_eq!(area(&h).1.height(), frame.height() + 60.0);
    }
    let tall = area(&h).1.height();
    h.escape();
    h.app.open_settings(&mut h.root);
    let _ = h.root.redraw();
    assert_eq!(area(&h).1.height(), tall, "высота забыта после закрытия настроек");
    pull(&mut h, -5000.0, MOUSE);
    let least = area(&h).1.height();
    assert!(least > 40.0 && least < before.height(), "поле схлопнулось: {least}");
    crate::disk::wait();
    let mut h = h.restarted(1.0);
    h.app.open_settings(&mut h.root);
    let _ = h.root.redraw();
    assert_eq!(area(&h).1.height(), least, "высота забыта после перезапуска");
    let (_, frame) = area(&h);
    h.press(PointerState { count: 2, ..pointer_at(frame.x1 - 6.0, frame.y1 - 6.0, 1.0) }, PointerButton::Primary, MOUSE);
    assert_eq!(area(&h).1.height(), before.height(), "двойной щелчок возвращает обычную высоту");
}

#[test]
fn a_long_list_scrolls_inside_the_field_and_then_passes_the_wheel_on() {
    let mut h = opened(400);
    let (_, frame) = area(&h);
    let at = (frame.center().x, frame.center().y);
    assert!(h.scroll(at, 1.0, (0.0, -80.0)));
    let _ = h.root.redraw();
    assert_eq!(offset(&h), 80.0);
    assert_eq!(area(&h).1, frame, "прокрутка внутри сдвинула окно настроек");
    h.scroll(at, 1.0, (0.0, -100_000.0));
    let _ = h.root.redraw();
    let end = offset(&h);
    h.scroll(at, 1.0, (0.0, -80.0));
    let _ = h.root.redraw();
    assert_eq!(offset(&h), end);
    h.drag((frame.x1 - 6.0, frame.y0 + 30.0), (frame.x1 - 6.0, frame.y0 - 500.0));
    assert!(offset(&h) < end, "полоса прокрутки не тянется");

    let id = field(&h);
    h.root.focus_on(Some(id));
    h.root.edit_widget(id, |mut w| {
        let mut editor = w.downcast::<TextEditor>();
        let end = editor.widget.text().len();
        TextEditor::select_byte_range(&mut editor, end, end);
    });
    h.type_text(", новое");
    let _ = h.root.redraw();
    assert_eq!(offset(&h), end, "каретка в конце списка не видна");
}

#[test]
fn a_pasted_list_becomes_separate_words() {
    let mut h = opened(0);
    let (id, typed) = (field(&h), "Аквилум, мирр;  iPhone\tслово,, слово2");
    h.root.edit_widget(id, |mut w| TextEditor::reset_text(&mut w.downcast(), typed));
    h.send(id, TextAction::Entered(typed.into()));
    assert_eq!(h.app.spelling.words(), ["iPhone", "Аквилум", "мирр", "слово", "слово2"]);
    h.root.edit_widget(id, |mut w| TextEditor::reset_text(&mut w.downcast(), "мирр"));
    let (area, _) = area(&h);
    h.send(area, crate::ui::settings::controls::FieldAction::Committed);
    assert_eq!(h.app.spelling.words(), ["мирр"], "правка сохраняется, когда поле теряет фокус");
}
