use super::*;

const VIDEO: &str = "видео/1.02 этап 1.mp4";

fn last_position(root: &Path, video: &str) -> Option<f64> {
    newest(root, video).map(|mark| mark.at)
}

fn device_file(root: &Path, name: &str, json: &str) {
    fs::create_dir_all(folder(root)).unwrap();
    fs::write(folder(root).join(name), json).unwrap();
}

#[test]
fn the_newest_mark_of_any_device_wins_and_broken_ones_are_skipped() {
    let vault = tempfile::tempdir().unwrap();
    let root = vault.path();
    device_file(root, "aaaa1111.json", r#"{"видео/1.02 этап 1.mp4": {"at": 812.7, "saved": 2000}}"#);
    device_file(root, "bbbb2222.json", r#"{"видео/1.02 этап 1.mp4": {"at": 95.0, "saved": 1000}, "другое.mp4": {"at": 5.0, "saved": 9000}}"#);
    device_file(root, "cccc3333.json", "{обрыв");
    device_file(root, "dddd4444.json.tmp", r#"{"видео/1.02 этап 1.mp4": {"at": 1.0, "saved": 9999}}"#);
    device_file(root, "eeee5555.json", r#"{"видео/1.02 этап 1.mp4": {"at": -3.0, "saved": 9999}}"#);
    assert_eq!(last_position(root, VIDEO), Some(812.7));
    assert_eq!(last_position(root, "нет.mp4"), None);
    assert_eq!(last_position(tempfile::tempdir().unwrap().path(), VIDEO), None, "папки ещё нет");
}

#[test]
fn a_tie_is_settled_the_same_way_on_every_device() {
    let vault = tempfile::tempdir().unwrap();
    let root = vault.path();
    device_file(root, "aaaa1111.json", r#"{"видео/1.02 этап 1.mp4": {"at": 900.0, "saved": 2000}}"#);
    device_file(root, "bbbb2222.json", r#"{"видео/1.02 этап 1.mp4": {"at": 300.0, "saved": 2000}}"#);
    assert_eq!(last_position(root, VIDEO), Some(900.0));
}

#[test]
fn remembering_keeps_the_rest_and_outranks_a_clock_that_runs_ahead() {
    let vault = tempfile::tempdir().unwrap();
    let root = vault.path();
    device_file(root, "ahead.json", r#"{"видео/1.02 этап 1.mp4": {"at": 812.7, "saved": 5000}}"#);
    remember(root, "mine", "другое.mp4", 30.0, 1000).unwrap();
    remember(root, "mine", VIDEO, 900.0, 1000).unwrap();
    assert_eq!(last_position(root, VIDEO), Some(900.0), "записанное после прочитанного новее, даже если часы отстают");
    assert_eq!(last_position(root, "другое.mp4"), Some(30.0));
    let own = read(&folder(root).join("mine.json")).unwrap();
    assert_eq!(own.len(), 2);
    assert_eq!(own[VIDEO], Mark { at: 900.0, saved: 5001 });
    assert_eq!(read(&folder(root).join("ahead.json")).unwrap()[VIDEO].at, 812.7, "чужой файл не трогается");
}

#[test]
fn a_broken_own_file_starts_over_and_an_unreadable_one_stops_the_write() {
    let vault = tempfile::tempdir().unwrap();
    let root = vault.path();
    device_file(root, "mine.json", "{обрыв");
    remember(root, "mine", VIDEO, 10.0, 1000).unwrap();
    assert_eq!(last_position(root, VIDEO), Some(10.0));
    fs::create_dir_all(folder(root).join("locked.json")).unwrap();
    assert!(read(&folder(root).join("locked.json")).is_err(), "файл не прочитался — записи об остальных видео не затираются");
}

#[test]
fn an_impossible_position_is_not_written() {
    let vault = tempfile::tempdir().unwrap();
    let root = vault.path();
    remember(root, "mine", VIDEO, 12.0, 1000).unwrap();
    for wrong in [f64::NAN, f64::INFINITY, -1.0] {
        remember(root, "mine", VIDEO, wrong, 2000).unwrap();
    }
    assert_eq!(last_position(root, VIDEO), Some(12.0));
}

#[test]
fn the_key_ignores_case_and_unicode_form_and_skips_videos_outside_the_vault() {
    let root = Path::new("/vault");
    let composed = key(root, &root.join("Видео").join("Урок й.MP4"));
    assert_eq!(composed.as_deref(), Some("видео/урок й.mp4"));
    assert_eq!(key(root, &root.join("Видео").join("Урок и\u{306}.mp4")), composed);
    assert_eq!(key(root, Path::new("/elsewhere/Урок.mp4")), None);
}
