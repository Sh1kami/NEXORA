use nexora::Ledger;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

pub mod actions;
mod admin_panel;
pub mod assistant;
pub mod speech;
pub mod google_drive;
pub mod legal;
pub mod media;
pub mod native;
pub mod vexora;

type Result<T> = std::result::Result<T, String>;

#[derive(Clone)]
pub struct State {
    pub path: PathBuf,
    pub started: i64,
    pub cloud: Arc<Mutex<()>>,
    pub game: Arc<std::sync::atomic::AtomicBool>,
}

pub fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[tauri::command]
pub fn app_details() -> Result<Value> {
    let exe = std::env::current_exe().map_err(err)?;
    let installed = exe
        .parent()
        .is_some_and(|folder| folder.join("nexora-installed").is_file());
    Ok(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "revision": option_env!("NEXORA_BUILD_REVISION").filter(|value| !value.is_empty()),
        "builtAt": option_env!("NEXORA_BUILT_AT"),
        "architecture": std::env::consts::ARCH,
        "installed": installed,
    }))
}

#[tauri::command]
pub fn project_link(page: &str, job: Option<String>) -> Result<()> {
    if page=="farm-suggestion" {
        let job=job.as_deref().map(str::trim).filter(|value|!value.is_empty()&&value.chars().count()<=128).ok_or("Проверьте название работы")?;
        let mut url=reqwest::Url::parse("https://github.com/Sh1kami/NEXORA/issues/new").map_err(err)?;
        url.query_pairs_mut().append_pair("title",&format!("Автоучёт работы: {job}"))
            .append_pair("body",&format!("Работа: {job}\nСервер Majestic RP:\n\nОпишите последовательность действий, экран отчёта и начисление денег.\n\nПрикрепите скриншоты всех окон задания, завершения и выплат. Укажите, какие суммы приходят на наличные и банковский счёт.\n\nДополнительные сведения:") );
        return assistant::open_browser(url.as_str());
    }
    let link = match page {
        "website" => "https://sh1kami.github.io/NEXORA/",
        "downloads" => "https://sh1kami.github.io/NEXORA/#download",
        "project" => "https://github.com/Sh1kami/NEXORA",
        "developer" => "https://github.com/Sh1kami",
        "changes" => "https://github.com/Sh1kami/NEXORA/releases",
        "issues" => "https://github.com/Sh1kami/NEXORA/issues/new",
        "suggestion" => "https://github.com/Sh1kami/NEXORA/issues/new?title=Feature%20request%3A%20",
        "support" => "https://sh1kami.github.io/NEXORA/#supporters",
        _ => return Err("Неизвестная ссылка проекта".into()),
    };
    assistant::open_browser(link)
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64)
}

pub fn data_path() -> std::io::Result<PathBuf> {
    let executable = std::env::current_exe()?;
    let directory = executable.parent().unwrap_or(Path::new("."));
    let portable = directory.join("nexora-data");
    if !directory.join("nexora-installed").is_file() {
        let probe = portable.join(format!(".write-test-{}", uuid::Uuid::new_v4()));
        let result = std::fs::create_dir_all(&portable).and_then(|()| {
            let file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&probe)?;
            drop(file);
            std::fs::remove_file(probe)
        });
        match result {
            Ok(()) => return Ok(portable.join("ledger.sqlite3")),
            Err(error)
                if error.kind() == std::io::ErrorKind::PermissionDenied && !portable.exists() =>
            {
                ()
            }
            Err(error) => return Err(error),
        }
    }
    let root = std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("Nexora");
    std::fs::create_dir_all(&root)?;
    Ok(root.join("ledger.sqlite3"))
}

pub async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(err)?
}

pub fn open(path: &Path) -> Result<Ledger> {
    if nexora::recovery_pending(path) {
        return Err("Предыдущее восстановление базы было прервано".into());
    }
    Ledger::open(path).map_err(err)
}

pub fn setting(ledger: &Ledger, key: &str) -> Result<Option<String>> {
    ledger.local_setting(key).map_err(err)
}

