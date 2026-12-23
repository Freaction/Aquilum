use std::sync::Mutex;

use masonry::parley::FontContext;
use masonry::parley::fontique::{Attributes, FallbackKey, FontStyle, FontWeight, FontWidth, GenericFamily, QueryFamily, QueryFont, QueryStatus, Script};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{self, Font, FontData, FontFamily, FontKey, FontResolver, ImageHrefResolver, Options, Resolvers, Tree};
use unicode_script::UnicodeScript;

use super::decode::Decoded;

const WIDTHS: [f32; 9] = [0.5, 0.625, 0.75, 0.875, 1.0, 1.125, 1.25, 1.5, 2.0];

#[derive(Default)]
struct Fonts(Mutex<(Option<FontContext>, Vec<QueryFont>)>);

fn context() -> FontContext {
    let mut context = FontContext::new();
    for font in crate::ui::theme::bundled_fonts() {
        context.collection.register_fonts(font.data.clone(), None);
    }
    context
}

fn family(family: &FontFamily) -> QueryFamily<'_> {
    match family {
        FontFamily::Named(name) => QueryFamily::Named(name),
        FontFamily::Serif => GenericFamily::Serif.into(),
        FontFamily::SansSerif => GenericFamily::SansSerif.into(),
        FontFamily::Cursive => GenericFamily::Cursive.into(),
        FontFamily::Fantasy => GenericFamily::Fantasy.into(),
        FontFamily::Monospace => GenericFamily::Monospace.into(),
    }
}

impl Fonts {
    fn find(&self, font: &Font, fallback: Option<FallbackKey>, fits: impl Fn(&QueryFont) -> bool) -> Option<FontKey> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let (fonts, found) = &mut *state;
        let fonts = fonts.get_or_insert_with(context);
        let style = match font.style() {
            usvg::FontStyle::Normal => FontStyle::Normal,
            usvg::FontStyle::Italic => FontStyle::Italic,
            usvg::FontStyle::Oblique => FontStyle::Oblique(None),
        };
        let mut query = fonts.collection.query(&mut fonts.source_cache);
        query.set_attributes(Attributes::new(FontWidth::from_ratio(WIDTHS[font.stretch() as usize]), style, FontWeight::new(f32::from(font.weight()))));
        query.set_families(font.families().iter().map(family).chain([GenericFamily::SansSerif.into(), QueryFamily::Named("Inter"), QueryFamily::Named("Inter Cyrillic")]));
        if let Some(key) = fallback {
            query.set_fallbacks(key);
        }
        let mut chosen = None;
        query.matches_with(|font| {
            if !fits(font) {
                return QueryStatus::Continue;
            }
            chosen = Some(font.clone());
            QueryStatus::Stop
        });
        let chosen = chosen?;
        let at = found.iter().position(|known| known.blob.id() == chosen.blob.id() && known.index == chosen.index).unwrap_or_else(|| {
            found.push(chosen);
            found.len() - 1
        });
        Some(FontKey(at as u64))
    }
}

impl FontResolver for Fonts {
    fn select_font(&self, font: &Font) -> Option<FontKey> {
        self.find(font, None, |_| true)
    }

    fn select_fallback(&self, c: char, font: &Font, _used: &[FontKey]) -> Option<FontKey> {
        let script = Script::parse(c.script().short_name()).ok()?;
        self.find(font, Some(script.into()), |font| font.charmap().and_then(|map| map.map(c)).is_some_and(|glyph| glyph != 0))
    }

    fn load(&self, key: FontKey) -> Option<FontData> {
        let state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.1.get(key.0 as usize).map(|font| FontData::new(font.blob.clone(), font.index))
    }
}

fn parse(bytes: &[u8], font: &dyn FontResolver) -> Option<Tree> {
    let image_href = ImageHrefResolver { resolve_string: Box::new(|_, _, _| None), ..ImageHrefResolver::default() };
    Tree::from_data(bytes, &Options::default(), &Resolvers { image_href, font }).ok()
}

