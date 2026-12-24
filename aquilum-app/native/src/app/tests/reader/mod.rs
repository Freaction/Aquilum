use super::*;
use crate::reader::tests::sample_fb2;

mod pages;
mod formats;
mod full_screen;
mod loose;
mod media;
mod vector;
mod moves;
mod pdf;
mod quotes;
mod shots;
mod steps;
mod synced;
mod tab;

impl Harness {
    pub(super) fn reader(&self) -> bool {
        self.app.reader.is_some()
    }
}

fn reading<R>(h: &Harness, read: impl FnOnce(&crate::ui::reader::ReaderView) -> R) -> R {
    let view = h.app.reader.as_ref().expect("читалка не открылась").view;
    read(view.get(&h.root).expect("виджет читалки").inner())
}

fn spot(h: &Harness, x: f64, y: f64) -> (f64, f64) {
    let view = h.app.reader.as_ref().expect("читалка не открылась").view;
    let rect = h.root.get_widget(view.id()).unwrap().ctx().bounding_box();
    (rect.x0 + rect.width() * x, rect.y0 + rect.height() * y)
}

fn close_book(h: &mut Harness) {
    assert!(h.app.tabs.active().book().is_some(), "активна не вкладка книги");
    h.app.close_active_tab(&mut h.root);
    let _ = h.root.redraw();
    h.deliver();
}

fn book_note(h: &Harness, tail: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    std::fs::create_dir_all(h.vault.path().join("Files")).unwrap();
    let file = h.vault.path().join("Files").join("книга.fb2");
    std::fs::write(&file, sample_fb2()).unwrap();
    let page = h.write_note("📖 Книга.md", &format!("---\nПуть к файлу: Files/книга.fb2\npages:\n---\n{tail}"));
    (file, page)
}

fn open_book(h: &mut Harness, file: &std::path::Path, page: Option<&std::path::Path>) {
    let opening = crate::app::reader::Opening { file: file.to_path_buf(), page: page.map(std::path::Path::to_path_buf), quote: None };
    h.app.open_reader(&mut h.root, opening);
    h.deliver();
    let _ = h.root.redraw();
    h.deliver();
}

fn turn_pages(h: &mut Harness, count: usize) {
    for _ in 0..count {
        h.key(Key::Named(NamedKey::ArrowRight), Modifiers::empty());
        let _ = h.root.redraw();
        h.deliver();
    }
    settle_position(h);
}

fn saved_place(h: &Harness, file: &std::path::Path) -> Option<String> {
    crate::disk::wait();
    h.app.workspace.core.last_position(h.vault.path(), &aquilum_core::progress::key(file).unwrap()).and_then(|(_, place)| place)
}

fn settle_position(h: &mut Harness) {
    h.app.tick(&mut h.root, std::time::Instant::now() + crate::app::note_page::view::VIEW_SAVE_DELAY);
}

fn reader_close_top(h: &Harness) -> f64 {
    let more = h.app.reader.as_ref().expect("читалка не открылась").bar.more;
    h.root.get_widget(more.unwrap()).unwrap().ctx().bounding_box().y0
}

#[test]
fn the_reader_bar_stays_below_the_status_bar() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    h.app.fit_window(&mut h.root, h.app.window, masonry::kurbo::Insets::new(0.0, 40.0, 0.0, 30.0));
    open_book(&mut h, &file, Some(&page));
    assert!(reader_close_top(&h) >= 40.0, "кнопки читалки под строкой состояния: верх {}", reader_close_top(&h));
    h.app.fit_window(&mut h.root, h.app.window, masonry::kurbo::Insets::new(0.0, 80.0, 0.0, 0.0));
    let _ = h.root.redraw();
    assert!(reader_close_top(&h) >= 80.0, "смена безопасной зоны не сдвинула шапку: верх {}", reader_close_top(&h));
}
