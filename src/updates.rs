use crate::{
    desktop::{self, State},
    update_paths as paths,
};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader},
    path::Path,
    process::Stdio,
    time::Duration,
};
use tauri::{AppHandle, Emitter};

type Result<T> = std::result::Result<T, String>;

pub fn lock_installation() -> Result<Option<File>> {
    let root = paths::root().map_err(desktop::err)?;
    let dir = root.join(paths::CONTROL);
    if let Err(error) = paths::directory(&dir) {
        if error.kind() == std::io::ErrorKind::PermissionDenied && !dir.exists() {
            return Ok(None);
        }
        return Err(desktop::err(error));
    }
    if paths::safe(&dir.join("transaction.json"), false).map_err(desktop::err)? {
        let recovered = invoke("--recover", &[]);
        if !recovered
            .as_ref()
            .is_ok_and(|v| v["status"] == "rolled_back" || v["status"] == "up_to_date")
        {
            return Err("Обновление требует восстановления через update-recovery.exe.".into());
        }
    }
    paths::safe(&dir.join("app.lock"), false).map_err(desktop::err)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("app.lock"))
        .map_err(desktop::err)?;
    fs2::FileExt::try_lock_exclusive(&lock).map_err(|_| "NEXORA уже запущена или обновляется")?;
    Ok(Some(lock))
}

pub fn probe_path() -> Result<std::path::PathBuf> {
    let dir = paths::root().map_err(desktop::err)?.join(paths::CONTROL);
    if !paths::safe(&dir, true).map_err(desktop::err)?
        || !paths::safe(&dir.join("transaction.json"), false).map_err(desktop::err)?
    {
        return Err("Отсутствует ожидающая проверка обновления.".into());
    }
    paths::safe(&dir.join("probe.sqlite3"), false).map_err(desktop::err)?;
    Ok(dir.join("probe.sqlite3"))
}

fn invoke(mode: &str, args: &[&str]) -> Result<Value> {
    let root = paths::root().map_err(desktop::err)?;
    let executable = root.join(if mode == "--recover" {
        paths::RECOVERY
    } else {
        paths::UPDATER
    });
    if !paths::safe(&executable, false).map_err(desktop::err)? {
        return Err("Обновлятор отсутствует. Для первого перехода воспользуйтесь Setup.".into());
    }
    let output = paths::command(&executable)
        .arg(mode)
        .args(args)
        .output()
        .map_err(desktop::err)?;
    serde_json::from_slice(&output.stdout)
        .map_err(|_| "Обновлятор вернул некорректный ответ.".into())
}

fn enabled(state: &State, key: &str, default: bool) -> bool {
    desktop::open(&state.path)
        .ok()
        .and_then(|db| desktop::setting(&db, key).ok().flatten())
        .map(|value| value == "1")
        .unwrap_or(default)
}

fn check(state: &State) -> Result<Value> {
    static CHECK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = CHECK.lock().map_err(desktop::err)?;
    invoke(
        "--check",
        if enabled(state, "updates_preview", false) {
            &["--preview"]
        } else {
            &[]
        },
    )
}

fn success(root: &Path) -> Option<Value> {
    let dir = root.join(paths::CONTROL);
    let path = dir.join("success.json");
    if !paths::safe(&dir, true).ok()?
        || !paths::safe(&path, false).ok()?
        || fs::metadata(&path).ok()?.len() > 32000
    {
        return None;
    }
    let value: Value = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
    if value["version"] != env!("CARGO_PKG_VERSION") {
        return None;
    }
    fs::remove_file(path).ok()?;
    Some(value)
}

fn background(app: AppHandle, state: State) {
    std::thread::spawn(move || {
        for (delay, key) in update_schedule() {
            std::thread::sleep(delay);
            if !enabled(&state, key, true) {
                continue;
            }
            if let Ok(value) = check(&state) {
                let _ = app.emit("nexora-update-result", value);
            }
        }
    });
}

