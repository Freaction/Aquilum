use super::*;

const PASSWORD_CLOUDS: [(Cloud, &[usize]); 3] = [(Cloud::Mail, &[1, 2]), (Cloud::Nextcloud, &[0, 1, 2]), (Cloud::Webdav, &[0, 1, 2])];

fn rows(ctx: &Context) -> Vec<Row> {
    let top = blocks(Section::Sync, &AppConfig::default(), ctx).into_iter().flat_map(|block| block.rows);
    top.flat_map(|mut row| [std::mem::take(&mut row.nested), vec![row]].into_iter().rev().flatten()).collect()
}

fn form(ctx: &Context, cloud: Cloud) -> Vec<Row> {
    let listed = blocks(Section::Sync, &AppConfig::default(), ctx).remove(0).rows;
    listed.into_iter().find(|row| row.label == name(cloud)).map(|row| row.nested).unwrap()
}

fn fields(ctx: &Context) -> Vec<usize> {
    let asked = |row: &Row| match row.setter {
        Some(Setter::SignIn(at)) => Some(at),
        _ => None,
    };
    rows(ctx).iter().filter_map(asked).collect()
}

fn name(cloud: Cloud) -> String {
    t(&format!("settings.sync.{}", cloud.key()))
}

fn buttons(ctx: &Context, label: &str) -> Vec<Action> {
    match rows(ctx).into_iter().find(|row| row.label == label).map(|row| row.control) {
        Some(Control::Buttons(buttons)) => buttons.into_iter().map(|button| button.action).collect(),
        other => panic!("у строки {label} нет кнопок: {other:?}"),
    }
}

fn draft(cloud: Cloud) -> Option<SignIn> {
    Some(SignIn { cloud, backup: false, fields: ["адрес".into(), "логин".into(), "пароль".into()] })
}

#[test]
fn a_password_cloud_is_entered_through_a_form_that_goes_step_by_step_and_ends_with_the_entry() {
    let _lock = crate::i18n::locked("ru");
    let mut ctx = Context::new(1.0);
    assert!(fields(&ctx).is_empty());
    for cloud in Cloud::ALL {
        assert_eq!(buttons(&ctx, &name(cloud)), [Action::SyncConnect(cloud, false)]);
    }

    for (cloud, asked) in PASSWORD_CLOUDS {
        ctx.sign_in = draft(cloud);
        assert_eq!(fields(&ctx), asked, "готовый адрес облака не спрашивается");
        assert!(buttons(&ctx, &name(cloud)).is_empty(), "пока форма открыта, в списке облаков нажимать нечего");
        assert_eq!(buttons(&ctx, &name(Cloud::Dropbox)), [Action::SyncConnect(Cloud::Dropbox, false)]);
        let shown = rows(&ctx);
        let typed = |row: &Row| matches!(&row.control, Control::Text { value, commit: false, .. } if !value.is_empty());
        assert_eq!(shown.iter().filter(|row| typed(row)).count(), asked.len(), "набранное переживает перестроение раздела");
        let inside = form(&ctx, cloud);
        assert_eq!(inside.iter().filter(|row| row.setter.is_some()).count(), asked.len(), "поля входа лежат в строке своего облака");
        assert!(form(&ctx, Cloud::Dropbox).is_empty() && blocks(Section::Sync, &AppConfig::default(), &ctx).len() == 1, "отдельного блока формы нет");
        assert_eq!(inside.last().map(|row| row.label.clone()), Some(t("settings.sync.entering")), "вход стоит в конце формы");
        assert_eq!(buttons(&ctx, &t("settings.sync.entering")), [Action::SyncDisconnect(cloud), Action::SyncSignIn]);
        let primary = |row: &Row| matches!(&row.control, Control::Buttons(buttons) if buttons.iter().map(|button| button.primary).eq([false, true]));
        assert!(inside.last().is_some_and(primary), "главная кнопка формы одна, и это вход");
        let secret: Vec<_> = inside.iter().filter(|row| matches!(row.control, Control::Text { secret: true, .. })).map(|row| row.label.clone()).collect();
        assert_eq!(secret, [t(&format!("settings.sync.forms.{}.password", cloud.key()))], "скрыт только пароль");
        let guide = shown.iter().position(|row| matches!(&row.control, Control::Buttons(buttons) if matches!(buttons.first(), Some(Button { action: Action::OpenUrl(_), .. }))));
        let first = shown.iter().position(|row| row.setter.is_some()).unwrap();
        assert_eq!(guide.map(|at| at + 1), (cloud == Cloud::Mail).then_some(first), "пароль приложения создают до того, как его вводить");
    }
}

