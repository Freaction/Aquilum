use super::*;

fn shown(h: &Harness) -> String {
    reading(h, |view| view.position()).unwrap().1
}

#[test]
fn the_book_opens_where_another_device_left_it() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page));
    turn_pages(&mut h, 5);
    let there = shown(&h);
    turn_pages(&mut h, 40);
    close_book(&mut h);
    let progress = h.vault.path().join(aquilum_core::history::AQUILUM_FOLDER).join(aquilum_core::progress::PROGRESS_FOLDER);
    let mark = serde_json::json!({ aquilum_core::progress::key(&file).unwrap(): { "at": 0.1, "saved": crate::dates::now_ms() + 60_000, "place": there } });
    std::fs::write(progress.join("other.json"), mark.to_string()).unwrap();
    open_book(&mut h, &file, Some(&page));
    assert_eq!(shown(&h), there, "место с другого устройства новее своего");
}

#[test]
fn a_book_without_a_note_remembers_its_place() {
    let mut h = Harness::new();
    let (file, _) = book_note(&h, "");
    open_book(&mut h, &file, None);
    turn_pages(&mut h, 7);
    let here = shown(&h);
    close_book(&mut h);
    open_book(&mut h, &file, None);
    assert_eq!(shown(&h), here);
}

#[test]
fn a_place_left_in_the_note_by_an_older_version_is_read_once_and_then_leaves_the_note() {
    let mut h = Harness::new();
    let (file, page) = book_note(&h, "");
    open_book(&mut h, &file, Some(&page));
    turn_pages(&mut h, 6);
    let there = shown(&h);
    close_book(&mut h);
    std::fs::remove_dir_all(h.vault.path().join(aquilum_core::history::AQUILUM_FOLDER).join(aquilum_core::progress::PROGRESS_FOLDER)).unwrap();
    let text = std::fs::read_to_string(&page).unwrap().replacen("pages:", &format!("reader_position: {there}\npages:"), 1);
    std::fs::write(&page, text).unwrap();
    open_book(&mut h, &file, Some(&page));
    assert_eq!(shown(&h), there, "место, сохранённое прежней версией, потерялось бы");
    turn_pages(&mut h, 1);
    let moved = shown(&h);
    close_book(&mut h);
    assert!(!std::fs::read_to_string(&page).unwrap().contains("reader_position"), "старое поле осталось бы в заметке");
    assert_eq!(saved_place(&h, &file), Some(moved));
}
