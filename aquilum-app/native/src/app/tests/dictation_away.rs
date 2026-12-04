use super::*;
use crate::dictation::Phase;
use crate::ui::editor::TextEditor;
use aquilum_core::speech::Update;

fn start(h: &mut Harness, note: std::path::PathBuf) {
    h.open(note);
    let body = h.app.note_ids.as_ref().unwrap().body;
    body.edit(&mut h.root, |mut editor| {
        let end = editor.widget.rope().byte_len();
        TextEditor::select_byte_range(&mut editor, end, end);
    });
    h.app.dictate_here(&mut h.root);
}

fn say(h: &mut Harness, phrase: &str) {
    h.app.dictation.hear(Phase::Listening, vec![(None, Update::Final(phrase.to_owned()))]);
    h.app.on_dictation(&mut h.root);
}

fn stop(h: &mut Harness) {
    h.app.dictation.hear(Phase::Off, Vec::new());
    h.app.on_core_events(&mut h.root);
}

#[test]
fn dictation_keeps_writing_into_its_note_while_another_is_open() {
    let mut h = Harness::new();
    let (a, b) = (h.vault.path().join("a.md"), h.write_note("b.md", "другая"));
    start(&mut h, a.clone());
    say(&mut h, "Первая.");
    assert_eq!(h.body_text(), "текст Первая.");

    h.open(b);
    assert!(h.app.spoken.active(), "переход на другую заметку остановил диктовку");
    say(&mut h, "Вторая.");
    assert_eq!(h.body_text(), "другая");
    if aquilum_core::speech::supported() {
        let slot = h.app.note_ids.as_ref().unwrap().dictation.id();
        let shown = support::texts(h.root.get_widget(slot).unwrap());
        assert!(shown.iter().any(|text| text == "Пишу в «a»"), "{shown:?}");
    }
    h.app.persist();
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "текст Первая. Вторая.");

    h.open(a.clone());
    say(&mut h, "Третья.");
    assert_eq!(h.body_text(), "текст Первая. Вторая. Третья.");
    stop(&mut h);
    h.app.persist();
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "текст Первая. Вторая. Третья.");
}

#[test]
fn a_note_renamed_during_dictation_keeps_receiving_it() {
    let mut h = Harness::new();
    let (a, b) = (h.vault.path().join("a.md"), h.write_note("b.md", "другая"));
    start(&mut h, a.clone());
    let call = h.vault.path().join("Созвон.md");
    h.app.rename_file(&mut h.root, a, call.clone());
    crate::disk::wait();
    say(&mut h, "Первая.");
    h.open(b);
    say(&mut h, "Вторая.");

    let renamed = h.vault.path().join("Звонок.md");
    h.app.rename_file(&mut h.root, call, renamed.clone());
    crate::disk::wait();
    say(&mut h, "Третья.");
    stop(&mut h);
    assert_eq!(std::fs::read_to_string(&renamed).unwrap(), "текст Первая. Вторая. Третья.");
}

#[test]
fn a_downloaded_update_waits_for_the_end_of_dictation() {
    let mut h = Harness::new();
    let a = h.vault.path().join("a.md");
    start(&mut h, a);
    h.app.updater.downloaded("99.0.0");
    h.app.on_core_events(&mut h.root);
    assert!(h.app.update.splash.is_none(), "заставка установки закрыла окно посреди диктовки");
    stop(&mut h);
    assert!(h.app.update.splash.is_some(), "после «Стопа» обновление не пошло");
}

#[test]
fn a_deleted_dictation_note_is_written_again_without_conflict_copies() {
    let mut h = Harness::new();
    let (a, b) = (h.vault.path().join("a.md"), h.write_note("b.md", "другая"));
    start(&mut h, a.clone());
    say(&mut h, "Первая.");
    h.app.persist();
    std::fs::remove_file(&a).unwrap();
    h.app.close_missing_tabs(&mut h.root, std::slice::from_ref(&a));
    say(&mut h, "Вторая.");
    h.app.persist();
    h.open(b);
    std::fs::remove_file(&a).unwrap();
    say(&mut h, "Третья.");
    h.app.persist();
    say(&mut h, "Четвёртая.");
    stop(&mut h);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "текст Первая. Вторая. Третья. Четвёртая.");
    let mut notes: Vec<String> = std::fs::read_dir(h.vault.path()).unwrap().filter_map(|entry| entry.ok()?.file_name().into_string().ok()).filter(|name| name.ends_with(".md")).collect();
    notes.sort();
    assert_eq!(notes, ["a.md", "b.md"], "конфликтные копии вместо заметки");
}

#[test]
fn the_window_title_shows_that_dictation_is_running() {
    let mut h = Harness::new();
    let a = h.vault.path().join("a.md");
    start(&mut h, a);
    assert!(h.app.title().starts_with("● Диктовка · a"), "{}", h.app.title());
    stop(&mut h);
    assert_eq!(h.app.title(), "a — Aquilum");
}

