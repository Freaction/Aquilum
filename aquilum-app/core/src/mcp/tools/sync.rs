use super::{flag, tool};
use crate::app_core::Core;
use crate::mcp::tools::workspace_locator::wait_until;
use crate::sync::{Progress, SyncService, SyncStatus};
use serde_json::{json, Value};
use std::time::Duration;

const WAIT_SECS: u64 = 120;

pub fn definitions() -> Vec<Value> {
    vec![
        tool(
            "sync_status",
            "Состояние облачной синхронизации текущей базы Aquilum в основном облаке: выключена, вход, готова, идёт проход, офлайн, ошибки. Смотрите state и при необходимости lastSyncMs.",
            json!({}),
            &[],
        ),
        tool(
            "sync_now",
            "Запустить облачную синхронизацию сейчас, если пользователь попросил синхронизировать базу. По умолчанию ждёт окончания прохода. Работает только если для открытой базы включена синхронизация и выполнен вход в облако.",
            json!({
                "wait": { "type": "boolean", "description": "Ждать окончания прохода; по умолчанию да" },
                "timeoutSec": { "type": "integer", "description": "Сколько секунд ждать при wait=true; по умолчанию и максимум 120" },
            }),
            &[],
        ),
    ]
}

pub fn call(core: &Core, name: &str, arguments: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "sync_status" => Ok(snapshot(core)),
        "sync_now" => sync_now(core, arguments),
        _ => return None,
    })
}

fn main(core: &Core) -> &SyncService {
    core.sync.main().unwrap_or_else(|| core.sync.all().next().expect("облака синхронизации"))
}

fn sync_now(core: &Core, arguments: &Value) -> Result<Value, String> {
    let sync = main(core);
    if !sync.vault_enabled() {
        return Err(
            "Синхронизация для текущей базы не включена — откройте базу в Aquilum и включите синхронизацию в настройках"
                .into(),
        );
    }
    match sync.status() {
        SyncStatus::Off(_) => {
            return Err("Нет входа в облако — подключите облако в настройках синхронизации Aquilum".into());
        }
        SyncStatus::Login => {
            return Err("Сейчас идёт вход в облако — дождитесь окончания и повторите".into());
        }
        _ => {}
    }
    let before = sync.passes();
    sync.request(Duration::ZERO);
    core.emit(crate::app_core::CoreEvent::SyncChanged);
    if !flag(arguments, "wait", true) {
        return Ok(json!({ "finished": false, "status": snapshot(core) }));
    }
    let timeout = Duration::from_secs(timeout_secs(arguments));
    if !wait_until(timeout, || sync.passes() != before) {
        return Err(format!("Синхронизация не завершилась за {} с — смотрите sync_status и повторите позже", timeout.as_secs()));
    }
    match sync.status() {
        SyncStatus::Failed(error) => Err(format!("Синхронизация завершилась ошибкой: {error}")),
        SyncStatus::Offline => Err("Синхронизация не завершилась: нет сети или облако недоступно".into()),
        SyncStatus::Unsynced { files, first, problem } => Err(format!("Синхронизация завершилась частично: не удалось обработать файлов — {files}. Пример: {first}: {problem}")),
        SyncStatus::Full(space) => Err(format!("В облаке нет места: не отправлено файлов — {}, нужно {} байт", space.files, space.needed)),
        SyncStatus::Deletions { planned, here, synced } => Err(format!(
            "Синхронизация остановилась: пропали {planned} из {synced} файлов, из них на этом устройстве {here}. Вернуть их или удалить везде может только пользователь в настройках синхронизации Aquilum"
        )),
        _ => Ok(json!({ "finished": true, "status": snapshot(core) })),
    }
}

fn timeout_secs(arguments: &Value) -> u64 {
    arguments
        .get("timeoutSec")
        .and_then(Value::as_u64)
        .unwrap_or(WAIT_SECS)
        .clamp(1, WAIT_SECS)
}

fn snapshot(core: &Core) -> Value {
    let sync = main(core);
    let status = sync.status();
    let mut body = status_value(&status);
    body["vault"] = json!(sync.vault_root().map(|path| path.to_string_lossy().into_owned()));
    body["lastSyncMs"] = json!(sync.last());
    body["enabled"] = json!(sync.vault_enabled());
    if let SyncStatus::Running(progress) = status {
        body["progress"] = progress_value(progress);
    }
    body
}

fn status_value(status: &SyncStatus) -> Value {
    match status {
        SyncStatus::Off(problem) => json!({ "state": "off", "error": problem.as_ref().map(ToString::to_string) }),
        SyncStatus::Login => json!({ "state": "login" }),
        SyncStatus::Ready => json!({ "state": "ready" }),
        SyncStatus::Running(_) => json!({ "state": "running" }),
        SyncStatus::Deletions { planned, here, synced } => json!({
            "state": "deletions",
            "planned": planned,
            "missingHere": here,
            "synced": synced,
        }),
        SyncStatus::Offline => json!({ "state": "offline" }),
        SyncStatus::Paused => json!({ "state": "paused" }),
        SyncStatus::Unsynced { files, first, problem } => json!({
            "state": "unsynced",
            "files": files,
            "first": first,
            "error": problem.to_string(),
        }),
        SyncStatus::Full(space) => json!({ "state": "full", "files": space.files, "neededBytes": space.needed, "freeBytes": space.free }),
        SyncStatus::Failed(problem) => json!({ "state": "failed", "error": problem.to_string() }),
    }
}

fn progress_value(progress: Progress) -> Value {
    json!({
        "done": progress.done,
        "total": progress.total,
        "download": { "done": progress.down.done, "total": progress.down.total },
        "upload": { "done": progress.up.done, "total": progress.up.total },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EventSink;
    use std::path::Path;
    use std::sync::Arc;
    use tempfile::tempdir;

    fn core(dir: &Path) -> Arc<Core> {
        let sink: Arc<dyn EventSink> = Arc::new(|_: crate::CoreEvent| {});
        Core::open(dir, sink)
    }

    #[test]
    fn sync_status_reports_disabled_vault() {
        let dir = tempdir().unwrap();
        let core = core(dir.path());
        let status = snapshot(&core);
        assert_eq!(status["enabled"], false);
        assert_eq!(status["state"], "off");
        core.shutdown();
    }

    #[test]
    fn sync_now_fails_when_sync_is_not_enabled() {
        let dir = tempdir().unwrap();
        let core = core(dir.path());
        let error = sync_now(&core, &json!({})).unwrap_err();
        assert!(error.contains("не включена"), "{error}");
        core.shutdown();
    }
}
