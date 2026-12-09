use aquilum_core::log::append;

static CRASH_LOG: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

pub(crate) fn report(message: &str) {
    if cfg!(debug_assertions) {
        eprintln!("{message}");
    }
    let Some(file) = CRASH_LOG.get() else { return };
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    append(file, &format!("[{stamp}] {message}\n"));
}

pub(super) fn install_crash_log(file: std::path::PathBuf) {
    let _ = CRASH_LOG.set(file.clone());
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        let thread = std::thread::current().name().unwrap_or("?").to_owned();
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let entry = format!("[{stamp}] поток {thread}: {info}\n{backtrace}\n\n");
        append(&file, &entry);

        let copied = crate::clipboard::copy(entry.clone());
        let prompt = if copied {
            "В приложении произошла непредвиденная ошибка.\nОтчёт об ошибке скопирован в буфер обмена.\n\nПерезапустить Aquilum?"
        } else {
            "В приложении произошла непредвиденная ошибка.\n\nПерезапустить Aquilum?"
        };

        if crate::native_dialog::confirm("Упс, приложение упало!", prompt) {
            crate::system::restart();
        }

        default(info);
    }));
}