#[test]
fn the_form_hides_while_the_login_is_checked_and_returns_with_the_reason_of_a_failure() {
    let _lock = crate::i18n::locked("ru");
    let mut ctx = Context::new(1.0);
    let mail = Cloud::ALL.iter().position(|cloud| *cloud == Cloud::Mail).unwrap();
    let hint = |ctx: &Context| rows(ctx).into_iter().find(|row| row.label == name(Cloud::Mail)).and_then(|row| row.description);
    assert_eq!(hint(&ctx), Some(t("settings.sync.forms.mail.about")), "до входа строка объясняет, чем входят");
    ctx.sign_in = draft(Cloud::Mail);
    assert_eq!(hint(&ctx), Some(t("settings.sync.forms.mail.about")));

    ctx.clouds[mail].status = SyncStatus::Login;
    assert!(fields(&ctx).is_empty());
    assert_eq!(hint(&ctx), Some(t("settings.sync.verifying")), "у входа по паролю нет ожидания браузера");
    assert_eq!(buttons(&ctx, &name(Cloud::Mail)), [Action::SyncDisconnect(Cloud::Mail)]);

    ctx.clouds[mail].status = SyncStatus::Off(Some(aquilum_core::sync::Problem::Login));
    assert_eq!(fields(&ctx), [1, 2]);
    assert_eq!(hint(&ctx), Some(t("settings.sync.badLogin")));

    ctx.clouds[mail].status = SyncStatus::Ready;
    assert!(fields(&ctx).is_empty(), "после входа форма не нужна");
}

#[test]
fn every_cloud_has_a_name_a_logo_and_every_form_text_in_both_languages() {
    let _lock = crate::i18n::locked("ru");
    assert!(rows(&Context::new(1.0)).iter().all(|row| row.logo.is_some()));
    let mut keys: Vec<String> = Cloud::ALL.iter().map(|cloud| cloud.key().to_owned()).collect();
    for (cloud, asked) in PASSWORD_CLOUDS {
        let texts = asked.iter().flat_map(|at| [FIELDS[*at].to_owned(), format!("{}Hint", FIELDS[*at])]);
        let guide = ["guide", "guideHint"].into_iter().filter(|_| cloud == Cloud::Mail).map(str::to_owned);
        keys.extend(texts.chain(guide).chain(["about".to_owned(), "place".to_owned()]).map(|key| format!("forms/{}/{key}", cloud.key())));
    }
    for key in keys {
        let translated = |russian| crate::i18n::locale(russian).pointer(&format!("/settings/sync/{key}")).is_some_and(|text| text.is_string());
        assert!(translated(true) && translated(false), "нет перевода: {key}");
    }
}

#[test]
fn every_cloud_error_is_one_short_red_line_in_its_row_in_both_languages() {
    use aquilum_core::sync::{Problem, Space};
    let mail = Cloud::ALL.iter().position(|cloud| *cloud == Cloud::Mail).unwrap();
    let row = |ctx: &Context| rows(ctx).into_iter().find(|row| row.label == name(Cloud::Mail)).unwrap();
    let space = Space { files: 1352, needed: 48 * 1024 * 1024, free: Some(1024 * 1024) };
    let refused = Problem::Refused("Dropbox 400: Error in call to API function \"files/list_folder\": request body: could not decode input as JSON".into());
    let problems = [Problem::Login, Problem::Taken, Problem::Changed, Problem::Gone, refused.clone(), Problem::Device("нет доступа к файлу".into())];
    let mut errors = vec![SyncStatus::Full(space), SyncStatus::Full(Space { free: None, ..space }), SyncStatus::Off(Some(Problem::Login)), SyncStatus::Off(Some(refused))];
    for problem in problems {
        errors.push(SyncStatus::Failed(problem.clone()));
        errors.push(SyncStatus::Unsynced { files: 2, first: "Base/5 добродетелей команды.md".into(), problem });
    }
    {
        let _lock = crate::i18n::locked("ru");
        let mut ctx = Context::new(1.0);
        for status in &errors {
            ctx.clouds[mail].status = status.clone();
            let shown = row(&ctx);
            let text = shown.description.clone().unwrap();
            assert!(shown.alert, "ошибка не выделена в строке: {status:?}");
            assert!(matches!(&shown.control, Control::Buttons(_)), "значок ошибки стоит у текста, а не у кнопок: {status:?}");
            assert!(!text.contains("settings.") && text.chars().next().is_some_and(char::is_uppercase), "нет перевода или текст начат с маленькой буквы: {text}");
            assert!(text.chars().count() <= 100 && !text.contains("Base/"), "ошибка длинная или с путём папки: {text}");
        }
        for status in [SyncStatus::Off(None), SyncStatus::Ready, SyncStatus::Offline, SyncStatus::Running(Progress::default()), SyncStatus::Login] {
            ctx.clouds[mail].status = status.clone();
            assert!(!row(&ctx).alert, "без ошибки строка обычная: {status:?}");
        }
    }

    for key in ["unsynced", "full", "fullUnknown", "badLogin", "signInFailed", "problems/login", "problems/taken", "problems/changed", "problems/gone", "problems/refused", "problems/device"] {
        let english = crate::i18n::locale(false).pointer(&format!("/settings/sync/{key}")).and_then(|text| text.as_str().map(str::to_owned));
        assert!(english.is_some_and(|text| text.chars().count() <= 75), "английский текст {key} нет или он длинный");
    }
    let _lock = crate::i18n::locked("ru");
    let mut ctx = Context::new(1.0);
    let text = |ctx: &mut Context, status: SyncStatus| {
        ctx.clouds[mail].status = status;
        row(ctx).description.unwrap()
    };
    assert_eq!(text(&mut ctx, SyncStatus::Full(space)), format!("Облако заполнено, не хватает {}. Освободите место или смените тариф", format_size(47 * 1024 * 1024)));
    assert_eq!(text(&mut ctx, SyncStatus::Full(Space { free: None, ..space })), "Облако заполнено. Освободите место или смените тариф");
    assert_eq!(text(&mut ctx, SyncStatus::Off(Some(Problem::Login))), "Логин или пароль не подошли");
    assert_eq!(text(&mut ctx, SyncStatus::Failed(Problem::Login)), "Вход больше не действует. Подключите облако заново");
    let unsynced = SyncStatus::Unsynced { files: 2, first: "Base/Заметка.md".into(), problem: Problem::Changed };
    assert_eq!(text(&mut ctx, unsynced), "Файлы менялись по ходу синхронизации, повторим сами. Не синхронизировано: 2 файла");
    let refused = SyncStatus::Failed(Problem::Refused("WebDAV 507: Insufficient Storage on the server side".into()));
    assert_eq!(text(&mut ctx, refused), "Облако отказало: WebDAV 507: Insufficient Storage on the…");
}

