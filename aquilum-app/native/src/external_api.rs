use aquilum_core::mcp::ContentOpener;
use aquilum_core::{Core, EventSink};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

const API_VERSION: u32 = 1;
const REPLY_LIMIT: usize = 512 * 1024;
const IDLE: Duration = Duration::from_secs(120);

struct State {
    live: Weak<Core>,
    headless: Option<Arc<Core>>,
    used: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State { live: Weak::new(), headless: None, used: None });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|error| error.into_inner())
}

fn close_headless(state: &mut State) {
    if let Some(headless) = state.headless.take() {
        headless.shutdown();
    }
}

pub fn prepare_for_ui() {
    close_headless(&mut state());
}

pub fn register(core: &Arc<Core>) {
    state().live = Arc::downgrade(core);
}

pub fn unregister(core: &Arc<Core>) {
    let mut state = state();
    if state.live.ptr_eq(&Arc::downgrade(core)) {
        state.live = Weak::new();
    }
}

fn open_headless(data_dir: &Path) -> Result<Arc<Core>, String> {
    std::fs::create_dir_all(data_dir).map_err(|error| format!("{}: {error}", data_dir.display()))?;
    let sink: Arc<dyn EventSink> = Arc::new(|_: aquilum_core::CoreEvent| {});
    let core = Core::open(data_dir, sink);
    if let Some(workspace) = core.ui_state.list_workspaces().ok().into_iter().flatten().map(|item| PathBuf::from(item.path)).find(|path| path.is_dir()) {
        let _ = core.search.prepare(&workspace.to_string_lossy());
    }
    let _ = aquilum_core::threads::background("закрытие ядра для приложений", || {
        loop {
            std::thread::sleep(IDLE / 4);
            let mut state = state();
            if state.headless.is_none() {
                return;
            }
            if state.used.is_none_or(|used| used.elapsed() >= IDLE) {
                close_headless(&mut state);
                return;
            }
        }
    });
    Ok(core)
}

pub fn call(data_dir: &Path, method: &str, arguments: &str, content: ContentOpener) -> String {
    let reply = match invoke(data_dir, method.trim(), arguments, content) {
        Ok(result) => json!({ "ok": true, "apiVersion": API_VERSION, "result": result }).to_string(),
        Err(error) => failure(&error),
    };
    if reply.len() > REPLY_LIMIT {
        return failure(&format!("Ответ больше {} КБ и не помещается в вызов Android: сузьте запрос", REPLY_LIMIT / 1024));
    }
    reply
}

fn failure(error: &str) -> String {
    json!({ "ok": false, "apiVersion": API_VERSION, "error": error }).to_string()
}

fn invoke(data_dir: &Path, method: &str, arguments: &str, content: ContentOpener) -> Result<Value, String> {
    match method {
        "" => return Err("Не указан метод".into()),
        "api_info" => return Ok(json!({ "authority": "com.dmitriy.aquilum.api", "package": "com.dmitriy.aquilum" })),
        "list_tools" => return Ok(json!({ "tools": aquilum_core::mcp::tool_definitions() })),
        _ => {}
    }
    let arguments: Value = if arguments.trim().is_empty() { json!({}) } else { serde_json::from_str(arguments).map_err(|error| format!("Некорректный JSON аргументов: {error}"))? };
    let mut state = state();
    if let Some(live) = state.live.upgrade() {
        drop(state);
        return run(&live, method, &arguments, content);
    }
    if state.headless.is_none() {
        state.headless = Some(open_headless(data_dir)?);
    }
    let headless = state.headless.as_ref().map(Arc::clone).ok_or("Ядро не открылось")?;
    let result = run(&headless, method, &arguments, content);
    state.used = Some(Instant::now());
    result
}

fn run(core: &Core, method: &str, arguments: &Value, content: ContentOpener) -> Result<Value, String> {
    if !core.settings.get_config().mcp.apps {
        return Err("Доступ для приложений выключен: включите его в настройках Aquilum, раздел MCP".into());
    }
    core.settle();
    aquilum_core::mcp::invoke(core, method, arguments, Some(content))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn open(data: &Path) -> Arc<Core> {
        let sink: Arc<dyn EventSink> = Arc::new(|_: aquilum_core::CoreEvent| {});
        Core::open(data, sink)
    }

    #[test]
    fn tools_are_listed_but_calls_wait_for_the_apps_switch() {
        let dir = tempdir().unwrap();
        let data = dir.path().join("data");
        std::fs::create_dir(&data).unwrap();
        prepare_for_ui();
        let core = open(&data);
        register(&core);
        let image = dir.path().join("image");
        std::fs::write(&image, b"\x89PNG\r\n\x1a\n").unwrap();
        let ask = |method: &str, arguments: &str| -> Value {
            serde_json::from_str(&call(&data, method, arguments, &mut |_| std::fs::File::open(&image))).unwrap()
        };
        let listed = ask("list_tools", "{}");
        assert_eq!(listed["ok"], true);
        let tools = listed["result"]["tools"].as_array().unwrap();
        assert!(tools.len() > 5);
        assert!(tools.iter().any(|tool| tool["name"] == "import_image"));
        let refused = ask("sync_status", "{}");
        assert_eq!(refused["ok"], false, "без включённого доступа API ответил");

        let vault = dir.path().join("vault");
        std::fs::create_dir(&vault).unwrap();
        core.ui_state.resolve_workspace(&vault.to_string_lossy(), 0).unwrap();
        let mut config = core.settings.get_config();
        config.mcp.apps = true;
        core.settings.update_config(config).unwrap();
        let imported = ask("import_image", &json!({ "name": "a.png", "path": "content://app/a", "workspace": vault }).to_string());
        assert_eq!(imported["result"]["path"], "Files/a.png", "{imported}");
        unregister(&core);
        core.shutdown();
    }
}
