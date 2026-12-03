use super::*;
use aquilum_core::settings::models::SyncSettings;
use aquilum_core::sync::{Cloud, Large, Progress, Stage};
use crate::ui::icons::logos;

const INTERVALS: [u64; 5] = [0, 30, 60, 300, 600];

fn button(key: &str, action: Action) -> Button {
    Button::new(t(&format!("settings.sync.{key}")), action)
}

fn vault_row(key: &str, control: Control, setter: fn(&mut SyncSettings, &Value)) -> Row {
    bound(t(&format!("settings.sync.{key}")), None, control, Setter::VaultSync(setter))
}

fn set_interval(sync: &mut SyncSettings, value: &Value) {
    let seconds = INTERVALS[index(value).min(INTERVALS.len() - 1)];
    sync.enabled = seconds > 0;
    if seconds > 0 {
        sync.interval = seconds;
    }
}

fn clock(key: &str, seconds: u64) -> String {
    t_with(key, &[("time", &crate::dates::clock(seconds as f64))])
}

fn next_sync(seconds: u64) -> String {
    clock("settings.sync.next", seconds)
}

fn offline_retry(seconds: u64) -> String {
    clock("settings.sync.offlineRetry", seconds)
}

fn intervals(vault: SyncSettings) -> Control {
    let options = INTERVALS.iter().map(|seconds| t(&format!("settings.sync.every.{seconds}"))).collect();
    let selected = if vault.enabled { position(&INTERVALS, &vault.interval) } else { 0 };
    Control::Dropdown { options, selected }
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
        SyncStatus::Off(Some(error)) | SyncStatus::Failed(error) => error.clone(),
        SyncStatus::Login => t("settings.sync.login"),
        SyncStatus::Deletions { planned, synced } => t_with("settings.sync.deletions", &[("planned", &planned.to_string()), ("synced", &synced.to_string())]),
        SyncStatus::Offline => t("settings.sync.offline"),
        SyncStatus::Unsynced { files, first } => t_with("settings.sync.unsynced", &[("files", &plural("settings.trash.files", *files as u64)), ("error", first)]),
        SyncStatus::Running(_) => t(&role(state, "Running")),
        SyncStatus::Ready => match state.last {
            Some(at) => t_with(&role(state, "Done"), &[("time", &crate::dates::date_time(at))]),
            None => t("settings.sync.connected"),
        },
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
        (_, _, 0) => t("settings.sync.running"),
        (stage, done, total) => t_with("settings.sync.progress", &[("stage", &stage), ("done", &done.to_string()), ("total", &total.to_string())]),
    }
}

fn provider(state: &CloudState, backup: bool) -> Control {
    let cloud = state.cloud;
    let promote = state.backup.then(|| button("makeMain", Action::SyncMakeMain(cloud)));
    let more = button("more", Action::Menu(promote.into_iter().chain([button("disconnect", Action::SyncDisconnect(cloud))]).collect())).icon(ButtonIcon::More);
    match state.status {
        SyncStatus::Off(_) => Control::Buttons(vec![button("connect", Action::SyncConnect(cloud, backup))]),
        SyncStatus::Login => Control::Buttons(vec![button("cancel", Action::SyncDisconnect(cloud))]),
        SyncStatus::Deletions { .. } => Control::Buttons(vec![button("allowDeletions", Action::SyncAllowDeletions(cloud)), more]),
        SyncStatus::Running(_) => Control::Indicated(vec![more], Indicator::Syncing),
        SyncStatus::Unsynced { .. } | SyncStatus::Failed(_) => Control::Indicated(vec![more], Indicator::Failed),
        SyncStatus::Ready | SyncStatus::Offline => Control::Buttons(vec![more]),
    }
}

fn cloud_row(state: &CloudState, main: Option<Cloud>) -> Row {
    let backup = main.is_some_and(|main| main != state.cloud);
    let hint = if backup && state.status == SyncStatus::Off(None) {
        t("settings.sync.backupHint")
    } else if main.is_none() && state.backup && matches!(state.status, SyncStatus::Running(_) | SyncStatus::Ready) {
        t("settings.sync.copyAlone")
    } else {
        status(state)
    };
    let mut row = info(t(&format!("settings.sync.{}", state.cloud.key())), Some(hint), provider(state, backup));
    row.tag = state.status.connected().then(|| (t(&role(state, "")), if state.backup { Tone::Muted } else { Tone::Success }));
    row.logo = Some(match state.cloud {
        Cloud::Dropbox => &logos::DROPBOX,
        Cloud::Yandex => &logos::YANDEX_DISK,
    });
    if state.status == SyncStatus::Offline && let Some(due) = state.due {
        row.description = None;
        row.countdown = Some((due, offline_retry as fn(u64) -> String));
    }
    row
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
    let mut blocks = vec![Block { title: t("settings.sync.providers"), rows: clouds.into_iter().map(|state| cloud_row(state, main)).collect() }];
    let connected: Vec<&CloudState> = ctx.clouds.iter().filter(|state| state.status.connected()).collect();
    let Some(vault) = ctx.vault_sync.filter(|_| !connected.is_empty()) else { return blocks };
    let mut schedule = vault_row("enabled", intervals(vault), set_interval);
    schedule.countdown = connected.iter().filter_map(|state| state.due).min().map(|at| (at, next_sync as fn(u64) -> String));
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
