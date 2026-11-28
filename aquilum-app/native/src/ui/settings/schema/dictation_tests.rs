use super::*;

fn state(installed: Option<Tier>) -> DictationState {
    let microphone = Microphone { id: "wasapi:usb".to_owned(), name: "USB".to_owned() };
    DictationState { english: false, installed, progress: Progress::Idle, disk: 283_157_379, microphones: vec![microphone] }
}

fn actions(row: &Row) -> Vec<Action> {
    match &row.control {
        Control::Buttons(buttons) => buttons.iter().map(|button| button.action.clone()).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn an_unsupported_platform_gets_a_single_explanation() {
    let blocks = dictation(&AppConfig::default(), &Context::new(1.0));
    assert_eq!(blocks[0].rows.len(), 1);
    assert_eq!(blocks[0].rows[0].description.as_deref(), Some(t("settings.dictation.unsupported").as_str()));
}

#[test]
fn files_are_downloaded_first_and_removed_once_present() {
    let config = AppConfig::default();
    let mut ctx = Context::new(1.0);
    ctx.dictation = Some(state(None));
    let rows = dictation(&config, &ctx).remove(0).rows;
    assert_eq!(rows.len(), 5);
    assert_eq!(actions(&rows[1]), [Action::DictationDownload]);
    ctx.dictation = Some(state(Some(Tier::Accurate)));
    assert_eq!(actions(&dictation(&config, &ctx).remove(0).rows[1]), [Action::DictationRemove]);
    ctx.dictation = Some(state(Some(Tier::Light)));
    assert_eq!(actions(&dictation(&config, &ctx).remove(0).rows[1]), [Action::DictationDownload, Action::DictationRemove]);
}

#[test]
fn english_offers_the_same_two_tiers() {
    let mut ctx = Context::new(1.0);
    ctx.dictation = Some(DictationState { english: true, ..state(Some(Tier::Light)) });
    let rows = dictation(&AppConfig::default(), &ctx).remove(0).rows;
    assert!(matches!(rows[0].control, Control::Segmented { selected: 1, .. }));
    assert_eq!(actions(&rows[1]), [Action::DictationDownload, Action::DictationRemove]);
}

#[test]
fn the_microphone_list_starts_with_the_system_default_and_keeps_the_saved_choice() {
    let mut config = AppConfig::default();
    let mut ctx = Context::new(1.0);
    ctx.dictation = Some(state(None));
    config.dictation.microphone = "wasapi:usb".to_owned();
    let rows = dictation(&config, &ctx).remove(0).rows;
    assert!(matches!(rows[2].control, Control::Dropdown { selected: 0, .. }), "источник — выпадающий список");
    let Control::Dropdown { options, selected } = &rows[3].control else { panic!("не выпадающий список") };
    assert_eq!(options, &[t("settings.dictation.systemDefault"), "USB".to_owned()]);
    assert_eq!(*selected, 1);
}

#[test]
fn downloading_shows_progress_and_only_offers_cancellation() {
    let mut ctx = Context::new(1.0);
    let mut downloading = state(None);
    downloading.progress = Progress::Running { done: 25_000_000, total: 100_000_000 };
    ctx.dictation = Some(downloading);
    let rows = dictation(&AppConfig::default(), &ctx).remove(0).rows;
    assert!(rows[1].description.as_deref().unwrap().contains("25%"));
    assert_eq!(actions(&rows[1]), [Action::DictationCancel]);
}
