use super::super::markdown::{self, Fonts, Smart, x_at};
use super::tests::{blocks, laid, markdown};
use super::Document;

fn tagged(text: &str, tags: bool) -> Document {
    let mut doc = Document::new(text);
    doc.set_markdown(Some(Fonts::new(16.0, Smart { tags, ..Smart::default() })));
    laid(doc)
}

#[test]
fn indented_text_lines_keep_their_inline_markup() {
    let doc = laid(markdown("текст\n    `код` и #тег\n\tещё `код`"));
    assert_eq!((doc.paragraph(1).decor().codes.len(), doc.paragraph(1).decor().tags.len()), (1, 1), "{:?}", blocks(&doc));
    assert_eq!(doc.paragraph(2).decor().codes.len(), 1, "{:?}", blocks(&doc));
}

#[test]
fn chips_of_neighbouring_tags_do_not_touch_but_text_around_them_is_left_alone() {
    let text = "слово #один #два #три. И #четыре, конец";
    let doc = tagged(text, true);
    let p = doc.paragraph(0);
    let layout = p.laid().expect("абзац свёрстан");
    let chips = markdown::tag_chips(layout, p.decor(), masonry::kurbo::Vec2::ZERO);
    assert_eq!(chips.len(), 4);
    for pair in chips.windows(2) {
        assert!(pair[0].0.rect().x1 + 0.5 <= pair[1].0.rect().x0, "плашки тегов наезжают друг на друга: {:?} и {:?}", pair[0].0.rect(), pair[1].0.rect());
    }
    let plain = tagged(text.replace('#', "").as_str(), true);
    let plain_layout = plain.paragraph(0).laid().expect("абзац свёрстан");
    assert!((x_at(layout, "слово ".len()) - x_at(plain_layout, "слово ".len())).abs() < 0.5, "текст перед первым тегом сдвинут");
}

#[test]
fn tags_get_palette_colors_or_the_accent_when_colors_are_off() {
    let colored = tagged("#один #два #один #Один", true);
    let slots: Vec<Option<usize>> = colored.paragraph(0).decor().tags.iter().map(|(_, slot)| *slot).collect();
    assert!(slots.iter().all(Option::is_some));
    assert_eq!((slots[0], slots[0]), (slots[2], slots[3]), "один и тот же тег получил разные цвета");
    let plain = tagged("#один #два", false);
    assert!(plain.paragraph(0).decor().tags.iter().all(|(_, slot)| slot.is_none()), "при выключенных цветах теги не акцентные");
}

const LONG: &str = "```rust\nlet text = \"строка кода, которая заведомо длиннее колонки шириной в шестьсот точек и поэтому либо уезжает за край, либо переносится\";\nlet b = 2;\n```";

fn code(smart: Smart) -> Document {
    let mut doc = Document::new(LONG);
    doc.set_markdown(Some(Fonts::new(16.0, smart)));
    laid(doc)
}

#[test]
fn code_lines_are_numbered_unless_numbering_is_switched_off() {
    let (numbered, bare) = (code(Smart::default()), code(Smart { numbers: false, ..Smart::default() }));
    let fonts = numbered.markdown.as_ref().unwrap();
    let gutter = 2.0 * f64::from(fonts.ch) + super::super::embed::panel::PAD;
    for line in [1, 2] {
        assert_eq!((numbered.digits(line), bare.digits(line)), (2, 0), "строка {line}");
        assert!((numbered.paragraph(line).decor().x - bare.paragraph(line).decor().x - gutter).abs() < 0.01, "без номеров код начинается от края блока");
    }
    assert_eq!((numbered.digits(0), numbered.digits(3)), (0, 0), "у ограждения блока номера нет");
    let hundred = "```\n".to_owned() + &"x\n".repeat(100) + "```";
    let mut doc = Document::new(&hundred);
    doc.set_markdown(Some(Fonts::new(16.0, Smart::default())));
    assert_eq!(laid(doc).digits(5), 3, "сто строк нумеруются тремя знаками");
    let mut math = Document::new("$$\nx^2\n$$");
    math.set_markdown(Some(Fonts::new(16.0, Smart::default())));
    assert_eq!(laid(math).digits(1), 0, "формула не нумеруется");
}

#[test]
fn code_lines_scroll_sideways_by_default_and_wrap_when_asked() {
    let (scrolled, wrapped) = (code(Smart::default()), code(Smart { wrap: true, ..Smart::default() }));
    let lines = |doc: &Document, line: usize| doc.paragraph(line).laid().expect("строка свёрстана").len();
    assert!(scrolled.paragraph(1).decor().nowrap && lines(&scrolled, 1) == 1, "по умолчанию длинная строка остаётся одной");
    assert!(!wrapped.paragraph(1).decor().nowrap && lines(&wrapped, 1) > 1, "с переносом длинная строка занимает несколько");
    assert_eq!(lines(&wrapped, 2), 1, "короткая строка не переносится");
    assert!(f64::from(wrapped.paragraph(1).laid().unwrap().width()) <= 600.0, "перенесённая строка не шире колонки");
    assert_eq!(wrapped.digits(2), 2, "номера при переносе остаются");
}

#[test]
fn switching_a_flavor_drops_the_sideways_offset_of_code() {
    let mut doc = code(Smart::default());
    let start = doc.paragraph(1).start;
    doc.scrolls.push((start, doc.paragraph(2).end(), 120.0));
    doc.set_flavors(Smart::default());
    assert_eq!(doc.scroll_of(start), 120.0, "те же настройки ничего не сбрасывают");
    doc.set_flavors(Smart { wrap: true, ..Smart::default() });
    assert_eq!(doc.scroll_of(start), 0.0, "перенесённый код не остаётся сдвинутым вбок");
}
