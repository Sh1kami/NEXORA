#![cfg_attr(windows, windows_subsystem = "windows")]

#[path = "../updater/install.rs"]
mod install;
#[path = "../update_paths.rs"]
mod paths;
#[path = "../updater/release.rs"]
mod release;
#[cfg(windows)]
#[path = "../desktop/backdrop.rs"]
mod backdrop;

use serde_json::{json, Value};
use std::{
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{Emitter, Manager};

#[derive(Clone)]
struct Options {
    root: PathBuf,
    current: semver::Version,
    preview: bool,
    launch: bool,
    initiated_by_app: bool,
    switches: Vec<String>,
    package: Option<PathBuf>,
}

impl Options {
    fn from_args() -> Result<Self, String> {
        let mut switches = Vec::new();
        let mut package = None;
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            let arg = arg.into_string().map_err(|_| "Некорректный аргумент")?;
            match arg.as_str() {
                "--package" => package = Some(args.next().ok_or("Укажите папку пакета")?.into()),
                "--check" | "--install" | "--repair" | "--recover" | "--history" | "--status"
                | "--self-update" | "--apply" | "--verify-package" | "--preview" | "--from-app"
                | "--no-restart" | "--balanced" | "--minimal" | "--high" | "--classic"
                | "--reduce-motion" => switches.push(arg),
                _ => return Err("Неизвестный аргумент обновлятора".into()),
            }
        }
        let root = paths::root().map_err(|e| e.to_string())?;
        let current = install::installed_version(&root);
        Ok(Self {
            root,
            current,
            preview: switches.iter().any(|v| v == "--preview"),
            launch: !switches.iter().any(|v| v == "--no-restart"),
            initiated_by_app: switches.iter().any(|v| v == "--from-app"),
            switches,
            package,
        })
    }
    fn has(&self, name: &str) -> bool {
        self.switches.iter().any(|v| v == name)
    }
}

fn emit_stdout(value: Value) {
    let mut output = std::io::stdout().lock();
    let _ = writeln!(output, "{value}");
    let _ = output.flush();
}

fn report(error: &release::Failure) -> Value {
    json!({"status":error.status,"message":error.message,"retry_at":error.retry_at})
}

#[derive(Clone)]
struct Ui {
    options: Options,
    active: Arc<Mutex<Option<Arc<install::Job>>>>,
}

#[tauri::command]
fn updater_info(state: tauri::State<'_, Ui>) -> Value {
    let o = &state.options;
    let mut appearance = json!({});
    if let Ok(path) = paths::data(&o.root) {
        if let Ok(db) = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
            for key in ["ui_theme", "ui_background", "ui_window_opacity", "ui_glass_blur", "ui_backdrop_strength",
                "ui_glass_system_blur", "ui_experimental_glass", "ui_custom_from", "ui_custom_to", "ui_custom_surface", "ui_custom_accent", "ui_glow_color",
                "ui_neon", "ui_neon_animation", "ui_effects", "ui_reduced_motion", "ui_locale"] {
                if let Ok(value) = db.query_row("SELECT value FROM local_settings WHERE key=?1", [key], |row| row.get::<_, String>(0)) {
                    appearance[key] = json!(value);
                }
            }
        }
    }
    json!({"current_version": o.current, "preview": o.preview,
        "automatic":o.has("--install") || o.has("--repair") || o.has("--self-update"),
        "repair":o.has("--repair"),"classic":o.has("--classic")||appearance["ui_experimental_glass"]=="0",
        "reduced":o.has("--reduce-motion")||appearance["ui_reduced_motion"]=="1",
        "effects":if o.has("--minimal") {"minimal"} else if o.has("--high") {"high"} else {appearance["ui_effects"].as_str().filter(|value|matches!(*value,"minimal"|"balanced"|"high")).unwrap_or("balanced")},
        "appearance":appearance})
}

#[tauri::command]
async fn updater_backdrop(window: tauri::WebviewWindow, strength: u8) -> Result<(), String> {
    if strength > 100 { return Err("Некорректная интенсивность размытия".into()); }
    #[cfg(windows)]
    {
        let set_window = window.clone();
        let (reply,result)=std::sync::mpsc::sync_channel(1);
        window.run_on_main_thread(move || {
            let _ = reply.send(backdrop::set(&set_window,strength));
        }).map_err(|error| error.to_string())?;
        tauri::async_runtime::spawn_blocking(move||result.recv_timeout(std::time::Duration::from_secs(3)).map_err(|error|error.to_string()))
            .await.map_err(|error|error.to_string())???;
    }
    Ok(())
}

