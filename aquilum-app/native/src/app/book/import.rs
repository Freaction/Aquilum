use std::path::{Path, PathBuf};

use masonry::app::RenderRoot;

use super::super::confirm::Confirmed;
use super::super::{App, jobs};
use super::{ATTACHMENTS, BOOK_EXTENSIONS, is_document};
use crate::i18n::t;
use crate::frontmatter::{self, BOOK_COVER, BOOK_FILE, COVER, PAGE_COVER, PAGE_COVER_POSITION, PAGES, READ_PERCENT};
use crate::ui::widgets::TextButton;
use crate::vault_files::{self, Source};

pub(in crate::app) enum Picked {
    Workspace(PathBuf),
    NewVault(Result<PathBuf, String>),
    CloudVault(PathBuf),
    PageCover(PathBuf, PathBuf),
    BookCover(PathBuf, PathBuf),
    Attachment(PathBuf, PathBuf),
    Book(PathBuf, Option<PathBuf>),
    Pdf(PathBuf, crate::native_dialog::Destination),
    Exported(Result<(), String>),
    Unsaved(PathBuf, String),
    Stats(String, aquilum_core::text::cancel::Cancel),
    Dictionaries((Vec<crate::spelling::Listed>, Option<String>), bool),
    #[cfg(any(target_os = "android", test))]
    Shared(Option<String>, String, Vec<PathBuf>),
}

const BYTES_PER_PAGE: u64 = 1024;

pub(in crate::app) fn synthetic_total(bytes: u64) -> u32 {
    u32::try_from(bytes.div_ceil(BYTES_PER_PAGE).max(1)).unwrap_or(u32::MAX)
}

pub(in crate::app) fn synthetic_pages(existing: Option<&str>, bytes: u64) -> String {
    let total = synthetic_total(bytes);
    let current = existing
        .and_then(frontmatter::parse_pages)
        .map_or(0, |(current, known)| ((f64::from(current) / f64::from(known)).clamp(0.0, 1.0) * f64::from(total)).round() as u32);
    format!("{current}/{total}")
}

impl App {
    pub(super) fn book_pressed(&mut self, root: &mut RenderRoot) {
        if self.fields().is_some_and(|fields| fields.text(BOOK_FILE).is_some()) {
            if let Some(path) = self.book_file()
                && let Some(note) = self.note.as_ref().map(|n| n.path.clone())
            {
                self.open_reader(root, super::super::reader::Opening { file: path, page: Some(note), quote: None });
            }
            return;
        }
        self.pick_book(root);
    }

    pub(super) fn book_file(&self) -> Option<PathBuf> {
        vault_files::resolve(self.tree.root(), self.fields()?.text(BOOK_FILE)?)
    }

    pub(super) fn pick_book(&mut self, root: &mut RenderRoot) {
        let Some(note) = self.note.as_ref().map(|n| n.path.clone()) else { return };
        self.set_book_busy(root, true);
        self.pick(move || Some(Picked::Book(note, crate::native_dialog::pick_file("Books", BOOK_EXTENSIONS))));
    }

    pub(in crate::app) fn pick(&self, choose: impl FnOnce() -> Option<Picked> + Send + 'static) {
        let delivery = jobs::delivery(self.picked_tx.clone(), &self.workspace.wake, choose);
        if let Err(error) = aquilum_core::threads::spawn("диалог выбора", delivery) {
            report!("диалог выбора не открыт: {error}");
        }
    }

    fn set_book_busy(&self, root: &mut RenderRoot, busy: bool) {
        if let Some(ids) = self.note_ids.as_ref().map(|n| &n.hero.1) {
            for button in [ids.book_button.map(|b| b.id()), ids.book_menu].into_iter().flatten() {
                root.edit_widget(button, |mut b| TextButton::set_disabled(&mut b.downcast(), busy));
            }
        }
    }

    fn import_book(&mut self, root: &mut RenderRoot, file: &Path) {
        let Some(workspace) = self.tree.root().map(Path::to_path_buf) else { return };
        let bytes = std::fs::metadata(file).map_or(0, |m| m.len());
        let pages = if crate::reader::pdf::is_pdf(file) { String::new() } else { synthetic_pages(None, bytes) };
        match vault_files::import(&self.workspace.core, &workspace, self.note_folder(), Source::Path(file), "book", "epub") {
            Ok(relative) => {
                self.set_fields(root, &[(BOOK_FILE, relative), (PAGES, pages), (READ_PERCENT, "0".into())]);
            }
            Err(error) => report!("книга не загружена: {error:?}"),
        }
    }