pub fn endpoint(ledger: &Ledger) -> Result<Option<String>> {
    if let Some(value) = setting(ledger, "cloud_endpoint_override")?.filter(|v| !v.is_empty()) {
        return nexora::cloud::parse_endpoint(&value)
            .map(|v| Some(v.to_string()))
            .map_err(err);
    }
    if let Some(profile) = ledger.cloud_profile().map_err(err)? {
        return Ok(Some(profile.endpoint));
    }
    option_env!("NEXORA_CLOUD_ENDPOINT")
        .filter(|v| !v.trim().is_empty())
        .map(|value| {
            nexora::cloud::parse_endpoint(value)
                .map(|v| v.to_string())
                .map_err(err)
        })
        .transpose()
}

pub fn precise(value: &mut Value) {
    match value {
        Value::Number(n)
            if n.as_i64()
                .is_some_and(|i| i.unsigned_abs() > 9_007_199_254_740_991)
                || n.as_u64().is_some_and(|i| i > 9_007_199_254_740_991)
                || (!n.is_i64() && !n.is_u64() && n.to_string().parse::<i128>().is_ok()) =>
        {
            *value = Value::String(n.to_string());
        }
        Value::Object(map) => map.values_mut().for_each(precise),
        Value::Array(rows) => rows.iter_mut().for_each(precise),
        _ => {}
    }
}

pub fn farm_needs_confirmation(
    ledger: &Ledger,
    session: &nexora::FarmSession,
    started: i64,
) -> bool {
    if session.state != nexora::FarmState::Running || session.transition_at >= started {
        return false;
    }
    let checkpoint = setting(ledger, &format!("farm_checkpoint/{}", session.id))
        .ok()
        .flatten()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(session.transition_at);
    started.saturating_sub(checkpoint) > 35
}

#[tauri::command]
pub async fn bootstrap(state: tauri::State<'_, State>) -> Result<Value> {
    let path = state.path.clone();
    blocking(move || {
        if nexora::recovery_pending(&path) {
            return Ok(json!({"recovery":"Предыдущее восстановление базы было прервано","recoveryWritable":true,"backups":nexora::recovery_backups(&path)}));
        }
        let ledger = match Ledger::open(&path).and_then(|ledger| {ledger.check_integrity()?;Ok(ledger)}) {
            Ok(ledger) => ledger,
            Err(error) => {
                let writable=matches!(error,nexora::Error::Integrity) || matches!(&error,
                    nexora::Error::Sqlite(rusqlite::Error::SqliteFailure(code,_)) if matches!(code.code,
                        rusqlite::ErrorCode::DatabaseCorrupt|rusqlite::ErrorCode::NotADatabase));
                return Ok(json!({"recovery":err(error),"recoveryWritable":writable,"backups":nexora::recovery_backups(&path)}));
            }
        };
        let profile = ledger.cloud_profile().map_err(err)?;
        Ok(json!({
            "locale": setting(&ledger, "ui_locale")?, "server": ledger.active_server().map_err(err)?,
            "nickname": profile.as_ref().map(|p|p.nickname.clone()).or(setting(&ledger,"profile_nickname")?),
            "cloudAvailable": endpoint(&ledger).ok().flatten().is_some(),
            "cloudPromptDismissed": setting(&ledger, "cloud_prompt_dismissed")?.as_deref() == Some("1"),
            "cloudActive": profile.is_some() && setting(&ledger, "cloud_disabled")?.as_deref() != Some("1"),
        }))
    }).await
}

