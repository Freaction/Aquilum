//! Локальный API базы знаний для внешних приложений (Android ContentProvider / JNI).
//!
//! Поверх тех же MCP-инструментов: поиск, чтение, создание и правка заметок.
//! Пока открыт UI, используется его [`Core`]; иначе поднимается отдельное headless-ядро.

use aquilum_core::{Core, EventSink};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};

const API_VERSION: u32 = 1;

struct State {
    live: Weak<Core>,
    headless: Option<Arc<Core>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            live: Weak::new(),
            headless: None,
        }
    }
}

fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(State::default()))
}

/// UI открыл ядро — внешний API переключается на него, headless гасится.
pub fn register(core: &Arc<Core>) {
    let mut state = state().lock().unwrap_or_else(|error| error.into_inner());
    if let Some(previous) = state.headless.take() {
        previous.shutdown();
    }
    state.live = Arc::downgrade(core);
}

/// UI закрывается — дальше API снова может поднять headless.
pub fn unregister(core: &Arc<Core>) {
    let mut state = state().lock().unwrap_or_else(|error| error.into_inner());
    if state.live.ptr_eq(&Arc::downgrade(core)) {
        state.live = Weak::new();
    }
}

/// Перед открытием UI-ядра освободить headless, чтобы не держать два ядра на одних файлах.
pub fn prepare_for_ui() {
    let mut state = state().lock().unwrap_or_else(|error| error.into_inner());
    if let Some(previous) = state.headless.take() {
        previous.shutdown();
    }
}

fn resolve(data_dir: &Path) -> Result<Arc<Core>, String> {
    let mut state = state().lock().unwrap_or_else(|error| error.into_inner());
    if let Some(live) = state.live.upgrade() {
        return Ok(live);
    }
    if let Some(headless) = &state.headless {
        return Ok(Arc::clone(headless));
    }
    let core = open_headless(data_dir)?;
    state.headless = Some(Arc::clone(&core));
    Ok(core)
}

fn open_headless(data_dir: &Path) -> Result<Arc<Core>, String> {
    std::fs::create_dir_all(data_dir).map_err(|error| format!("{}: {error}", data_dir.display()))?;
    let sink: Arc<dyn EventSink> = Arc::new(|_: aquilum_core::CoreEvent| {});
    let core = Core::open(data_dir, sink);
    if let Ok(workspaces) = core.ui_state.list_workspaces() {
        if let Some(workspace) = workspaces.into_iter().map(|item| PathBuf::from(item.path)).find(|path| path.is_dir()) {
            let _ = core.search.prepare(&workspace.to_string_lossy());
        }
    }
    Ok(core)
}

fn authorize(core: &Core, token: Option<&str>) -> Result<(), String> {
    let settings = core.settings.get_config().mcp;
    if !settings.enabled {
        return Err("Включите MCP в настройках Aquilum — тот же переключатель открывает API для внешних приложений".into());
    }
    let expected = settings.token.trim();
    if expected.is_empty() {
        return Err("Задайте токен доступа в настройках MCP".into());
    }
    match token.map(str::trim).filter(|value| !value.is_empty()) {
        Some(provided) if provided == expected => Ok(()),
        _ => Err("Неверный или отсутствующий токен доступа".into()),
    }
}

/// JSON-ответ `{ "ok": true, "apiVersion": 1, "result": ... }` или `{ "ok": false, "error": "..." }`.
pub fn call(data_dir: &Path, token: Option<&str>, method: &str, arguments: &str) -> String {
    match invoke(data_dir, token, method, arguments) {
        Ok(result) => json!({ "ok": true, "apiVersion": API_VERSION, "result": result }).to_string(),
        Err(error) => json!({ "ok": false, "apiVersion": API_VERSION, "error": error }).to_string(),
    }
}

fn invoke(data_dir: &Path, token: Option<&str>, method: &str, arguments: &str) -> Result<Value, String> {
    let method = method.trim();
    if method.is_empty() {
        return Err("Не указан метод".into());
    }
    let core = resolve(data_dir)?;
    authorize(&core, token)?;
    if method == "list_tools" {
        return Ok(json!({ "tools": aquilum_core::mcp::tool_definitions(), "apiVersion": API_VERSION }));
    }
    if method == "api_info" {
        return Ok(json!({
            "apiVersion": API_VERSION,
            "action": "com.dmitriy.aquilum.action.EXTERNAL_API",
            "authority": "com.dmitriy.aquilum.api",
            "package": "com.dmitriy.aquilum",
        }));
    }
    let arguments = if arguments.trim().is_empty() {
        Value::Object(Default::default())
    } else {
        serde_json::from_str(arguments).map_err(|error| format!("Некорректный JSON аргументов: {error}"))?
    };
    core.settle();
    aquilum_core::mcp::invoke(&core, method, &arguments)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aquilum_core::settings::models::McpSettings;
    use tempfile::tempdir;

    fn core_with_token(dir: &Path, token: &str) -> Arc<Core> {
        let sink: Arc<dyn EventSink> = Arc::new(|_: aquilum_core::CoreEvent| {});
        let core = Core::open(dir, sink);
        let mut config = core.settings.get_config();
        config.mcp = McpSettings {
            enabled: true,
            port: 8787,
            token: token.into(),
            allow_write: true,
        };
        core.settings.update_config(config).unwrap();
        core
    }

    #[test]
    fn rejects_calls_without_mcp_token() {
        let dir = tempdir().unwrap();
        let data = dir.path().join("data");
        let response: Value = serde_json::from_str(&call(&data, None, "list_tools", "{}")).unwrap();
        assert_eq!(response["ok"], false);
        assert!(response["error"].as_str().unwrap().contains("MCP"));
    }

    #[test]
    fn lists_tools_with_registered_core() {
        let dir = tempdir().unwrap();
        let data = dir.path().join("data");
        let core = core_with_token(&data, "secret");
        register(&core);
        let response: Value = serde_json::from_str(&call(&data, Some("secret"), "list_tools", "{}")).unwrap();
        assert_eq!(response["ok"], true);
        assert!(response["result"]["tools"].as_array().unwrap().len() > 5);
        unregister(&core);
        core.shutdown();
    }
}
