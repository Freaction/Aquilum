use std::path::{Path, PathBuf};

use masonry::app::RenderRoot;
use masonry::kurbo::Point;

use super::App;
use crate::images::{MediaKind, kind};
use crate::ui::editor::{TextEditor, media_line};
use crate::vault_files::{self, Source};

fn natural_width(source: &Source<'_>) -> Option<f64> {
    let (width, _) = match source {
        Source::Path(path) => image::image_dimensions(path).ok()?,
        Source::Bytes(bytes, _) => crate::images::dimensions(bytes)?,
    };
    Some(f64::from(width))
}

impl App {
    fn paste_formatted(&self, root: &mut RenderRoot) -> bool {
        let Some(ids) = self.note_ids.as_ref().filter(|ids| root.focused_widget() == Some(ids.body.id())) else { return false };
        if !self.workspace.core.settings.get_config().editor.paste_formatting {
            return false;
        }
        let Some(markdown) = crate::clipboard::html().and_then(|html| aquilum_core::markdown::html::to_markdown(&html)) else { return false };
        ids.body.edit(root, |mut editor| TextEditor::paste_markdown(&mut editor, &markdown)).unwrap_or(false)
    }

    pub fn paste(&mut self, root: &mut RenderRoot, plain: bool) -> bool {
        if !plain && self.paste_formatted(root) {
            return true;
        }
        let text = crate::clipboard::text();
        if text.as_deref().is_none_or(clipboard_image_uri) && crate::clipboard::png().is_some_and(|png| self.paste_image(root, &png)) {
            return true;
        }
        let Some(text) = text else { return false };
        root.handle_text_event(masonry::core::TextEvent::ClipboardPaste(text));
        true
    }

    pub(in crate::app) fn paste_image(&mut self, root: &mut RenderRoot, png: &[u8]) -> bool {
        if self.note_ids.as_ref().is_none_or(|ids| root.focused_widget() != Some(ids.body.id())) {
            return false;
        }
        self.insert_media(root, &[Source::Bytes(png, "image.png")], None)
    }

    /// «Поделиться» из другого приложения: пока Java копирует файлы, а здесь в фоне подтягивается заголовок присланной
    /// ссылки (тот же `page_title`, что при вставке ссылки), видна заставка ожидания; потом — новая заметка (`save_shared`).
    #[cfg(any(target_os = "android", test))]
    pub fn receive_shared(&mut self, root: &mut RenderRoot, title: Option<String>, text: String, files: Vec<PathBuf>) {
        self.sharing(root, true);
        self.pick(move || {
            let url = Some(text.trim().to_owned()).filter(|text| crate::ui::editor::is_bare_url(text));
            let title = title.or_else(|| url.as_deref().map(aquilum_core::link_title::fetch::page_title));
            let text = match (url, &title) {
                (Some(url), Some(title)) => format!("[{}]({url})", aquilum_core::markdown::escape::label(title)),
                _ => text,
            };
            Some(super::book::Picked::Shared(title, text, files))
        });
    }

    /// Заставка «Сохраняем присланное» — от начала копирования в Java до новой заметки.
    #[cfg(any(target_os = "android", test))]
    pub fn sharing(&mut self, root: &mut RenderRoot, busy: bool) {
        let shown = busy.then(|| crate::ui::progress::Task {
            icon: crate::ui::icons::INBOX,
            title: crate::i18n::t("share.title"),
            detail: crate::i18n::t("share.copying"),
            percent: None,
            note: String::new(),
            hint: String::new(),
        });
        super::update::splash(root, &mut self.update.sharing, shown);
    }

    /// Новая заметка из присланного: текст, затем файлы — как при перетаскивании. Файлы — временные копии из кэша, после
    /// переноса в базу их нет. Название — от присылающего или заголовок ссылки, иначе «Без названия N»: имена файлов
    /// с телефона (`IMG_…`, `-5220037169651589826_121`) в заголовке выглядят мусором. Пустое не создаёт заметку.
    #[cfg(any(target_os = "android", test))]
    pub(in crate::app) fn save_shared(&mut self, root: &mut RenderRoot, title: Option<&str>, text: &str, files: &[PathBuf]) -> bool {
        self.sharing(root, false);
        let sources: Vec<Source<'_>> = files.iter().map(|file| Source::Path(file)).collect();
        let parts: Vec<String> = Some(text.trim().to_owned()).filter(|text| !text.is_empty()).into_iter().chain(self.attachments(&sources, None, self.tree.root().map(|root| vault_files::notes_dir(&self.workspace.core, root)).as_deref())).collect();
        for file in files {
            let _ = std::fs::remove_file(file);
        }
        let text = format!("{}\n", parts.join("\n\n"));
        !parts.is_empty() && self.create_note_titled(root, title, |_| text.clone())
    }

    pub fn drop_files(&mut self, root: &mut RenderRoot, paths: &[PathBuf], at: Option<Point>) {
        let media: Vec<Source<'_>> = paths.iter().filter(|p| kind(&p.to_string_lossy()).is_some()).map(|p| Source::Path(p)).collect();
        self.insert_media(root, &media, at);
    }

    pub(in crate::app) fn insert_media(&mut self, root: &mut RenderRoot, sources: &[Source<'_>], at: Option<Point>) -> bool {
        let Some(ids) = &self.note_ids else { return false };
        let Some(body) = root.get_widget(ids.body.id()) else { return false };
        let lines = self.attachments(sources, Some(body.ctx().bounding_box().width()), self.note_folder());
        !lines.is_empty() && ids.body.edit(root, |mut editor| TextEditor::insert_media(&mut editor, &lines, at)).unwrap_or(false)
    }

    /// Файлы — в папку вложений базы, в заметку — строки: картинки и видео встраиваются (не шире колонки, если она известна), остальное — ссылкой.
    pub(in crate::app) fn note_folder(&self) -> Option<&Path> {
        self.tabs.active().path().and_then(Path::parent)
    }

    fn attachments(&self, sources: &[Source<'_>], column: Option<f64>, beside: Option<&Path>) -> Vec<String> {
        let Some(workspace) = self.tree.root() else { return Vec::new() };
        sources
            .iter()
            .filter_map(|source| {
                let media = match source {
                    Source::Path(path) => kind(&path.to_string_lossy()),
                    Source::Bytes(_, name) => kind(name),
                };
                let (name, ext) = match media {
                    Some(MediaKind::Video) => ("video", "mp4"),
                    Some(_) => ("image", "png"),
                    None => ("file", "bin"),
                };
                let relative = vault_files::import(&self.workspace.core, workspace, beside, *source, name, ext).ok()?;
                let width = match media {
                    Some(MediaKind::Video) => column,
                    Some(_) => column.and_then(|column| natural_width(source).map(|w| w.min(column))),
                    None => return Some(format!("[[{relative}]]")),
                };
                Some(media_line(&relative, width))
            })
            .collect()
    }
}

fn clipboard_image_uri(text: &str) -> bool {
    let text = text.trim();
    text.is_empty() || text.starts_with("content:")
}