#[test]
fn renaming_the_folder_of_a_background_dictation_note_moves_the_writing_with_it() {
    let mut h = Harness::new();
    let (folder, b) = (h.vault.path().join("Встречи"), h.write_note("b.md", "другая"));
    std::fs::create_dir(&folder).unwrap();
    let call = folder.join("c.md");
    std::fs::write(&call, "текст").unwrap();
    start(&mut h, call);
    say(&mut h, "Первая.");
    h.open(b);
    let renamed = h.vault.path().join("Созвоны");
    h.app.rename_file(&mut h.root, folder.clone(), renamed.clone());
    crate::disk::wait();
    say(&mut h, "Вторая.");
    stop(&mut h);
    assert!(!folder.exists(), "старая папка создана заново");
    assert_eq!(std::fs::read_to_string(renamed.join("c.md")).unwrap(), "текст Первая. Вторая.");
}

#[test]
fn a_note_renamed_on_pause_still_receives_the_resumed_dictation() {
    let mut h = Harness::new();
    let (a, b) = (h.vault.path().join("a.md"), h.write_note("b.md", "другая"));
    start(&mut h, a.clone());
    h.app.dictation.hear(Phase::Paused, Vec::new());
    h.app.on_dictation(&mut h.root);
    h.open(b);
    h.open(a.clone());
    let call = h.vault.path().join("Созвон.md");
    h.app.rename_file(&mut h.root, a, call.clone());
    crate::disk::wait();
    say(&mut h, "После паузы.");
    assert_eq!(h.body_text(), "текст После паузы.");
    stop(&mut h);
    assert_eq!(std::fs::read_to_string(&call).unwrap(), "текст После паузы.");
}

#[test]
fn an_outside_edit_of_the_background_note_is_kept_and_dictation_continues_after_it() {
    let mut h = Harness::new();
    let (a, b) = (h.vault.path().join("a.md"), h.write_note("b.md", "другая"));
    start(&mut h, a.clone());
    h.open(b);
    say(&mut h, "Первая.");
    h.app.persist();
    std::fs::write(&a, "текст Первая.\nснаружи").unwrap();
    h.app.reload_away(std::slice::from_ref(&a), false);
    say(&mut h, "Вторая.");
    stop(&mut h);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "текст Первая.\nснаружи Вторая.");
}

#[test]
fn closing_the_window_does_not_rewrite_the_note_on_screen() {
    let mut h = Harness::new();
    let (a, b) = (h.vault.path().join("a.md"), h.write_note("b.md", "другая"));
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    std::fs::File::options().write(true).open(&b).unwrap().set_modified(old).unwrap();
    start(&mut h, a.clone());
    h.open(b.clone());
    say(&mut h, "Первая.");
    h.app.finish_dictation(&mut h.root);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "текст Первая.");
    assert_eq!(std::fs::metadata(&b).unwrap().modified().unwrap(), old, "посторонняя заметка перезаписана");
}

#[test]
fn a_deleted_folder_comes_back_with_the_dictation_note() {
    let mut h = Harness::new();
    let (folder, b) = (h.vault.path().join("Встречи"), h.write_note("b.md", "другая"));
    std::fs::create_dir(&folder).unwrap();
    let call = folder.join("c.md");
    std::fs::write(&call, "текст").unwrap();
    start(&mut h, call.clone());
    h.open(b);
    std::fs::remove_dir_all(&folder).unwrap();
    say(&mut h, "Первая.");
    stop(&mut h);
    assert_eq!(std::fs::read_to_string(&call).unwrap(), "текст Первая.");
}

#[test]
fn an_empty_quick_note_left_during_dictation_stays_when_dictation_stops() {
    let mut h = Harness::new();
    let a = h.vault.path().join("a.md");
    h.open(a.clone());
    let silent = h.quick_note(false).unwrap();
    start(&mut h, silent.clone());
    h.open(a.clone());
    for _ in 0..10 {
        h.step();
    }
    assert!(silent.exists(), "заметку с идущей диктовкой удалили");
    stop(&mut h);
    for _ in 0..10 {
        h.step();
    }
    assert!(silent.exists(), "пустую быструю заметку удалили после диктовки");

    let spoken = h.quick_note(false).unwrap();
    start(&mut h, spoken.clone());
    h.open(a);
    say(&mut h, "Купить хлеб.");
    stop(&mut h);
    for _ in 0..10 {
        h.step();
    }
    assert_eq!(std::fs::read_to_string(&spoken).unwrap(), "Купить хлеб.");
}

#[test]
fn quick_dictation_during_dictation_returns_to_its_note_instead_of_a_new_one() {
    let mut h = Harness::new();
    let (a, b) = (h.vault.path().join("a.md"), h.write_note("b.md", "другая"));
    start(&mut h, a.clone());
    h.open(b);
    h.quick_note(true);
    assert!(h.app.note.as_ref().is_some_and(|note| note.is(&a)), "открыта не заметка с диктовкой");
    assert!(h.app.spoken.active(), "диктовка прервалась");
    assert!(!h.vault.path().join("Без названия.md").exists(), "создана лишняя заметка");
}