#[test]
fn large_files_go_to_the_cloud_until_the_limit_is_switched_on_and_its_size_is_typed() {
    let _lock = crate::i18n::locked("ru");
    let mut ctx = Context::new(1.0);
    ctx.workspace = Some(PathBuf::from("База"));
    ctx.clouds[0].status = SyncStatus::Ready;
    ctx.vault_sync = Some(SyncSettings { enabled: true, ..SyncSettings::default() });
    let find = |ctx: &Context, key: &str| rows(ctx).into_iter().find(|row| row.label == t(key));
    assert!(matches!(find(&ctx, "settings.sync.limit").map(|row| row.control), Some(Control::Switch(false))), "ограничение по умолчанию выключено");
    assert!(find(&ctx, "settings.sync.limitSize").is_none(), "размер спрашивается только при включённом ограничении");

    ctx.vault_sync = Some(SyncSettings { enabled: true, limit: true, ..SyncSettings::default() });
    let size = find(&ctx, "settings.sync.limitSize").expect("нет поля размера");
    assert!(matches!(&size.control, Control::Number(number) if number.value == 100.0));
    let Some(Setter::VaultSync(set)) = size.setter else { panic!("поле размера ничего не меняет") };
    let mut sync = SyncSettings::default();
    set(&mut sync, &Value::Number(250.0));
    assert_eq!(sync.limit_mb, 250);
}

#[test]
fn mass_deletions_offer_to_bring_files_back_or_delete_them_everywhere() {
    use aquilum_core::sync::Deletions;
    let _lock = crate::i18n::locked("ru");
    let mut ctx = Context::new(1.0);
    let mail = Cloud::ALL.iter().position(|cloud| *cloud == Cloud::Mail).unwrap();
    let choice = |ctx: &Context| form(ctx, Cloud::Mail).into_iter().map(|row| (row.label.clone(), buttons(ctx, &row.label))).collect::<Vec<_>>();
    let both = [(t("settings.sync.restore"), vec![Action::SyncDeletions(Cloud::Mail, Deletions::Restore)]), (t("settings.sync.deleteAll"), vec![Action::SyncDeletions(Cloud::Mail, Deletions::Allow)])];
    for (here, side) in [(1451, "Here"), (0, "Cloud"), (700, "Both")] {
        ctx.clouds[mail].status = SyncStatus::Deletions { planned: 1451, here, synced: 1453 };
        let hints: Vec<Option<String>> = form(&ctx, Cloud::Mail).into_iter().map(|row| row.description).collect();
        assert_eq!(hints, [Some(t(&format!("settings.sync.restoreHint{side}"))), Some(t(&format!("settings.sync.deleteAllHint{side}")))]);
        assert!(hints.iter().flatten().all(|hint| !hint.starts_with("settings.")), "нет перевода для {side}");
    }
    assert_eq!(choice(&ctx), both);
    assert!(buttons(&ctx, &name(Cloud::Mail)).iter().all(|action| matches!(action, Action::Menu(_))), "в строке облака остаётся только меню");

    ctx.clouds[mail].backup = true;
    assert_eq!(choice(&ctx), [(t("settings.sync.deleteCopy"), vec![Action::SyncDeletions(Cloud::Mail, Deletions::Allow)])], "резервная копия ничего не скачивает");
    assert!(form(&ctx, Cloud::Mail).iter().all(|row| row.description.as_ref().is_some_and(|hint| !hint.starts_with("settings."))));
}
