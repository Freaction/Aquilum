use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use masonry::app::{RenderRoot, RenderRootSignal};
use masonry::core::{LayerType, NewWidget, PointerEvent, WidgetId, WidgetTag, WindowEvent};
use masonry::kurbo::Rect;
use masonry::properties::types::{CrossAxisAlignment, MainAxisAlignment};
use masonry::widgets::Flex;

use super::TipLayer;
use crate::test_dir::{MOUSE, TOUCH, moved, pointer_at, primary};
use crate::ui::keymap::Command;
use crate::ui::keymap::gesture::TIP_DELAY;
use crate::ui::widgets::IconButton;

const BUTTON: WidgetTag<IconButton> = WidgetTag::named("кнопка");
type Signals = Rc<RefCell<Vec<RenderRootSignal>>>;

fn corner() -> (RenderRoot, Signals, Rect) {
    let button = NewWidget::new(IconButton::new(crate::ui::icons::SEARCH, "Поиск").keys(Command::QuickOpen)).with_tag(BUTTON);
    let column = Flex::column().main_axis_alignment(MainAxisAlignment::End).cross_axis_alignment(CrossAxisAlignment::End).with_fixed(button);
    let signals: Signals = Rc::default();
    let sink = Rc::clone(&signals);
    let mut root = RenderRoot::new(NewWidget::new(column).erased(), move |signal| sink.borrow_mut().push(signal), crate::test_dir::options(400, 300, 1.0));
    crate::ui::theme::register_fonts(&mut root);
    let _ = root.redraw();
    let rect = root.get_widget_with_tag(BUTTON).unwrap().ctx().bounding_box();
    (root, signals, rect)
}

fn frame(root: &mut RenderRoot, signals: &Signals) -> (Option<(String, WidgetId)>, bool) {
    crate::ui::timer::fire(root, Instant::now());
    root.handle_window_event(WindowEvent::AnimFrame(Duration::from_millis(16)));
    let (mut shown, mut removed) = (None, false);
    let taken = std::mem::take(&mut *signals.borrow_mut());
    for signal in taken {
        match signal {
            RenderRootSignal::NewLayer(LayerType::Tooltip(text), widget, at) => {
                shown = Some((text, widget.id()));
                root.add_layer(widget, at);
            }
            RenderRootSignal::RemoveLayer(id) => {
                root.remove_layer(id);
                removed = true;
            }
            _ => {}
        }
    }
    let _ = root.redraw();
    (shown, removed)
}

#[test]
fn a_mouse_hover_shows_the_label_with_keys_inside_the_window_and_a_press_hides_it() {
    let (mut root, signals, button) = corner();
    let at = pointer_at(button.center().x, button.center().y, 1.0);
    root.handle_pointer_event(moved(MOUSE, at.clone()));
    assert!(frame(&mut root, &signals).0.is_none(), "подсказка без задержки");
    std::thread::sleep(TIP_DELAY);
    let (shown, _) = frame(&mut root, &signals);
    let (text, layer) = shown.expect("подсказка не появилась");
    assert_eq!(text, "Поиск");
    let tip = root.get_widget(layer).unwrap();
    assert_eq!(tip.children().len(), 2, "в подсказке нет сочетания клавиш");
    let bubble = tip.downcast::<TipLayer>().unwrap().inner().bubble;
    assert!(Rect::new(0.0, 0.0, 400.0, 300.0).contains(bubble.origin()) && bubble.x1 <= 400.0 && bubble.y1 <= 300.0, "подсказка вышла за окно: {bubble:?}");
    assert!(bubble.y1 <= button.y0, "у нижнего края подсказка должна встать над кнопкой: {bubble:?} {button:?}");

    root.handle_pointer_event(PointerEvent::Down(primary(at)));
    assert!(frame(&mut root, &signals).1, "нажатие не убрало подсказку");
}

#[test]
fn a_finger_never_starts_a_tooltip() {
    let (mut root, _, button) = corner();
    root.handle_pointer_event(moved(TOUCH, pointer_at(button.center().x, button.center().y, 1.0)));
    assert!(crate::ui::timer::next().is_none());
}

fn laid_out(text: &str, keys: Option<&str>) -> (Rect, Vec<Rect>) {
    const TIP: WidgetTag<TipLayer> = WidgetTag::named("подсказка");
    let tip = TipLayer::new(text, keys, Rect::new(600.0, 500.0, 700.0, 540.0), masonry::kurbo::Axis::Vertical).with_tag(TIP);
    let mut root = RenderRoot::new(tip.erased(), |_| {}, crate::test_dir::options(800, 600, 1.0));
    crate::ui::theme::register_fonts(&mut root);
    let _ = root.redraw();
    let layer = root.get_widget_with_tag(TIP).unwrap();
    (layer.inner().bubble, layer.children().iter().map(|child| child.ctx().bounding_box()).collect())
}

#[test]
fn a_short_label_keeps_the_bubble_narrow_with_keys_on_the_same_line() {
    let (bubble, parts) = laid_out("Поиск", Some("Ctrl + O"));
    assert!(bubble.width() < crate::ui::tokens::size::TOOLTIP_MAX_WIDTH / 2.0, "короткая подсказка растянута: {bubble:?}");
    let (text, keys) = (parts[0], parts[1]);
    assert!(keys.x0 >= text.x1 && (keys.center().y - text.center().y).abs() < 1.0, "клавиши не в строке с текстом: {text:?} {keys:?}");
    let (alone, _) = laid_out("Поиск", None);
    assert!(alone.width() < bubble.width(), "без клавиш подсказка не уже: {alone:?} {bubble:?}");
}

#[test]
fn a_long_label_wraps_inside_the_bubble_with_keys_below() {
    let (bubble, parts) = laid_out("Источник звука: Микрофон и звук компьютера, а ещё очень длинное пояснение", Some("Ctrl + Shift + D"));
    assert!(bubble.width() <= crate::ui::tokens::size::TOOLTIP_MAX_WIDTH + 0.5, "{bubble:?}");
    for part in &parts {
        assert!(part.x1 <= bubble.x1 + 0.5 && part.y1 <= bubble.y1 + 0.5, "текст вышел за подсказку: {part:?} {bubble:?}");
    }
    let (text, keys) = (parts[0], parts[1]);
    assert!(keys.y0 >= text.y1 && keys.x0 == text.x0, "клавиши не под текстом: {text:?} {keys:?}");
}
