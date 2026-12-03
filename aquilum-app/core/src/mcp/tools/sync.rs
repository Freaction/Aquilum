use super::{flag, tool};
use crate::app_core::Core;
use crate::mcp::tools::workspace_locator::wait_until;
use crate::sync::{Progress, SyncStatus};
use serde_json::{json, Value};
use std::time::Duration;

const WAIT_DEFAULT_SECS: u64 = 120;
const WAIT_MAX_SECS: u64 = 600;

pub fn definitions() -> Vec<Value> {
    vec![
        tool(
            "sync_status",
            "Состояние облачной синхронизации текущей базы Aquilum (Dropbox): выключена, вход, готова, идёт проход, офлайн, ошибки. Смотрите state и при необходимости lastSyncMs.",
            json!({}),
            &[],
        ),
        tool(
            "sync_now",
            "Запустить облачную синхронизацию сейчас. Вызывайте перед важной работой с базой (чтобы подтянуть чужие правки) и после серии изменений, если нужно сразу отправить их в облако. По умолчанию ждёт окончания прохода. Работает только если для открытой базы включена синхронизация и выполнен вход в облако.",
            json!({
                "wait": { "type": "boolean", "description": "Ждать окончания прохода; по умолчанию да" },
                "timeoutSec": { "type": "integer", "description": "Сколько секунд ждать при wait=true; по умолчанию 120, максимум 600" },
                "allowDeletions": { "type": "boolean", "description": "Разрешить массовые удаления на этом проходе, если синхронизация их заблокировала; по умолчанию нет" },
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

fn sync_now(core: &Core, arguments: &Value) -> Result<Value, String> {
    if !core.sync.vault_enabled() {
        return Err(
            "Синхронизация для текущей базы не включена — откройте базу в Aquilum и включите синхронизацию в настройках"
                .into(),
        );
    }
    match core.sync.status() {
        SyncStatus::Off(_) => {
            return Err("Нет входа в облако — подключите Dropbox в настройках синхронизации Aquilum".into());
        }
        SyncStatus::Login => {
            return Err("Сейчас идёт вход в облако — дождитесь окончания и повторите".into());
        }
        _ => {}
    }
    if flag(arguments, "allowDeletions", false) {
        core.sync.allow_deletions();
    } else {
        core.sync.request(Duration::ZERO);
    }
    core.emit(crate::app_core::CoreEvent::SyncChanged);

    let wait = flag(arguments, "wait", true);
    if !wait {
        return Ok(json!({
            "started": true,
            "waiting": false,
            "status": snapshot(core),
        }));
    }

    let timeout = Duration::from_secs(timeout_secs(arguments));
    // Дать потоку синхронизации подхватить due и выставить Running.
    let started = wait_until(Duration::from_secs(2), || {
        matches!(core.sync.status(), SyncStatus::Running(_)) || settled(&core.sync.status())
    });
    if !started && matches!(core.sync.status(), SyncStatus::Ready) {
        // Пустой проход мог завершиться мгновенно — это успех.
        return Ok(json!({
            "started": true,
            "waiting": true,
            "finished": true,
            "status": snapshot(core),
        }));
    }
    let finished = wait_until(timeout, || !matches!(core.sync.status(), SyncStatus::Running(_)));
    let status = snapshot(core);
    if !finished {
        return Err(format!(
            "Синхронизация не завершилась за {} с — смотрите sync_status и повторите позже",
            timeout.as_secs()
        ));
    }
    match core.sync.status() {
        SyncStatus::Failed(error) => Err(format!("Синхронизация завершилась ошибкой: {error}")),
        SyncStatus::Offline => Err("Синхронизация не завершилась: нет сети или облако недоступно".into()),
        SyncStatus::Unsynced { files, first } => Err(format!(
            "Синхронизация завершилась частично: не удалось обработать файлов — {files}. Пример: {first}"
        )),
        SyncStatus::Deletions { planned, synced } => Err(format!(
            "Синхронизация остановилась: запланировано удалений {planned} при {synced} уже синхронизированных файлах. Повторите sync_now с allowDeletions=true только если удаления ожидаемы"
        )),
        _ => Ok(json!({
            "started": true,
            "waiting": true,
            "finished": true,
            "status": status,
        })),
    }
}

fn timeout_secs(arguments: &Value) -> u64 {
    arguments
        .get("timeoutSec")
        .and_then(Value::as_u64)
        .unwrap_or(WAIT_DEFAULT_SECS)
        .clamp(1, WAIT_MAX_SECS)
}

fn settled(status: &SyncStatus) -> bool {
    matches!(
        status,
        SyncStatus::Ready
            | SyncStatus::Failed(_)
            | SyncStatus::Offline
            | SyncStatus::Unsynced { .. }
            | SyncStatus::Deletions { .. }
            | SyncStatus::Off(_)
    )
}

fn snapshot(core: &Core) -> Value {
    let status = core.sync.status();
    let mut body = status_value(&status);
    body["vault"] = json!(core.sync.vault_root().map(|path| path.to_string_lossy().into_owned()));
    body["lastSyncMs"] = json!(core.sync.last());
    body["enabled"] = json!(core.sync.vault_enabled());
    if let SyncStatus::Running(progress) = status {
        body["progress"] = progress_value(progress);
    }
    body
}

fn status_value(status: &SyncStatus) -> Value {
    match status {
        SyncStatus::Off(error) => json!({ "state": "off", "error": error }),
        SyncStatus::Login => json!({ "state": "login" }),
        SyncStatus::Ready => json!({ "state": "ready" }),
        SyncStatus::Running(_) => json!({ "state": "running" }),
        SyncStatus::Deletions { planned, synced } => json!({
            "state": "deletions",
            "planned": planned,
            "synced": synced,
        }),
        SyncStatus::Offline => json!({ "state": "offline" }),
        SyncStatus::Unsynced { files, first } => json!({
            "state": "unsynced",
            "files": files,
            "first": first,
        }),
        SyncStatus::Failed(error) => json!({ "state": "failed", "error": error }),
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
