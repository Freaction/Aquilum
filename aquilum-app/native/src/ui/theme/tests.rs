use std::sync::Arc;

use masonry::peniko::{Blob, Color};

use super::colors::DEFAULT_PRIMARY;
use super::fonts::bundled;
use super::parse_hex;
use crate::ui::tokens;

#[test]
fn bundled_fonts_answer_to_the_names_styles_ask_for() {
    use masonry::parley::fontique::{Collection, CollectionOptions};
    let mut collection = Collection::new(CollectionOptions { system_fonts: false, ..CollectionOptions::default() });
    let mut names = Vec::new();
    for data in bundled::FONTS {
        for (id, infos) in collection.register_fonts(Blob::new(Arc::new(*data)), None) {
            let italic = infos.iter().any(|info| info.style() != masonry::parley::fontique::FontStyle::Normal);
            names.extend(collection.family_name(id).map(|name| (name.to_owned(), italic)));
        }
    }
    for wanted in ["Inter", "Inter Cyrillic", "iA Writer Mono", "iA Writer Quattro"] {
        for italic in [false, true] {
            assert!(names.iter().any(|(name, i)| name == wanted && *i == italic), "нет {wanted} (курсив: {italic}), есть {names:?}");
        }
    }
}

#[cfg(target_os = "windows")]
fn has_table(data: &[u8], index: u32, tag: &[u8; 4]) -> bool {
    let read = |at: usize| u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as usize;
    let base = if &data[..4] == b"ttcf" { read(12 + 4 * index as usize) } else { 0 };
    let tables = u16::from_be_bytes([data[base + 4], data[base + 5]]) as usize;
    (0..tables).any(|i| &data[base + 12 + 16 * i..base + 16 + 16 * i] == tag)
}

#[cfg(target_os = "windows")]
#[test]
fn symbols_and_emoji_find_a_font() {
    use super::{editor_font, font_context, ui_font};
    use masonry::parley::{LayoutContext, PositionedLayoutItem, StyleProperty};
    let mut fcx = font_context();
    let mut lcx = LayoutContext::<masonry::core::BrushIndex>::new();
    for family in [editor_font("iA Writer Mono"), editor_font("iA Writer Quattro"), ui_font("Inter")] {
        for text in ["∈ ∉ ⊂ ∪ ⇒ ⇔ ∑ ∏ ∫", "😀🚀❤️👍"] {
            let mut builder = lcx.ranged_builder(&mut fcx, text, 1.0, true);
            builder.push_default(StyleProperty::FontFamily(family.clone()));
            let mut layout = builder.build(text);
            layout.break_all_lines(None);
            for line in layout.lines() {
                for item in line.items() {
                    if let PositionedLayoutItem::GlyphRun(run) = item {
                        let font = run.run().font();
                        assert!(run.glyphs().all(|g| g.id != 0), "{text}: пустые глифы в стеке {family:?}");
                        if text.starts_with('😀') {
                            assert!(has_table(font.data.data(), font.index, b"COLR"), "эмодзи взяты из чёрно-белого шрифта");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn default_primary_recolors_to_original_tokens() {
    let close = |a: Color, b: Color| a.to_rgba8().to_u8_array().iter().zip(b.to_rgba8().to_u8_array()).all(|(x, y)| x.abs_diff(y) <= 1);
    for (dark, original) in [(false, tokens::LIGHT), (true, tokens::DARK)] {
        let [r, g, b] = DEFAULT_PRIMARY.map(|c| f32::from(c) / 255.0);
        let mut theme = original;
        tokens::recolor(&mut theme, dark, [[r, g, b, 1.0], [r, g, b, 1.0], [r * 0.78, g * 0.78, b * 0.78, 1.0]]);
        assert!(close(theme.bg_accent, original.bg_accent));
        assert!(close(theme.bg_accent_subtle, original.bg_accent_subtle));
        assert!(close(theme.text_link, original.text_link));
        assert!(close(theme.border_focus_ring, original.border_focus_ring));
    }
    let mut theme = tokens::LIGHT;
    tokens::recolor(&mut theme, false, [[1.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 1.0], [0.78, 0.0, 0.0, 1.0]]);
    assert_eq!(theme.bg_accent.to_rgba8().to_u8_array(), [255, 0, 0, 255]);
    assert_eq!(parse_hex("#E05A2B"), Some([0xe0, 0x5a, 0x2b]));
    assert_eq!(parse_hex("e05a2"), None);
}

#[test]
fn graph_backdrop_is_the_note_background_in_both_themes() {
    let _lock = super::test_lock();
    let before = super::is_dark();
    for dark in [true, false] {
        super::apply_setting(if dark { "dark" } else { "light" }, dark, "#1471eb");
        let theme = super::current();
        assert_eq!(theme.graph_backdrop, theme.editor_bg, "фон графа не совпадает с фоном заметки (тёмная тема: {dark})");
    }
    super::apply_setting(if before { "dark" } else { "light" }, before, "#1471eb");
}

#[test]
fn a_system_family_is_asked_for_by_its_own_name_with_a_fallback() {
    let masonry::parley::FontFamily::Source(stack) = super::editor_font("Georgia") else { panic!("ожидался список имён") };
    assert!(stack.starts_with("\"Georgia\", \"iA Writer Quattro\""), "{stack}");
    let masonry::parley::FontFamily::Source(mono) = super::editor_font("iA Writer Mono") else { panic!("ожидался список имён") };
    assert!(mono.contains("monospace"));
}

#[test]
fn installed_families_are_sorted_unique_and_skip_the_bundled_ones() {
    let known = ["Inter", "iA Writer Quattro", "iA Writer Mono"];
    let names = super::installed_families(&known);
    assert!(names.windows(2).all(|pair| pair[0].to_lowercase() <= pair[1].to_lowercase()));
    assert!(names.iter().all(|name| !known.contains(&name.as_str()) && !name.starts_with(['.', '@'])));
}

#[test]
fn text_on_a_light_custom_accent_stays_readable_and_the_default_keeps_white() {
    use super::colors::{contrast, themed};
    for hex in ["#FFE066", "#F2F2F2", "#7CFC00", "#00E5FF", "#1471EB", "#B00020"] {
        let rgb = parse_hex(hex).unwrap();
        for dark in [false, true] {
            let theme = themed(dark, rgb);
            assert!(contrast(theme.text_on_accent, theme.bg_accent) >= 4.5, "{hex} (тёмная: {dark}): {:.2}", contrast(theme.text_on_accent, theme.bg_accent));
            assert!(contrast(theme.icon_on_accent, theme.bg_accent) >= 3.0, "значки на {hex} (тёмная: {dark})");
        }
    }
    let default = themed(false, DEFAULT_PRIMARY);
    assert_eq!(default.text_on_accent, tokens::LIGHT.text_on_accent);
}

#[test]
fn text_that_explains_something_is_readable_on_every_surface_in_both_themes() {
    use super::colors::{contrast, themed};
    for dark in [false, true] {
        let theme = themed(dark, DEFAULT_PRIMARY);
        for (surface, background) in [("холст", theme.bg_canvas), ("поверхность", theme.bg_surface), ("приподнятая", theme.bg_surface_raised), ("редактор", theme.editor_bg)] {
            for (role, text) in [("основной", theme.text_primary), ("второстепенный", theme.text_secondary), ("пояснение", super::hint(&theme))] {
                let ratio = contrast(text, background);
                assert!(ratio >= 4.5, "{role} текст на фоне «{surface}» (тёмная: {dark}): контраст {ratio:.2} ниже 4,5");
            }
        }
    }
}