    pub(in crate::app) fn pick_image(&self, picked: fn(PathBuf, PathBuf) -> Picked) {
        self.pick_attachment("Images", crate::images::EXTENSIONS.to_vec(), picked);
    }

    pub(in crate::app) fn pick_document(&self) {
        self.pick_attachment("Documents", ATTACHMENTS.iter().copied().filter(|extension| is_document(Path::new(&format!("a.{extension}")))).collect(), Picked::Attachment);
    }

    fn pick_attachment(&self, filter: &'static str, extensions: Vec<&'static str>, picked: fn(PathBuf, PathBuf) -> Picked) {
        let Some(note) = self.note.as_ref().map(|n| n.path.clone()) else { return };
        self.pick(move || Some(picked(note, crate::native_dialog::pick_file(filter, &extensions)?)));
    }

    pub(in crate::app) fn on_picked(&mut self, root: &mut RenderRoot, picked: Picked) -> bool {
        let current = |note: &PathBuf| self.shows(note);
        match picked {
            Picked::Workspace(path) => return self.switch_workspace(root, path).title,
            Picked::NewVault(made) => return self.vault_made(root, made),
            Picked::CloudVault(path) => return self.join_cloud(root, path).title,
            Picked::PageCover(note, file) if current(&note) => {
                if let Some(relative) = self.import_cover(Source::Path(&file)) {
                    self.set_fields(root, &[(COVER, "true".into()), (PAGE_COVER, relative), (PAGE_COVER_POSITION, String::new())]);
                }
            }
            Picked::BookCover(note, file) if current(&note) => {
                if let Some(relative) = self.import_cover(Source::Path(&file)) {
                    self.set_fields(root, &[(BOOK_COVER, relative)]);
                }
            }
            Picked::Attachment(note, file) if current(&note) => {
                self.insert_media(root, &[Source::Path(&file)], None);
            }
            Picked::Book(note, file) => {
                self.set_book_busy(root, false);
                if let Some(file) = file.filter(|_| current(&note)) {
                    self.import_book(root, &file);
                }
            }
            Picked::Pdf(note, dest) if current(&note) => self.write_pdf(root, dest),
            Picked::Exported(written) => self.pdf_written(root, written),
            Picked::Unsaved(file, error) => self.ask(root, Confirmed::SaveAs(file), &t("common.notSaved"), &error, &t("common.close"), &t("pdfExport.retry")),
            Picked::Stats(text, cancel) if !cancel.is_cancelled() => self.show_stats(root, text),
            Picked::Dictionaries(listed, changed) => self.respelled(root, listed, changed),
            #[cfg(any(target_os = "android", test))]
            Picked::Shared(title, text, files) => return self.save_shared(root, title.as_deref(), &text, &files),
            Picked::PageCover(..) | Picked::BookCover(..) | Picked::Attachment(..) | Picked::Pdf(..) | Picked::Stats(..) => {}
        }
        false
    }

    fn import_cover(&self, source: Source<'_>) -> Option<String> {
        let workspace = self.tree.root()?.to_path_buf();
        let fallback = match source {
            Source::Path(_) => "jpg",
            Source::Bytes(..) => "png",
        };
        vault_files::import(&self.workspace.core, &workspace, self.note_folder(), source, "cover", fallback)
            .map_err(|error| report!("обложка не сохранена: {error:?}"))
            .ok()
    }

    pub(super) fn paste_book_cover(&mut self, root: &mut RenderRoot) {
        let Some(bytes) = crate::clipboard::png() else { return };
        if let Some(relative) = self.import_cover(Source::Bytes(&bytes, "image.png")) {
            self.set_fields(root, &[(BOOK_COVER, relative)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::synthetic_pages;

    #[test]
    fn synthetic_pages_keep_the_reading_fraction() {
        assert_eq!(synthetic_pages(None, 0), "0/1");
        assert_eq!(synthetic_pages(None, 10 * 1024), "0/10");
        assert_eq!(synthetic_pages(Some("50/100"), 20 * 1024), "10/20");
        assert_eq!(synthetic_pages(Some("5/0"), 4 * 1024), "0/4");
        assert_eq!(synthetic_pages(Some("200/100"), 4 * 1024), "4/4");
    }
}