#[tauri::command]
pub async fn workspace(state: tauri::State<'_, State>) -> Result<Value> {
    let state = state.inner().clone();
    blocking(move || {
        let ledger = open(&state.path)?;
        let server = ledger.active_server().map_err(err)?.ok_or("Выберите сервер")?;
        let clock = now();
        let day = clock.div_euclid(86_400);
        let accounts = ledger.accounts(&server).map_err(err)?;
        let capital: i128 = accounts.iter().map(|a| i128::from(a.balance)).sum();
        let available: i128 = accounts.iter().filter(|a|a.available).map(|a|i128::from(a.balance)).sum();
        let days=ledger.timeline(&server,day-29,day).map_err(err)?;
        let mut goals=Vec::new();
        for goal in ledger.goals(&server).map_err(err)? {
            let mut value=serde_json::to_value(&goal).map_err(err)?;
            value["forecast"]=json!(nexora::goal_forecast(goal.price,available,&days));
            goals.push(value);
        }
        let mut assets = Vec::new();
        for asset in ledger.rental_assets(&server).map_err(err)? {
            let rentals = ledger.rentals(&server, &asset.id).map_err(err)?;
            assets.push(json!({"asset": asset, "rentals": rentals}));
        }
        let profile = ledger.cloud_profile().map_err(err)?;
        let mut farm=Vec::new();
        for session in ledger.farm_sessions(&server,clock).map_err(err)? {
            let mut data=serde_json::to_value(&session).map_err(err)?;
            data["needsConfirmation"]=json!(farm_needs_confirmation(&ledger,&session,state.started));
            farm.push(data);
        }
        let mut result = json!({
            "server":server,"nickname":profile.as_ref().map(|p|p.nickname.clone()).or(setting(&ledger,"profile_nickname")?),
            "staticIdentity":ledger.static_status(&server).map_err(err)?,
            "accounts":accounts,"archived":ledger.archived_accounts(&server).map_err(err)?,
            "capital":capital,"available":available,
            "deposits":ledger.deposits(&server).map_err(err)?,
            "goals":goals,"stock":ledger.stock_products(&server).map_err(err)?,
            "trades":ledger.trades(&server).map_err(err)?,"trade":ledger.trade_projection(&server).map_err(err)?,
            "farm":farm,"assets":assets,
            "days":days,
            "achievements":ledger.achievements(&server,clock).map_err(err)?,
            "lastReconciliation":ledger.last_reconciliation(&server).map_err(err)?,
            "game":state.game.load(std::sync::atomic::Ordering::Relaxed),
            "advanced":setting(&ledger,"ui_advanced")?.as_deref()==Some("1"),
            "lastAccount":setting(&ledger,"last_operation_account")?,
            "favoriteFarm":setting(&ledger,"favorite_farm")?,
            "farmWidget":native::farm_widget_enabled(&ledger),
            "farmCaptureReady":farm_capture::hud_configured(&ledger,&server,setting(&ledger,"favorite_farm")?.as_deref().unwrap_or("")).unwrap_or(false),
            "templates":setting(&ledger,&format!("expense_templates/{server}"))?.and_then(|value|serde_json::from_str::<Value>(&value).ok()).unwrap_or(json!([])),
            "cloudActive":profile.is_some() && setting(&ledger,"cloud_disabled")?.as_deref()!=Some("1"),
        });
        precise(&mut result);
        Ok(result)
    }).await
}

#[tauri::command]
pub async fn history(
    state: tauri::State<'_, State>,
    kind: Option<i64>,
    query: Option<String>,
    offset: Option<u32>,
    sort: Option<String>,
) -> Result<Value> {
    let path = state.path.clone();
    blocking(move || {
        let ledger = open(&path)?;
        let server = ledger
            .active_server()
            .map_err(err)?
            .ok_or("Выберите сервер")?;
        let order = match sort.as_deref() {
            Some("oldest") => nexora::HistoryOrder::Oldest,
            Some("amount") => nexora::HistoryOrder::Amount,
            _ => nexora::HistoryOrder::Newest,
        };
        let rows = ledger
            .history_page(
                &server,
                kind.filter(|kind| (0..=11).contains(kind)).unwrap_or(0) as u8,
                order,
                query.as_deref().unwrap_or(""),
                51,
                offset.unwrap_or(0),
            )
            .map_err(err)?;
        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let detail = ledger.stock_history_description(&server, &row.category, &row.comment);
            let mut value = serde_json::to_value(&row).map_err(err)?;
            if let Some(detail) = detail {
                value["comment"] = Value::String(detail);
            }
            precise(&mut value);
            items.push(value);
        }
        Ok(json!(items))
    })
    .await
}
#[cfg(windows)]
pub(crate) mod backdrop;
#[cfg(windows)]
mod ollama_backend;
#[cfg(windows)]
pub mod farm_capture;
