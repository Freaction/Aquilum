use super::*;
use aquilum_core::settings::models::SyncSettings;
use aquilum_core::sync::{Cloud, Large, Progress, Stage};
use super::trouble::trouble;
use crate::ui::icons::logos;

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;

const FIELDS: [&str; 3] = ["address", "user", "password"];
const MAIL_PASSWORDS: &str = "https://account.mail.ru/user/2-step-auth/passwords";

pub fn first_field(cloud: Cloud) -> Option<usize> {
    cloud.address().map(|preset| usize::from(!preset.contains("{address}")))
}

fn form(cloud: Cloud, key: &str) -> String {
    t(&format!("settings.sync.forms.{}.{key}", cloud.key()))
}

fn button(key: &str, action: Action) -> Button {
    Button::new(t(&format!("settings.sync.{key}")), action)
}

fn vault_row(key: &str, control: Control, setter: fn(&mut SyncSettings, &Value)) -> Row {
    bound(t(&format!("settings.sync.{key}")), None, control, Setter::VaultSync(setter))
}

fn clock(key: &str, seconds: u64) -> String {
    t_with(key, &[("time", &crate::dates::clock(seconds as f64))])
}

fn offline_retry(seconds: u64) -> String {
    clock("settings.sync.offlineRetry", seconds)
}

fn large_row(large: &Large) -> Row {
    let path = &large.path;
    let send = large.kept.then(|| button("send", Action::SyncSend(vec![path.clone()])).icon(ButtonIcon::Upload));
    let reveal = crate::system::DESKTOP.then(|| button("reveal", Action::Reveal(path.clone())).icon(ButtonIcon::Folder));
    let trash = button("toTrash", Action::Trash(path.clone())).icon(ButtonIcon::Trash);
    let place = t(if large.kept { "settings.sync.onDevice" } else { "settings.sync.inCloud" });
    info(path.clone(), Some(format!("{} · {place}", format_size(large.size))), Control::Buttons(send.into_iter().chain(reveal).chain([trash]).collect()))
}

fn role(state: &CloudState, part: &str) -> String {
    format!("settings.sync.{}{part}", if state.backup { "copy" } else { "main" })
}

fn status(state: &CloudState) -> String {
    match &state.status {
        SyncStatus::Off(None) => t("settings.sync.off"),
        SyncStatus::Login => t(if state.cloud.address().is_some() { "settings.sync.verifying" } else { "settings.sync.login" }),
        SyncStatus::Deletions { planned, synced } => t_with("settings.sync.deletions", &[("planned", &planned.to_string()), ("synced", &synced.to_string())]),
        SyncStatus::Offline => t("settings.sync.offline"),
        SyncStatus::Paused => t("settings.sync.paused"),
        SyncStatus::Running(progress) if progress.total == 0 => t("settings.sync.checking"),
        SyncStatus::Running(_) => t(&role(state, "Running")),
        SyncStatus::Ready => match state.last {
            Some(at) => t_with(&role(state, "Done"), &[("time", &crate::dates::date_time(at))]),
            None => t("settings.sync.connected"),
        },
        troubled => trouble(troubled).unwrap_or_default(),
    }
}

pub fn stage(progress: &Progress) -> (String, usize, usize) {
    let (key, count) = match progress.stage() {
        Stage::Download(count) => ("settings.sync.downloading", count),
        Stage::Upload(count) => ("settings.sync.uploading", count),
        Stage::Other(count) => ("settings.sync.syncing", count),
    };
    (t(key), count.done, count.total)
}

fn running(progress: &Progress) -> String {
    match stage(progress) {
        (_, _, 0) => t("settings.sync.checking"),
        (stage, done, total) => t_with("settings.sync.progress", &[("stage", &stage), ("done", &done.to_string()), ("total", &total.to_string())]),
    }
}

fn provider(state: &CloudState, backup: bool, signing: bool) -> Control {
    let cloud = state.cloud;
    let promote = state.backup.then(|| button("makeMain", Action::SyncMakeMain(cloud)));
    let paused = state.status == SyncStatus::Paused;
    let pause = button(if paused { "resume" } else { "pause" }, Action::SyncPause(cloud, !paused));
    let more = button("more", Action::Menu(promote.into_iter().chain([pause, button("disconnect", Action::SyncDisconnect(cloud))]).collect())).icon(ButtonIcon::More);
    match state.status {
        SyncStatus::Off(_) if signing => Control::Buttons(Vec::new()),
        SyncStatus::Off(_) => Control::Buttons(vec![button("connect", Action::SyncConnect(cloud, backup))]),
        SyncStatus::Login => Control::Buttons(vec![button("cancel", Action::SyncDisconnect(cloud))]),
        SyncStatus::Deletions { .. } => Control::Buttons(vec![button("allowDeletions", Action::SyncAllowDeletions(cloud)), more]),
        SyncStatus::Running(_) => Control::Syncing(vec![more]),
        SyncStatus::Ready | SyncStatus::Offline | SyncStatus::Paused | SyncStatus::Unsynced { .. } | SyncStatus::Full(_) | SyncStatus::Failed(_) => Control::Buttons(vec![more]),
    }
}