fn natural(tree: &Tree) -> (u32, u32) {
    let side = |length: f32| length.round().max(1.0) as u32;
    (side(tree.size().width()), side(tree.size().height()))
}

pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let resolvers = Resolvers::default();
    parse(bytes, resolvers.font).as_ref().map(natural)
}

pub fn decode(bytes: &[u8], target: impl Fn((u32, u32)) -> (u32, u32)) -> Option<Decoded> {
    let tree = parse(bytes, &Fonts::default())?;
    let natural = natural(&tree);
    let (width, height) = target(natural);
    let mut pixels = Pixmap::new(width, height)?;
    let scale = Transform::from_scale(width as f32 / tree.size().width(), height as f32 / tree.size().height());
    resvg::render(&tree, scale, &mut pixels.as_mut());
    Some(Decoded { width, height, pixels: pixels.take(), natural, vector: true })
}

#[cfg(test)]
mod tests {
    use super::{Decoded, decode, dimensions};

    fn svg(inner: &str) -> Vec<u8> {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20">{inner}</svg>"#).into_bytes()
    }

    fn at(image: &Decoded, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * image.width + x) * 4) as usize;
        image.pixels[start..start + 4].try_into().unwrap()
    }

    fn inked(image: &Decoded) -> usize {
        image.pixels.chunks_exact(4).filter(|pixel| pixel[3] > 0).count()
    }

    #[test]
    fn a_drawing_is_painted_at_the_asked_size_with_sharp_edges() {
        let half = svg(r##"<path fill="#ff0000" d="M0 0h20v20H0z"/>"##);
        assert_eq!(dimensions(&half), Some((40, 20)));
        let image = decode(&half, |natural| (natural.0 * 10, natural.1 * 10)).unwrap();
        assert_eq!((image.width, image.height, image.natural), (400, 200, (40, 20)));
        assert_eq!((at(&image, 199, 100), at(&image, 200, 100)), ([255, 0, 0, 255], [0; 4]), "край фигуры чёткий, фон прозрачный");
    }

    #[test]
    fn text_is_drawn_in_any_script_and_with_an_unknown_font() {
        for (family, text) in [("Arial", "Text"), ("Нет такого шрифта", "Схема"), ("monospace", "код"), ("serif", "Ω≈ç")] {
            let image = decode(&svg(&format!(r#"<text x="2" y="14" font-family="{family}" font-size="10">{text}</text>"#)), |_| (400, 200)).unwrap();
            assert!(inked(&image) > 300, "{family}: {text} не нарисован, {}", inked(&image));
        }
    }

    #[test]
    fn files_next_to_the_drawing_are_never_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("secret.png");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255])).save(&file).unwrap();
        let image = decode(&svg(&format!(r#"<image href="{}" width="40" height="20"/>"#, file.display())), |natural| natural).unwrap();
        assert_eq!(inked(&image), 0);
    }

    #[test]
    fn anything_but_a_drawing_is_refused() {
        for bytes in [&b""[..], b"<svg", b"<!DOCTYPE html><html><body></body></html>", b"text", b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"0\" height=\"0\"/>", &[0, 159, 146, 150]] {
            assert!(decode(bytes, |natural| natural).is_none() && dimensions(bytes).is_none(), "{:?}", String::from_utf8_lossy(bytes));
        }
    }

    #[test]
    fn entities_that_refer_to_each_other_do_not_hang() {
        let bomb: String = (1..12).map(|i| format!(r#"<!ENTITY a{i} "{}">"#, format!("&a{};", i - 1).repeat(10))).collect();
        let source = format!(r#"<!DOCTYPE svg [<!ENTITY a0 "aaaaaaaaaa">{bomb}]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><text>&a11;</text></svg>"#);
        let started = std::time::Instant::now();
        let _ = decode(source.as_bytes(), |natural| natural);
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    }
}
