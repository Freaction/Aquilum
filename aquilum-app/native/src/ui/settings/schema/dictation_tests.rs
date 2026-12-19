use super::*;

fn state(installed: Option<Tier>) -> DictationState {
    let inputs = vec![AudioDevice { id: "wasapi:usb".to_owned(), name: "USB".to_owned() }];
    let outputs = vec![AudioDevice { id: "wasapi:speakers".to_owned(), name: "Динамики".to_owned() }, AudioDevice { id: "wasapi:bt".to_owned(), name: "Наушники".to_owned() }];
    DictationState { installed, progress: Progress::Idle, disk: 283_157_379, missing: 298_000_000, devices: AudioDevices { inputs, outputs } }
}

fn actions(row: &Row) -> Vec<Action> {
    match &row.control {
        Control::Buttons(buttons) => buttons.iter().map(|button| button.action.clone()).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn an_unsupported_platform_gets_a_single_explanation() {
    let _lock = crate::i18n::locked("ru");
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
    assert_eq!(rows.len(), 5 + usize::from(Source::PICKS_OUTPUT));
    assert_eq!(actions(&rows[1]), [Action::DictationDownload]);
    ctx.dictation = Some(state(Some(Tier::Accurate)));
    assert_eq!(actions(&dictation(&config, &ctx).remove(0).rows[1]), [Action::DictationRemove]);
    ctx.dictation = Some(state(Some(Tier::Light)));
    assert_eq!(actions(&dictation(&config, &ctx).remove(0).rows[1]), [Action::DictationDownload, Action::DictationRemove]);
}

#[test]
fn the_microphone_list_starts_with_the_system_default_and_keeps_the_saved_choice() {
    let _lock = crate::i18n::locked("ru");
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
fn computer_sound_listens_to_every_output_unless_one_is_chosen() {
    let _lock = crate::i18n::locked("ru");
    let mut config = AppConfig::default();
    let mut ctx = Context::new(1.0);
    ctx.dictation = Some(state(None));
    let playback = |config: &AppConfig| dictation(config, &ctx).remove(0).rows.into_iter().find(|row| row.label == t("settings.dictation.playback"));
    if !Source::PICKS_OUTPUT {
        assert!(playback(&config).is_none());
        return;
    }
    let Some(Control::Dropdown { options, selected }) = playback(&config).map(|row| row.control) else { panic!("нет выбора выхода") };
    assert_eq!(options, [t("settings.dictation.allOutputs"), "Динамики".to_owned(), "Наушники".to_owned()]);
    assert_eq!(selected, 0);
    config.dictation.playback = "wasapi:bt".to_owned();
    assert!(matches!(playback(&config).map(|row| row.control), Some(Control::Dropdown { selected: 2, .. })));
}

#[test]
fn the_offer_names_only_the_bytes_still_missing() {
    let _lock = crate::i18n::locked("ru");
    let config = AppConfig::default();
    let mut ctx = Context::new(1.0);
    for (installed, missing) in [(None, 7_289_725), (Some(Tier::Light), 7_289_725), (None, 298_000_000)] {
        ctx.dictation = Some(DictationState { missing, ..state(installed) });
        let text = dictation(&config, &ctx).remove(0).rows[1].description.clone().unwrap();
        assert!(text.contains(&format_size(missing)), "{text}");
    }
    let mut light = AppConfig::default();
    light.dictation.model = Tier::Light.key().to_owned();
    ctx.dictation = Some(DictationState { missing: 0, ..state(Some(Tier::Accurate)) });
    let text = dictation(&light, &ctx).remove(0).rows[1].description.clone().unwrap();
    assert!(!text.contains(&t_with("settings.dictation.toDownload", &[("size", &format_size(0))])), "{text}");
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
