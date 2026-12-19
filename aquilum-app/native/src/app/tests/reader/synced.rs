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
    crate::disk::wait();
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