fn update_schedule() -> impl Iterator<Item = (Duration, &'static str)> {
    std::iter::once((Duration::ZERO, "updates_start")).chain(std::iter::repeat((
        Duration::from_secs(6 * 60 * 60),
        "updates_background",
    )))
}

#[cfg(test)]
#[test]
fn startup_and_background_checks_use_independent_preferences() {
    let mut schedule = update_schedule();
    assert_eq!(schedule.next(), Some((Duration::ZERO, "updates_start")));
    for scheduled in schedule.take(3) {
        assert_eq!(
            scheduled,
            (Duration::from_secs(21600), "updates_background")
        );
    }
}

#[tauri::command]
pub async fn update_command(
    app: AppHandle,
    state: tauri::State<'_, State>,
    name: String,
    version: Option<String>,
) -> Result<Value> {
    let state = state.inner().clone();
    if name == "ready" && std::env::args().any(|arg| arg == "--update-probe") {
        let path = probe_path()?;
        let db = desktop::open(&path)?;
        db.check_integrity().map_err(desktop::err)?;
        let ready = path.with_file_name("probe.ready");
        paths::safe(&ready, false).map_err(desktop::err)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(ready)
            .and_then(|f| f.sync_all())
            .map_err(desktop::err)?;
        app.exit(0);
        return Ok(Value::Null);
    }
    if std::env::args().any(|arg| arg == "--update-probe") {
        return Err("Режим проверки новой версии.".into());
    }
    if name == "ready" {
        static STARTED: std::sync::Once = std::sync::Once::new();
        STARTED.call_once(|| background(app.clone(), state.clone()));
        return Ok(Value::Null);
    }
    if name == "install" || name == "repair" {
        let root = paths::root().map_err(desktop::err)?;
        let launcher = root.join(paths::UPDATER);
        if !paths::safe(&launcher, false).map_err(desktop::err)? {
            return Err("Обновлятор отсутствует.".into());
        }
        let options = desktop::open(&state.path)?;
        let mut command = paths::command(&launcher);
        command
            .arg(if name == "repair" {
                "--repair"
            } else {
                "--install"
            })
            .arg("--from-app")
            .stdout(Stdio::piped());
        if enabled(&state, "updates_preview", false) {
            command.arg("--preview");
        }
        if !enabled(&state, "ui_experimental_glass", true) {
            command.arg("--classic");
        }
        if enabled(&state, "ui_reduced_motion", false) {
            command.arg("--reduce-motion");
        }
        match desktop::setting(&options, "ui_effects")?.as_deref() {
            Some("minimal") => {
                command.arg("--minimal");
            }
            Some("high") => {
                command.arg("--high");
            }
            _ => {}
        }
        let mut child = command.spawn().map_err(desktop::err)?;
        let output = child
            .stdout
            .take()
            .ok_or("Не удалось подключиться к обновлятору")?;
        tauri::async_runtime::spawn_blocking(move || {
            let mut reader = BufReader::new(output);
            let mut line = String::new();
            if reader.read_line(&mut line).is_ok()
                && serde_json::from_str::<Value>(&line).is_ok_and(|v| v["status"] == "ready")
            {
                desktop::native::remember_widgets(&app, &state, None);
                if let Ok(_guard) = state.cloud.lock() {
                    app.exit(0);
                }
            }
            let _ = child.wait();
        });
        return Ok(json!({"status":"started"}));
    }
    desktop::blocking(move || match name.as_str() {
        "check" => check(&state),
        "status" => invoke("--status", &[]),
        "success" => Ok(json!(success(&paths::root().map_err(desktop::err)?))),
        "skip" => {
            let version = version
                .filter(|value| {
                    value.len() < 80
                        && value
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
                })
                .ok_or("Некорректная версия")?;
            desktop::open(&state.path)?
                .set_local_setting("updates_skipped", &version)
                .map_err(desktop::err)?;
            Ok(Value::Null)
        }
        _ => Err("Неизвестное действие обновлятора".into()),
    })
    .await
}
