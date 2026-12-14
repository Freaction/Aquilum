use super::*;
use aquilum_core::settings::models::SyncSettings;

#[test]
fn numbers_parse_clamp_step_and_format() {
    let n = Number::new(1.6, 1.2, 2.0, 0.05);
    assert_eq!(n.parse("1,75"), Some(1.75));
    assert_eq!(n.parse("9"), Some(2.0));
    assert_eq!(n.parse(" "), None);
    assert_eq!(n.parse("abc"), None);
    assert_eq!(n.step_from(1.6, 1.0), 1.65);
    assert_eq!(n.step_from(2.0, 1.0), 2.0);
    assert_eq!(format_number(1.65), "1.65");
    assert_eq!(format_number(100.0), "100");
    assert_eq!(format_number(1.5), "1.5");
}

#[test]
fn setters_write_config() {
    let mut config = AppConfig::default();
    let ctx = Context::new(1.0);
    let theme = ui(&config, &ctx).remove(0).rows.remove(1);
    let Some(Setter::Config(set)) = theme.setter else { panic!("тема пишется в настройки") };
    set(&mut config, &Value::Index(2));
    assert_eq!(config.ui.theme, "dark");
    assert!(blocks(Section::Analysis, &config, &ctx).len() == 2);
    config.analysis.enable_bm25f = false;
    assert!(blocks(Section::Analysis, &config, &ctx).len() == 1);
}

