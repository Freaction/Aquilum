use masonry::app::RenderRoot;
use masonry::core::keyboard::NamedKey;
use masonry::kurbo::Rect;

use super::images::editor_with_images;
use super::support::{TAG, click, focused, named, tap_touch};

fn caret(root: &RenderRoot) -> (usize, Rect) {
    let editor = root.get_widget_with_tag(TAG).unwrap().inner();
    (editor.caret_offset(), editor.caret_box())
}

#[test]
fn a_press_beside_a_picture_puts_the_caret_at_its_side_and_never_on_it() {
    for (lead, params) in [("", "200"), ("", "200|left"), ("> ", "200|left"), ("> ", "200|right")] {
        let line = format!("{lead}![{params}](значок.png)");
        for press in [click, tap_touch] {
            let mut root = focused(editor_with_images(&format!("{line}\n\nпосле")), 600, 400);
            named(&mut root, NamedKey::End);
            let (at, right) = caret(&root);
            assert_eq!(at, line.len());
            named(&mut root, NamedKey::Home);
            let (_, left) = caret(&root);
            assert!(right.x0 - left.x0 >= 200.0, "{line:?}: каретка поверх картинки: {left:?} {right:?}");
            assert!(lead.is_empty() || left.x0 > 10.0, "{line:?}: каретка слилась с полосой цитаты: {left:?}");
            for y in [30.0, 110.0] {
                if params != "200|left" {
                    press(&mut root, right.x0 - 230.0, y);
                    assert_eq!(caret(&root).0, lead.len(), "нажатие слева от {line:?}, высота {y}");
                }
                if params != "200|right" {
                    press(&mut root, right.x0 + 30.0, y);
                    assert_eq!(caret(&root), (line.len(), right), "нажатие справа от {line:?}, высота {y}");
                }
            }
        }
    }
}
