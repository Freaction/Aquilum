use super::*;
use aquilum_core::ui_state::models::SaveReaderStateInput;

fn noted(page: &std::path::Path, field: &str) -> String {
    std::fs::read_to_string(page).unwrap().lines().find_map(|line| line.strip_prefix(field).map(str::to_owned)).unwrap()
}

fn shown(h: &Harness) -> String {
    let Some(Popup::Reader(state)) = &h.app.popup else { panic!("читалка не открылась") };
    h.root.get_widget(state.layer).and_then(|w| w.downcast::<crate::ui::reader::ReaderView>().and_then(|v| v.inner().position())).unwrap().1
}

#[test]
fn the_book_widget_opens_where_the_synced_note_says() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page), "Книга");
    turn_pages(&mut h, 5);
    h.escape();
    let here = noted(&page, "reader_position: ");
    open_book(&mut h, &file, Some(&page), "Книга");
    turn_pages(&mut h, 40);
    h.escape();
    let elsewhere = noted(&page, "reader_position: ");
    let current = noted(&page, "pages: ").split('/').next().unwrap().parse().unwrap();
    let ui = &h.app.workspace.core.ui_state;
    let workspace = ui.resolve_workspace(&h.app.tree.root().unwrap().to_string_lossy(), 1).unwrap();
    let stale = SaveReaderStateInput { workspace_id: workspace, book_file: "Files/книга.fb2".into(), current, cfi: Some(here), now_ms: crate::dates::now_ms() + 1000 };
    ui.save_reader_state(&stale).unwrap();
    open_book(&mut h, &file, Some(&page), "Книга");
    assert_eq!(shown(&h), elsewhere, "место из заметки, пришедшее с другого устройства, важнее своего");
}