#[test]
fn code_blocks_switch_line_numbers_and_wrapping() {
    let mut config = AppConfig::default();
    assert!(config.editor.code_line_numbers && !config.editor.code_wrap, "по умолчанию номера есть, длинные строки прокручиваются");
    for (key, on) in [("settings.editor.codeLineNumbers", true), ("settings.editor.codeWrap", false)] {
        let label = t(key);
        assert_ne!(label, key, "у переключателя нет перевода");
        let row = appearance::editor(&config).into_iter().flat_map(|block| block.rows).find(|row| row.label == label).expect(key);
        assert!(matches!(row.control, Control::Switch(state) if state == on), "{key}");
        assert!(row.description.is_some_and(|hint| !hint.starts_with("settings.")), "{key}: нет пояснения");
        let Some(Setter::Config(set)) = row.setter else { panic!("{key} пишется в настройки") };
        set(&mut config, &Value::Bool(!on));
    }
    assert!(!config.editor.code_line_numbers && config.editor.code_wrap);
    let smart = crate::ui::editor::Smart::from_config(&config);
    assert!(!smart.numbers && smart.wrap, "редактор получает оба переключателя");
    let old: AppConfig = serde_json::from_str(r#"{"editor":{"coloredTags":false}}"#).unwrap();
    assert!(old.editor.code_line_numbers && !old.editor.code_wrap && !old.editor.colored_tags, "прежний файл настроек читается с умолчаниями");
}

#[test]
fn templates_path_and_trash_size() {
    let workspace = Path::new("/kb");
    assert_eq!(templates_path(workspace, ""), workspace.join("Templates"));
    assert_eq!(templates_path(workspace, "Шаблоны/"), workspace.join("Шаблоны"));
    assert_eq!(templates_path(workspace, "/Шаблоны/"), PathBuf::from("/Шаблоны"));
    assert_eq!(templates_path(workspace, "D:\\T\\"), PathBuf::from("D:\\T"));
    let _lock = i18n::locked("ru");
    assert_eq!(format_size(512), "512 Б");
    assert_eq!(format_size(1_572_864), "1,5 МБ");
}

#[test]
fn font_lists_start_with_the_bundled_families_and_go_on_with_installed_ones() {
    let list = families(&EDITOR_FAMILIES);
    assert_eq!(list[..3], ["iA Writer Mono", "iA Writer Quattro", "Inter"]);
    assert_eq!(family(&EDITOR_FAMILIES, &Value::Index(1)), "iA Writer Quattro");
    if let Some(installed) = list.get(3) {
        assert_eq!(&family(&EDITOR_FAMILIES, &Value::Index(3)), installed);
    }
    assert_eq!(family(&EDITOR_FAMILIES, &Value::Index(10_000)), "iA Writer Mono");
}

#[test]
fn templates_and_attachments_share_one_section_and_search_tuning_lives_with_bm25f() {
    let _lock = crate::i18n::locked("ru");
    let config = AppConfig::default();
    let ctx = Context::new(1.0);
    let titles: Vec<String> = blocks(Section::Data, &config, &ctx).into_iter().map(|b| b.title).collect();
    assert_eq!(titles, [t("settings.templates.section"), t("settings.files.section")]);
    for old in ["templates", "files", "data"] {
        assert_eq!(Section::from_key(old), Some(Section::Data), "сохранённый раздел «{old}» открывает общий раздел");
    }
    assert_eq!(Section::from_key("search"), Some(Section::Analysis));
    assert_eq!(Section::ALL.len(), 12);

    let rows = |config: &AppConfig| blocks(Section::Analysis, config, &ctx).into_iter().flat_map(|b| b.rows).map(|r| r.label).collect::<Vec<_>>();
    let pool = t("settings.search.candidatePool");
    assert!(rows(&config).contains(&pool), "настройки подбора похожих заметок стоят среди параметров BM25F");
    let mut off = AppConfig::default();
    off.analysis.enable_bm25f = false;
    assert!(!rows(&off).contains(&pool), "без BM25F этих настроек нет");
}

#[test]
fn sync_is_turned_on_per_vault_after_connecting() {
    let _lock = crate::i18n::locked("ru");
    let config = AppConfig::default();
    let mut ctx = Context::new(1.0);
    ctx.workspace = Some(PathBuf::from("База"));
    ctx.vault_sync = Some(SyncSettings::default());
    let labels = |ctx: &Context| blocks(Section::Sync, &config, ctx).into_iter().flat_map(|b| b.rows).map(|r| r.label).collect::<Vec<_>>();
    assert!(!labels(&ctx).contains(&t("settings.sync.enabled")), "до входа настройки базы не показываются");

    ctx.clouds[0].status = SyncStatus::Ready;
    assert!(labels(&ctx).contains(&t("settings.sync.enabled")));
    assert!(!labels(&ctx).contains(&t("settings.sync.trash")), "новая база по умолчанию не синхронизируется");

    ctx.vault_sync = Some(SyncSettings { enabled: true, ..SyncSettings::default() });
    assert!(labels(&ctx).contains(&t("settings.sync.trash")) && labels(&ctx).contains(&t("settings.sync.history")));

    ctx.clouds[0].due = Some(std::time::Instant::now() + std::time::Duration::from_secs(90));
    let row = |ctx: &Context, label: &str| blocks(Section::Sync, &config, ctx).into_iter().flat_map(|b| b.rows).find(|r| r.label == t(label));
    assert!(row(&ctx, "settings.sync.enabled").is_some_and(|row| row.countdown.is_none() && matches!(row.control, Control::Switch(true))), "синхронизация идёт по правкам: переключатель без отсчёта до прохода");

    let description = |ctx: &Context| row(ctx, "settings.sync.enabled").and_then(|row| row.description);
    let hint = |ctx: &Context| row(ctx, "settings.sync.dropbox").and_then(|row| row.description);
    ctx.clouds[0].status = SyncStatus::Running(aquilum_core::sync::Progress::default());
    assert_eq!(description(&ctx), Some(t("settings.sync.checking")), "пока изменения только сравниваются, ничего не отправляется");
    assert_eq!(hint(&ctx), Some(t("settings.sync.checking")));

    let count = |done, total| aquilum_core::sync::Count { done, total };
    let stage = |key: &str, done: usize, total: usize| t_with("settings.sync.progress", &[("stage", &t(key)), ("done", &done.to_string()), ("total", &total.to_string())]);
    ctx.clouds[0].status = SyncStatus::Running(aquilum_core::sync::Progress { done: 1, total: 4, down: count(1, 2), up: count(0, 1) });
    assert_eq!(description(&ctx), Some(stage("settings.sync.downloading", 1, 2)));
    ctx.clouds[0].status = SyncStatus::Running(aquilum_core::sync::Progress { done: 2, total: 4, down: count(2, 2), up: count(0, 1) });
    assert_eq!(description(&ctx), Some(stage("settings.sync.uploading", 0, 1)));
    assert_eq!(hint(&ctx), Some(t("settings.sync.mainRunning")));
}

#[test]
fn language_is_automatic_by_default_and_writes_language_codes() {
    let _lock = i18n::locked("ru");
    let mut config = AppConfig::default();
    let ctx = Context::new(1.0);
    let language = ui(&config, &ctx).remove(0).rows.remove(2);
    let Control::Dropdown { options, selected } = &language.control else { panic!("язык — выпадающий список") };
    assert_eq!(options[0], t("settings.ui.languageAuto"));
    assert_eq!((options.len(), *selected), (i18n::LANGUAGES.len() + 1, 0));
    let Some(Setter::Config(set)) = language.setter else { panic!("язык пишется в настройки") };
    set(&mut config, &Value::Index(1));
    assert_eq!(config.ui.language, "ru");
    set(&mut config, &Value::Index(2));
    assert_eq!(config.ui.language, "en");
    set(&mut config, &Value::Index(0));
    assert_eq!(config.ui.language, "");
}

#[test]
fn one_list_shows_every_cloud_with_its_role_and_hides_rare_actions_in_a_menu() {
    use aquilum_core::sync::Cloud::{Dropbox, Yandex};
    let _lock = crate::i18n::locked("ru");
    let config = AppConfig::default();
    let mut ctx = Context::new(1.0);
    ctx.workspace = Some(PathBuf::from("База"));
    ctx.vault_sync = Some(SyncSettings::default());
    let view = |ctx: &Context| -> (Vec<String>, Vec<(String, Option<String>, Vec<Action>)>) {
        let mut blocks = blocks(Section::Sync, &config, ctx);
        let rows = blocks.remove(0).rows.into_iter().map(|row| {
            let actions = match row.control {
                Control::Buttons(buttons) | Control::Syncing(buttons) => buttons.into_iter().map(|button| button.action).collect(),
                _ => Vec::new(),
            };
            (row.label, row.tag.map(|(tag, _)| tag), actions)
        });
        let rows = rows.collect();
        (blocks.into_iter().map(|block| block.title).collect(), rows)
    };
    let menu = |actions: &[Action]| match actions {
        [Action::Menu(items)] => items.iter().map(|item| item.action.clone()).collect::<Vec<_>>(),
        _ => panic!("у подключённого облака только меню действий"),
    };
    let (dropbox, yandex) = (t("settings.sync.dropbox"), t("settings.sync.yandex"));
    let (main, copy) = (Some(t("settings.sync.main")), Some(t("settings.sync.copy")));

    let (rest, clouds) = view(&ctx);
    assert!(rest.is_empty(), "без входа настроек базы нет");
    assert_eq!(clouds, aquilum_core::sync::Cloud::ALL.map(|cloud| (t(&format!("settings.sync.{}", cloud.key())), None, vec![Action::SyncConnect(cloud, false)])));

    ctx.clouds[1].status = SyncStatus::Ready;
    let (rest, clouds) = view(&ctx);
    assert_eq!(rest, [t("settings.sync.settings")]);
    assert_eq!((&clouds[0].0, &clouds[0].1), (&yandex, &main), "основное облако стоит первым");
    assert_eq!(menu(&clouds[0].2), [Action::SyncPause(Yandex, true), Action::SyncDisconnect(Yandex)]);
    assert_eq!(clouds[1], (dropbox.clone(), None, vec![Action::SyncConnect(Dropbox, true)]), "второе подключается только копией");

    ctx.clouds[0].status = SyncStatus::Offline;
    ctx.clouds[0].backup = true;
    ctx.clouds[0].due = Some(std::time::Instant::now() + std::time::Duration::from_secs(30));
    let (_, clouds) = view(&ctx);
    assert_eq!((&clouds[1].0, &clouds[1].1), (&dropbox, &copy));
    assert_eq!(menu(&clouds[1].2), [Action::SyncMakeMain(Dropbox), Action::SyncPause(Dropbox, true), Action::SyncDisconnect(Dropbox)]);
    let row = blocks(Section::Sync, &config, &ctx).remove(0).rows.remove(1);
    assert_eq!(row.countdown.map(|(_, text)| text(30)), Some(t_with("settings.sync.offlineRetry", &[("time", "0:30")])));

    ctx.clouds[1].status = SyncStatus::Off(None);
    let (rest, clouds) = view(&ctx);
    assert_eq!(clouds[1], (yandex, None, vec![Action::SyncConnect(Yandex, false)]), "без основного облака свободное подключается основным");
    assert_eq!(rest, [t("settings.sync.settings")], "копия тоже открывает настройки базы");
}