#[tauri::command]
async fn updater_check(state: tauri::State<'_, Ui>) -> Result<Value, String> {
    let o = state.options.clone();
    tauri::async_runtime::spawn_blocking(move || release::check(&o))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn updater_install(
    app: tauri::AppHandle,
    state: tauri::State<'_, Ui>,
    repair: bool,
) -> Result<Value, String> {
    let state = state.inner().clone();
    if !is_recovery() {
        let exe = state.options.root.join(paths::RECOVERY);
        if !paths::safe(&exe, false).map_err(|e| e.to_string())? {
            return Err("Отсутствует компонент восстановления.".into());
        }
        let mut command = paths::command(&exe);
        command
            .args(&state.options.switches)
            .arg(if repair { "--repair" } else { "--install" });
        command.spawn().map_err(|e| e.to_string())?;
        app.exit(0);
        return Ok(json!({"status":"started"}));
    }
    let job = Arc::new(install::Job::default());
    {
        let mut running = state.active.lock().map_err(|e| e.to_string())?;
        if running.is_some() {
            return Err("Обновление уже выполняется".into());
        }
        *running = Some(job.clone());
    }
    let active = state.active.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        install::run(&state.options, repair, &job, |value| {
            if value["stage"] == "waiting" && state.options.initiated_by_app {
                emit_stdout(json!({"status":"ready"}));
            }
            let _ = app.emit("updater-progress", value);
        })
        .unwrap_or_else(|error| report(&error))
    })
    .await;
    if let Ok(mut running) = active.lock() {
        *running = None;
    }
    result.map_err(|e| e.to_string())
}

#[tauri::command]
fn updater_cancel(state: tauri::State<'_, Ui>) {
    if let Ok(active) = state.active.lock() {
        if let Some(job) = &*active {
            job.cancel();
        }
    }
}

#[tauri::command]
fn updater_close(window: tauri::WebviewWindow, state: tauri::State<'_, Ui>) {
    if state.active.lock().is_ok_and(|job| job.is_none()) {
        let _ = window.close();
    }
}

#[tauri::command]
fn updater_drag(window: tauri::WebviewWindow) {
    let _ = window.start_dragging();
}

fn main() {
    paths::initialize_transparent_webview();
    let result = real_main();
    if let Err(error) = result {
        emit_stdout(json!({"status":"error","message":error}));
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    let options = Options::from_args()?;
    if options.has("--verify-package") {
        let result = release::verify_local_package(&options);
        match result {
            Ok(version) => emit_stdout(json!({"status":"verified","version":version})),
            Err(error) => {
                emit_stdout(report(&error));
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let recovery = is_recovery();
    if !recovery {
        let _ = install::refresh_recovery(&options.root);
    }
    if options.has("--check") {
        emit_stdout(release::check(&options));
        return Ok(());
    }
    if options.has("--status") || options.has("--history") {
        emit_stdout(install::status(&options.root));
        return Ok(());
    }
    if options.has("--recover") {
        let value = install::recover(&options.root).map_err(|e| e.to_string())?;
        emit_stdout(value);
        return Ok(());
    }
    if options.has("--apply") {
        if !recovery || options.package.is_none() {
            return Err("Локальный пакет запускается через компонент восстановления".into());
        }
        let job = install::Job::default();
        match install::run(&options, options.has("--repair"), &job, emit_stdout) {
            Ok(value) => emit_stdout(value),
            Err(error) => {
                emit_stdout(report(&error));
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    if !recovery
        && (options.has("--install") || options.has("--repair") || options.has("--self-update"))
    {
        let exe = options.root.join(paths::RECOVERY);
        if !paths::safe(&exe, false).map_err(|e| e.to_string())? {
            return Err("Отсутствует компонент восстановления. Воспользуйтесь Setup.".into());
        }
        return paths::command(&exe)
            .args(std::env::args_os().skip(1))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string());
    }
    if recovery
        && options
            .root
            .join(paths::CONTROL)
            .join("transaction.json")
            .is_file()
    {
        install::recover(&options.root).map_err(|e| e.to_string())?;
    }
    let state = Ui {
        options,
        active: Arc::new(Mutex::new(None)),
    };
    tauri::Builder::default()
        .manage(state)
        .setup(|app| {
            let window = paths::auxiliary(app, "updater", "index.html?view=updater".into())
                .title("NEXORA Updater")
                .inner_size(540., 530.)
                .min_inner_size(420., 415.)
                .build()?;
            paths::show_auxiliary(&window)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(windows)]
            if matches!(event, tauri::WindowEvent::Destroyed) {
                backdrop::remove(window.label());
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Ui>();
                if let Ok(active) = state.active.lock() {
                    if let Some(job) = &*active {
                        job.cancel();
                        api.prevent_close();
                    }
                };
            }
        })
        .invoke_handler(tauri::generate_handler![
            updater_info,
            updater_backdrop,
            updater_check,
            updater_install,
            updater_cancel,
            updater_close,
            updater_drag
        ])
        .run(tauri::generate_context!())
        .map_err(|e| e.to_string())
}

fn is_recovery() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
        })
        .as_deref()
        == Some(paths::RECOVERY)
}