fn cloud_row(state: &CloudState, main: Option<Cloud>, draft: Option<&SignIn>, compact: bool) -> Row {
    let backup = main.is_some_and(|main| main != state.cloud);
    let draft = draft.filter(|draft| draft.cloud == state.cloud && matches!(state.status, SyncStatus::Off(_)));
    let hint = if backup && draft.is_none() && state.status == SyncStatus::Off(None) {
        t("settings.sync.backupHint")
    } else if state.status == SyncStatus::Off(None) && state.cloud.address().is_some() {
        form(state.cloud, "about")
    } else if main.is_none() && state.backup && matches!(state.status, SyncStatus::Running(_) | SyncStatus::Ready) {
        t("settings.sync.copyAlone")
    } else {
        status(state)
    };
    let mut row = info(t(&format!("settings.sync.{}", state.cloud.key())), Some(hint), provider(state, backup, draft.is_some()));
    row.nested = draft.map(form_rows).unwrap_or_default();
    row.alert = trouble(&state.status).is_some();
    row.tag = state.status.connected().then(|| (t(&role(state, "")), if state.backup { Tone::Muted } else { Tone::Success }));
    row.logo = Some(match state.cloud {
        Cloud::Dropbox => &logos::DROPBOX,
        Cloud::Yandex => &logos::YANDEX_DISK,
        Cloud::Mail => &logos::MAIL,
        Cloud::Nextcloud => &logos::NEXTCLOUD,
        Cloud::Webdav => &logos::WEBDAV,
    });
    if compact && state.status != SyncStatus::Login {
        row = row.whole();
    }
    if state.status == SyncStatus::Offline && let Some(due) = state.due {
        row.description = None;
        row.countdown = Some((due, offline_retry as fn(u64) -> String));
    }
    row
}

fn form_rows(draft: &SignIn) -> Vec<Row> {
    let cloud = draft.cloud;
    let field = |at: usize| {
        let control = Control::Text { value: draft.fields[at].clone(), commit: false, secret: FIELDS[at] == "password" };
        bound(form(cloud, FIELDS[at]), Some(form(cloud, &format!("{}Hint", FIELDS[at]))), control, Setter::SignIn(at))
    };
    let open = || Control::Buttons(vec![button("openAccount", Action::OpenUrl(MAIL_PASSWORDS.into()))]);
    let guide = (cloud == Cloud::Mail).then(|| info(form(cloud, "guide"), Some(form(cloud, "guideHint")), open()));
    let enter = Control::Buttons(vec![button("cancel", Action::SyncDisconnect(cloud)), button("enter", Action::SyncSignIn).primary()]);
    let fields = first_field(cloud).into_iter().flat_map(|first| first..FIELDS.len()).map(field);
    guide.into_iter().chain(fields).chain([info(t("settings.sync.entering"), Some(form(cloud, "place")), enter)]).collect()
}

fn files(ctx: &Context) -> Option<Block> {
    if ctx.sync_large.is_empty() {
        return None;
    }
    let kept: Vec<&Large> = ctx.sync_large.iter().filter(|large| large.kept).collect();
    let mut rows = Vec::new();
    if kept.len() > 1 {
        let bytes = format_size(kept.iter().map(|large| large.size).sum());
        let send = button("sendAllButton", Action::SyncSend(kept.iter().map(|large| large.path.clone()).collect()));
        rows.push(info(t("settings.sync.sendAll"), Some(t_with("settings.sync.sendAllHint", &[("size", &bytes)])), Control::Buttons(vec![send])));
    }
    rows.extend(ctx.sync_large.iter().map(large_row));
    Some(Block { title: t("settings.sync.files"), rows })
}

pub(super) fn sync(_config: &AppConfig, ctx: &Context) -> Vec<Block> {
    let main = ctx.clouds.iter().find(|state| !state.backup && !matches!(state.status, SyncStatus::Off(_))).map(|state| state.cloud);
    let mut clouds: Vec<&CloudState> = ctx.clouds.iter().collect();
    clouds.sort_by_key(|state| (main != Some(state.cloud), !state.status.connected()));
    let mut blocks = vec![Block { title: t("settings.sync.providers"), rows: clouds.into_iter().map(|state| cloud_row(state, main, ctx.sign_in.as_ref(), ctx.compact)).collect() }];
    let connected: Vec<&CloudState> = ctx.clouds.iter().filter(|state| state.status.connected()).collect();
    let Some(vault) = ctx.vault_sync.filter(|_| !connected.is_empty()) else { return blocks };
    let mut schedule = vault_row("enabled", Control::Switch(vault.enabled), |sync, value| sync.enabled = flag(value));
    let progress = connected.iter().find_map(|state| match &state.status {
        SyncStatus::Running(progress) => Some(progress),
        _ => None,
    });
    if vault.enabled && let Some(progress) = progress {
        schedule.description = Some(running(progress));
    }
    let mut rows = vec![schedule];
    if vault.enabled {
        rows.push(vault_row("trash", Control::Switch(vault.trash), |s, v| s.trash = flag(v)));
        rows.push(vault_row("history", Control::Switch(vault.history), |s, v| s.history = flag(v)));
        rows.push(Row { description: Some(t("settings.sync.limitHint")), ..vault_row("limit", Control::Switch(vault.limit), |s, v| s.limit = flag(v)) });
        if vault.limit {
            rows.push(vault_row("limitSize", Control::Number(Number::new(f64::from(vault.limit_mb), 1.0, 100_000.0, 1.0)), |s, v| s.limit_mb = number(v) as u32));
        }
    }
    if vault.enabled && ctx.sync_size.synced > 0 {
        let files = plural("settings.trash.files", ctx.sync_size.files);
        let text = t_with("settings.sync.sizeValue", &[("files", &files), ("size", &format_size(ctx.sync_size.synced))]);
        rows.push(info(t("settings.sync.size"), None, Control::Status { text, tone: Tone::Muted }));
    }
    blocks.push(Block { title: t("settings.sync.settings"), rows });
    blocks.extend(files(ctx));
    blocks
}
