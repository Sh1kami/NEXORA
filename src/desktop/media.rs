use super::{blocking, endpoint, err, open, precise, setting, Result, State};
use base64::{engine::general_purpose::STANDARD, Engine};
use nexora::Ledger;
use serde_json::{json, Value};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Emitter};

pub fn finish_local_reset(path: &Path) -> std::io::Result<()> {
    use std::{fs, io};
    let marker = path.with_extension("reset-pending");
    if !marker.is_file() {
        return Ok(());
    }
    let root = path.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid data directory"))?;
    if path.file_name().and_then(|name| name.to_str()) != Some("ledger.sqlite3") {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid data file"));
    }
    for name in ["ledger.sqlite3", "ledger.sqlite3-wal", "ledger.sqlite3-shm", "ledger.sqlite3-journal",
        "ledger.recovery-pending", "ledger.recovery-lock", "legal-library.sqlite3", "legal-library.sqlite3-wal",
        "legal-library.sqlite3-shm", "legal-library.sqlite3-journal", "ledger.sync-lock", "images", "backups", "recovery"] {
        let target = root.join(name);
        match fs::symlink_metadata(&target) {
            Ok(meta) if meta.file_type().is_symlink() => {
                if meta.is_dir() { fs::remove_dir(target)?; } else { fs::remove_file(target)?; }
            }
            Ok(meta) if meta.is_dir() => fs::remove_dir_all(target)?,
            Ok(_) => fs::remove_file(target)?,
            Err(error) if error.kind()==io::ErrorKind::NotFound => (),
            Err(error) => return Err(error),
        }
    }
    fs::remove_file(marker)
}

fn schedule_local_reset(path: &Path) -> Result<()> {
    std::fs::OpenOptions::new().create(true).truncate(true).write(true)
        .open(path.with_extension("reset-pending")).and_then(|file| file.sync_all()).map_err(err)
}

#[cfg(test)]
#[test]
fn local_reset_requires_marker_and_only_removes_application_data() -> std::io::Result<()> {
    let root = std::env::temp_dir().join(format!("nexora-reset-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&root)?;
    let database = root.join("ledger.sqlite3");
    std::fs::write(&database, b"ledger")?;
    std::fs::write(root.join("unrelated.txt"), b"keep")?;
    std::fs::create_dir(root.join("images"))?;
    std::fs::write(root.join("images").join("photo.png"), b"photo")?;
    finish_local_reset(&database)?;
    assert!(database.exists());
    schedule_local_reset(&database).map_err(std::io::Error::other)?;
    finish_local_reset(&database)?;
    assert!(!database.exists());
    assert!(!root.join("images").exists());
    assert!(!database.with_extension("reset-pending").exists());
    assert!(root.join("unrelated.txt").is_file());
    std::fs::remove_file(root.join("unrelated.txt"))?;
    std::fs::remove_dir(root)
}

fn session_error(error: &nexora::cloud::CloudError) -> &'static str {
    use nexora::cloud::CloudError::*;
    match error {
        Network | Busy | Quota | AiIdentityUnavailable => "offline",
        GoogleRequired | GoogleMismatch | GoogleProfileMissing | GoogleAlreadyLinked | Unauthorized => "signin",
        _ => "unconfirmed",
    }
}

/// Stable, non-sensitive failure categories for UI diagnostics. Never return
/// credentials, account identifiers, response bodies, or raw backend errors.
pub(super) fn session_reason(error: &nexora::cloud::CloudError) -> &'static str {
    use nexora::cloud::CloudError::*;
    match error {
        Network => "cloud_network",
        Busy | Quota => "cloud_busy",
        RequiresLogin | InvalidEndpoint | NotInitialized => "cloud_configuration",
        GoogleRequired => "google_required",
        GoogleMismatch => "google_mismatch",
        GoogleProfileMissing => "profile_missing",
        GoogleAlreadyLinked => "google_already_linked",
        Unauthorized | Credential => "profile_key",
        AiIdentityUnavailable => "google_unavailable",
        _ => "cloud_unconfirmed",
    }
}

fn google_session_error(error: &str) -> &'static str {
    if error.contains("недоступен") || error.contains("подключиться к Google") { "offline" }
    else if error.contains("Войдите в Google") || error.contains("Google отклонил вход") || error.contains("Повторно подключите Google") || error.contains("Google не подтвердил личность") { "signin" }
    else { "unconfirmed" }
}

fn cloud_session(ledger: &Ledger) -> Result<Value> {
    if setting(ledger, "cloud_disabled")?.as_deref() == Some("1") ||
        ledger.cloud_profile().map_err(err)?.is_none() { return Ok(json!({"state":"local"})); }
    let (result, reason) = match super::google_drive::ensure_identity_token(ledger) {
        Err(error) => {
            let state=google_session_error(&error);
            let reason=match state {
                "signin" => "google_reauth", "offline" => "google_unavailable",
                _ => "google_unconfirmed",
            };
            (state, Some(reason))
        }
        Ok(()) => match ledger.verify_online_session() {
            Ok(()) => ("online", None),
            Err(error) => (session_error(&error), Some(session_reason(&error))),
        },
    };
    // Owner is already exposed to the local UI via authenticated profile status.
    // Bind this value to the verified session while the cloud lock is held.
    if result == "online" {
        return Ok(json!({"state":result,"reason":reason,"owner":ledger.cloud_profile().map_err(err)?.and_then(|profile|profile.owner)}));
    }
    Ok(json!({"state":result,"reason":reason}))
}

#[cfg(all(test, windows))]
#[test]
fn unverified_session_preserves_local_data_and_staged_profile() -> Result<()> {
    let ledger=Ledger::open(":memory:").map_err(err)?;
    let asset=ledger.add_rental_asset("QA","Synthetic asset","QA",123).map_err(err)?;
    assert_eq!(cloud_session(&ledger)?["state"],"local");
    ledger.stage_cloud_profile("https://script.google.com/macros/s/qa/exec","QA_Player","QA").map_err(err)?;
    assert_eq!(cloud_session(&ledger)?["state"],"signin");
    assert!(ledger.cloud_profile().map_err(err)?.is_some());
    assert_eq!(ledger.rental_assets("QA").map_err(err)?[0].id,asset);
    Ok(())
}

#[cfg(test)]
#[test]
fn cloud_session_failures_do_not_claim_authentication() {
    use nexora::cloud::CloudError::*;
    assert_eq!(session_error(&Network), "offline");
    assert_eq!(session_error(&Busy), "offline");
    assert_eq!(session_error(&GoogleMismatch), "signin");
    assert_eq!(session_error(&GoogleRequired), "signin");
    assert_eq!(session_error(&InvalidResponse), "unconfirmed");
    assert_eq!(session_reason(&GoogleRequired), "google_required");
    assert_eq!(session_reason(&GoogleMismatch), "google_mismatch");
    assert_eq!(session_reason(&Unauthorized), "profile_key");
    assert_eq!(session_reason(&Network), "cloud_network");
    assert_eq!(session_reason(&Quota), "cloud_busy");
    assert_eq!(session_reason(&InvalidResponse), "cloud_unconfirmed");
    assert_eq!(google_session_error("Google недоступен. Локальный режим остаётся доступен."), "offline");
    assert_eq!(google_session_error("Google отклонил вход. Войдите в аккаунт снова."), "signin");
    assert_eq!(google_session_error("Некорректный ответ Google"), "unconfirmed");
    assert_eq!(google_session_error("Google не подтвердил обновление входа. Повторите проверку позже."), "unconfirmed");
    assert_eq!(google_session_error("Google обновил разрешение без подтверждения личности. Повторите проверку позже."), "unconfirmed");
}

pub fn sync(state: &State, background: bool) -> Result<Value> {
    let _guard = if background {
        match state.cloud.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(Value::Null),
            Err(error) => return Err(err(error)),
        }
    } else {
        state.cloud.lock().map_err(err)?
    };
    let _file = sync_lock(&state.path)?;
    let mut ledger = open(&state.path)?;
    if setting(&ledger, "cloud_disabled")?.as_deref() != Some("1")
        && ledger.cloud_profile().map_err(err)?.is_some()
    {
        super::google_drive::ensure_identity_token(&ledger)?;
        return ledger.sync_once().map(|status| json!(status)).map_err(err);
    }
    Ok(Value::Null)
}

fn sync_lock(path: &Path) -> Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).write(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    options
        .open(path.with_extension("sync-lock"))
        .map_err(|_| "Синхронизация уже выполняется".into())
}

#[tauri::command]
pub async fn cloud(
    app: AppHandle,
    state: tauri::State<'_, State>,
    name: String,
    data: Value,
) -> Result<Value> {
    let state = state.inner().clone();
    blocking(move || {
        if name=="sync" {
            let status=match sync(&state,false) {
                Ok(status)=>status,
                Err(error)=>{let _=app.emit("nexora-cloud-session-invalid",());return Err(error);}
            };
            if status["refreshed"].as_bool()==Some(true) {
                let _=app.emit("nexora-refresh",());
                let _=app.emit("nexora-photo-refresh",());
            }
            return Ok(status);
        }
        let _access_hold=matches!(name.as_str(),"disable"|"endpoint"|"restore"|"rotate")
            .then(||super::vexora::suspend_access(&app));
        let _guard=state.cloud.lock().map_err(err)?;
        let _file=sync_lock(&state.path)?;
        let mut ledger=open(&state.path)?;
        if matches!(name.as_str(),"enable"|"restore"|"rotate"|"resolve"|"privacy"|"privacy-review"|"directory"|"public-static"|"static-identity"|"google-profile-status"|"public-image"|
            "shared-list"|"shared-notifications"|"shared-create"|"shared-invite"|"shared-join"|"shared-respond"|"shared-contribute"|"identity-style")
            || (name=="rename"&&ledger.cloud_profile().map_err(err)?.is_some()) {
            super::google_drive::ensure_identity_token(&ledger)?;
        }
        let get=|key|data[key].as_str().unwrap_or("");
        let result=match name.as_str() {
            "session" => cloud_session(&ledger)?,
            "status" => {
                let profile=ledger.cloud_profile().map_err(err)?;
                json!({"connected":profile.as_ref().is_some_and(|p|p.owner.is_some()),
                    "owner":profile.as_ref().and_then(|p|p.owner),
                    "profileEndpoint":profile.as_ref().map(|p|p.endpoint.as_str()),
                    "staged":profile.is_some(),"available":endpoint(&ledger)?.is_some(),"endpoint":endpoint(&ledger)?,
                    "enabled":setting(&ledger,"cloud_disabled")?.as_deref()!=Some("1"),
                    "status":ledger.sync_status().map_err(err)?,
                    "conflicts":ledger.cloud_conflicts().map_err(err)?,
                    "stockRejections":ledger.stock_sync_rejections().map_err(err)?})
            }
            "enable" => {
                if ledger.cloud_profile().map_err(err)?.is_none() {
                    let url=endpoint(&ledger)?.ok_or("Облачный сервис не настроен")?;
                    ledger.ensure_new_google_profile(&url).map_err(err)?;
                    let nick=setting(&ledger,"profile_nickname")?.ok_or("Укажите игровой никнейм")?;
                    let server=ledger.active_server().map_err(err)?.ok_or("Выберите сервер")?;
                    let static_status=ledger.static_status(&server).map_err(err)?;
                    if static_status.id.is_none()||matches!(static_status.state,nexora::cloud_static::StaticState::Conflict|nexora::cloud_static::StaticState::Unconfirmed){
                        return Err("Подтвердите игровой статик в профиле перед подключением нового облачного аккаунта".into());
                    }
                    ledger.stage_cloud_profile(&url,&nick,&server).map_err(err)?;
                }
                ledger.set_local_setting("cloud_disabled","0").map_err(err)?;
                json!(ledger.sync_once().map_err(err)?)
            }
            "disable" => { ledger.set_local_setting("cloud_disabled","1").map_err(err)?; Value::Null }
            "endpoint" => {
                let value=get("endpoint").trim();
                if !value.is_empty() {
                    let url=nexora::cloud::parse_endpoint(value).map_err(err)?;
                    if option_env!("NEXORA_ALLOW_QA_ENDPOINT_OVERRIDE")!=Some("1")&&!option_env!("NEXORA_CLOUD_ENDPOINT").is_some_and(|configured|configured.trim()==url.as_str()){
                        return Err("Адрес облака задаётся при сборке NEXORA".into());
                    }
                    if ledger.cloud_profile().map_err(err)?.is_some() { ledger.change_cloud_endpoint(url.as_str()).map_err(err)?; }
                    ledger.set_local_setting("cloud_endpoint_override",url.as_str()).map_err(err)?;
                } else {
                    ledger.set_local_setting("cloud_endpoint_override","").map_err(err)?;
                }
                Value::Null
            }
            "restore" => {
                let path=pick(false,"Файл восстановления","nexora-profile")?;
                let code=zeroize::Zeroizing::new(get("code").to_owned());
                ledger.restore_cloud_profile(&path,&code).map_err(err)?;
                ledger.set_local_setting("cloud_disabled","0").map_err(err)?;
                let attempted=ledger.sync_once();
                json!({"synced":attempted.is_ok()})
            }
            "recovery-export" => {
                let path=pick(true,"Файл восстановления","nexora-profile")?;
                json!(ledger.save_cloud_recovery(&path).map_err(err)?.as_str())
            }
            "rotate" => { ledger.rotate_cloud_key().map_err(err)?; Value::Null }
            "rename" => { ledger.rename_profile(get("nickname")).map_err(err)?; Value::Null }
            "resolve" => {
                let conflict=ledger.cloud_conflicts().map_err(err)?.into_iter()
                    .find(|item| item.id==get("id") && item.entity==get("entity")).ok_or("Конфликт уже обработан")?;
                ledger.resolve_cloud_conflict(&conflict,data["local"].as_bool().unwrap_or(false)).map_err(err)?;
                Value::Null
            }
            "dismiss-stock" => { ledger.dismiss_stock_sync_rejection(get("id")).map_err(err)?; Value::Null }
            "privacy-review" => {
                require_cloud(&ledger)?;
                // Existing cloud mutex and native sync lock are still held; check
                // expected identity before any public_privacy request is made.
                require_privacy_review_owner(&data, ledger.cloud_profile().map_err(err)?.and_then(|profile|profile.owner))?;
                let desired = data.get("options").map(require_full_privacy).transpose()?;
                let expected = data.get("expectedOptions").map(require_full_privacy).transpose()?;
                if desired.is_some() != expected.is_some() { return Err("Invalid privacy review request".into()); }
                let current = normalize_review_privacy(ledger.public_privacy(None).map_err(err)?)?;
                if let (Some(desired), Some(expected)) = (desired, expected) {
                    if current != expected { return Err("Privacy options changed".into()); }
                    if current != desired {
                        let receipt = ledger.public_privacy(Some(desired.clone())).map_err(err)?;
                        if receipt != desired { return Err("Privacy save unconfirmed".into()); }
                        let readback = normalize_review_privacy(ledger.public_privacy(None).map_err(err)?)?;
                        if readback != desired { return Err("Privacy save unconfirmed".into()); }
                        return Ok(json!({"options":readback}));
                    }
                }
                return Ok(json!({"options":current}));
            }
            "privacy" => {
                require_cloud(&ledger)?;
                let options=if data["options"].is_null() {None} else {Some(serde_json::from_value(data["options"].clone()).map_err(err)?)};
                json!(ledger.public_privacy(options).map_err(err)?)
            }
            "directory" => {
                require_cloud(&ledger)?;
                json!(ledger.public_directory(data["metric"].as_str(),get("server"),get("period"),
                    data["offset"].as_u64().unwrap_or(0).min(100000) as usize).map_err(err)?)
            }
            "shared-list"|"shared-notifications"|"shared-create"|"shared-invite"|"shared-join"|"shared-respond"|"shared-contribute" => {
                require_cloud(&ledger)?;
                ledger.shared_goal_action(&name,&data).map_err(err)?
            }
            "google-profile-status"=>{
                let url=endpoint(&ledger)?.ok_or("Облачный сервис не настроен")?;
                json!({"existing":ledger.google_profile_exists(&url).map_err(err)?})
            }
            "static-identity"=>{
                require_cloud(&ledger)?;
                let server=data["server"].as_str().map(str::to_owned).or(ledger.active_server().map_err(err)?).ok_or("Выберите сервер")?;
                json!(ledger.refresh_static_identity(&server).map_err(err)?)
            }
            "public-static" => {
                require_cloud(&ledger)?;
                let update = match data.get("staticId") {
                    None => None,
                    Some(Value::Null) => Some(None),
                    Some(value) => {
                        let digits = value.as_str().unwrap_or("");
                        if digits.is_empty() || digits.len() > 12 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                            return Err("Укажите от 1 до 12 цифр игрового статика".into());
                        }
                        Some(Some(digits))
                    }
                };
                json!(ledger.public_static(update).map_err(err)?)
            }
            "admin-panel-status"|"admin-panel-launch" => {
                super::admin_panel::action(&app,&ledger,&name,&data)?
            }
            "identity-style" => {
                require_cloud(&ledger)?;
                let fields=data.as_object().ok_or("Некорректные настройки оформления")?;
                if fields.keys().any(|key|key!="style"){return Err("Некорректные настройки оформления".into());}
                let update=match fields.get("style"){
                    None=>None,
                    Some(Value::Null)=>Some(None),
                    Some(value)=>Some(Some(serde_json::from_value::<nexora::cloud::IdentityStyle>(value.clone()).map_err(err)?)),
                };
                json!(ledger.identity_style(update).map_err(err)?)
            }
            "public-image" => {
                require_cloud(&ledger)?;
                let bytes=ledger.public_goal_image(get("nickname"),uuid::Uuid::parse_str(get("id")).map_err(err)?).map_err(err)?;
                image_url(nexora::photos::decode(&bytes).map_err(err)?,720)?
            }
            _=>return Err("Неизвестное действие облака".into()),
        };
        if matches!(name.as_str(),"enable"|"restore"|"resolve"|"disable") { let _=app.emit("nexora-refresh",()); }
        Ok(result)
    }).await
}

const REVIEW_PRIVACY_KEYS: [&str; 13] = ["capital", "available", "earnings", "expense", "farm", "hourly", "trade", "goals", "achievements", "farmSeconds", "lastWork", "lastSync", "goalProgress"];

fn require_privacy_review_owner(data: &Value, current: Option<uuid::Uuid>) -> Result<()> {
    let expected = data["expectedOwner"].as_str()
        .and_then(|value| uuid::Uuid::parse_str(value).ok());
    if expected.is_none() || current != expected {
        return Err("Privacy review profile changed".into());
    }
    Ok(())
}

fn require_full_privacy(value: &Value) -> Result<nexora::cloud::Privacy> {
    let options: nexora::cloud::Privacy = serde_json::from_value(value.clone()).map_err(err)?;
    if options.len() != REVIEW_PRIVACY_KEYS.len() || REVIEW_PRIVACY_KEYS.iter().any(|key| !options.contains_key(*key)) {
        return Err("Invalid privacy options".into());
    }
    Ok(options)
}

fn normalize_review_privacy(options: nexora::cloud::Privacy) -> Result<nexora::cloud::Privacy> {
    if options.keys().any(|key| !REVIEW_PRIVACY_KEYS.contains(&key.as_str())) {
        return Err("Invalid privacy response".into());
    }
    Ok(REVIEW_PRIVACY_KEYS.iter().map(|key| ((*key).to_owned(), options.get(*key).copied().unwrap_or(false))).collect())
}

#[cfg(test)]
#[test]
fn privacy_review_rejects_wrong_profile_missing_or_unknown_options() -> Result<()> {
    let a = uuid::Uuid::from_u128(1);
    let b = uuid::Uuid::from_u128(2);
    assert!(require_privacy_review_owner(&json!({"expectedOwner":a}), Some(a)).is_ok());
    assert!(require_privacy_review_owner(&json!({"expectedOwner":a}), Some(b)).is_err());
    assert!(require_privacy_review_owner(&json!({}), Some(a)).is_err());
    assert!(require_privacy_review_owner(&json!({"expectedOwner":a}), None).is_err());
    assert!(require_full_privacy(&json!({"capital":false})).is_err());
    let full = normalize_review_privacy(nexora::cloud::Privacy::new())?;
    assert_eq!(full.len(), 13);
    assert!(full.values().all(|value| !value));
    assert!(require_full_privacy(&json!(full)).is_ok());
    let mut bad = json!(full);
    bad["capital"] = json!("false");
    assert!(require_full_privacy(&bad).is_err());
    bad["capital"] = json!(false);
    bad["other"] = json!(false);
    assert!(require_full_privacy(&bad).is_err());
    Ok(())
}

fn require_cloud(ledger: &Ledger) -> Result<()> {
    if setting(ledger, "cloud_disabled")?.as_deref() == Some("1") {
        return Err("Подключите облако в настройках".into());
    }
    Ok(())
}

#[cfg(windows)]
fn pick(save: bool, title: &str, extension: &str) -> Result<PathBuf> {
    let dialog = rfd::FileDialog::new()
        .set_title(title)
        .add_filter(title, &[extension]);
    let file = if save {
        dialog.save_file()
    } else {
        dialog.pick_file()
    };
    file.ok_or_else(|| "Выбор файла отменён".into())
}

#[cfg(not(windows))]
fn pick(_: bool, _: &str, _: &str) -> Result<PathBuf> {
    Err("Выбор файла недоступен на этой платформе".into())
}

#[tauri::command]
pub async fn storage(app: AppHandle, state: tauri::State<'_, State>, name: String, data: Value) -> Result<Value> {
    let state = state.inner().clone();
    blocking(move || {
        let path = &state.path;
        let result = match name.as_str() {
            "purge-local" | "delete-account" => {
                if data["confirmed"].as_bool() != Some(true) {
                    return Err("Подтвердите удаление данных".into());
                }
                let _access_hold=super::vexora::suspend_access(&app);
                let _guard = state.cloud.lock().map_err(err)?;
                let _file = sync_lock(path)?;
                if name == "delete-account" {
                    let ledger = open(path)?;
                    if !ledger.verify_cloud_account_deletion().map_err(err)? {
                        return Err("Обновите облачный API NEXORA, чтобы удалить профиль".into());
                    }
                    super::google_drive::delete_linked_copies(&ledger)?;
                    ledger.delete_cloud_account().map_err(err)?;
                    ledger.set_local_setting("cloud_disabled", "1").map_err(err)?;
                }
                schedule_local_reset(path)?;
                #[cfg(windows)]
                if name == "purge-local" {
                    crate::local_reset_restart::launch(path).map_err(|error| format!("Очистка запланирована, но автоматический перезапуск недоступен: {}. Закройте и запустите NEXORA вручную.", error))?;
                }
                app.exit(0);
                Value::Null
            }
            "folder" => {
                let root = path.parent().ok_or("Папка данных недоступна")?;
                #[cfg(windows)]
                std::process::Command::new("explorer.exe")
                    .arg(root)
                    .spawn()
                    .map_err(err)?;
                Value::Null
            }
            "restore" | "reset" => {
                if data["confirmed"].as_bool() != Some(true) {
                    return Err("Подтвердите восстановление".into());
                }
                let _access_hold=super::vexora::suspend_access(&app);
                let _guard = state.cloud.lock().map_err(err)?;
                let _file = sync_lock(path)?;
                let backup = if name == "restore" {
                    match data["backup"].as_str() {
                        Some(file) => Some(
                            nexora::recovery_backups(path)
                                .into_iter()
                                .find(|p| p.to_str() == Some(file))
                                .ok_or("Копия больше недоступна")?,
                        ),
                        None => Some(pick(false, "Выберите копию SQLite", "sqlite3")?),
                    }
                } else {
                    None
                };
                json!(nexora::recover_database(path, backup.as_deref()).map_err(err)?)
            }
            "listing-text" | "listing-png" => {
                let ledger = open(path)?;
                let server = ledger
                    .active_server()
                    .map_err(err)?
                    .ok_or("Выберите сервер")?;
                let listing: crate::listing::Listing =
                    serde_json::from_value(data.clone()).map_err(err)?;
                let destination = if name == "listing-png" {
                    Some(pick(true, "Сохранить карточку объявления", "png")?)
                } else {
                    None
                };
                json!(listing.generate(&ledger, &server, destination.as_deref())?)
            }
            "check" => {
                open(path)?.check_integrity().map_err(err)?;
                json!("Целостность базы подтверждена")
            }
            "backup" => {
                let dest = pick(true, "Сохранить резервную копию", "sqlite3")?;
                open(path)?.backup_to(&dest).map_err(err)?;
                json!("Резервная копия сохранена")
            }
            "csv" => {
                let dest = pick(true, "Экспортировать журнал", "csv")?;
                let ledger = open(path)?;
                let server = ledger
                    .active_server()
                    .map_err(err)?
                    .ok_or("Выберите сервер")?;
                ledger.export_history(&server, &dest).map_err(err)?;
                json!("Журнал экспортирован")
            }
            _ => return Err("Неизвестное действие хранилища".into()),
        };
        Ok(result)
    })
    .await
}

#[tauri::command]
pub async fn photo(
    app: AppHandle,
    state: tauri::State<'_, State>,
    name: String,
    entity: String,
    id: String,
    bytes: Option<String>,
) -> Result<Value> {
    let path = state.path.clone();
    let changed = matches!(name.as_str(), "put" | "paste" | "remove");
    let result = blocking(move || {
        if name == "clipboard" {
            return image_url(nexora::photos::paste().map_err(err)?, 1280);
        }
        let mut ledger = open(&path)?;
        let server = ledger
            .active_server()
            .map_err(err)?
            .ok_or("Выберите сервер")?;
        let root = path.parent().ok_or("Папка данных недоступна")?;
        if !["goal", "trade", "rental"].contains(&entity.as_str())
            || uuid::Uuid::parse_str(&id).is_err()
        {
            return Err("Неизвестная карточка".into());
        }
        if name == "remove" {
            ledger
                .remove_photo(root, &server, &entity, &id)
                .map_err(err)?;
            return Ok(Value::Null);
        }
        let image = match name.as_str() {
            "get" | "thumb" | "full" => None,
            "paste" => Some(nexora::photos::paste().map_err(err)?),
            "put" => {
                let bytes = bytes
                    .filter(|s| s.len() <= 22_369_624)
                    .ok_or("Выберите изображение до 16 МБ")?;
                Some(nexora::photos::decode(&STANDARD.decode(bytes).map_err(err)?).map_err(err)?)
            }
            _ => return Err("Неизвестное действие с фото".into()),
        };
        let media = if let Some(image) = image {
            Some(
                ledger
                    .replace_photo(root, &server, &entity, &id, image)
                    .map_err(err)?,
            )
        } else {
            ledger.photo_id(&server, &entity, &id).map_err(err)?
        };
        let resolution = match name.as_str() { "thumb" => 224, "full" => 1280, _ => 720 };
        media
            .map(|media| image_url(nexora::photos::read_photo(root, media).map_err(err)?, resolution))
            .transpose()
            .map(|v| v.unwrap_or(Value::Null))
    })
    .await;
    if changed && result.is_ok() {
        let _ = app.emit("nexora-photo-refresh", ());
    }
    result
}

fn image_url(image: image::DynamicImage, max: u32) -> Result<Value> {
    let mut bytes = Cursor::new(Vec::new());
    image
        .thumbnail(max, max)
        .write_to(&mut bytes, image::ImageFormat::WebP)
        .map_err(err)?;
    Ok(json!(format!(
        "data:image/webp;base64,{}",
        STANDARD.encode(bytes.into_inner())
    )))
}

#[tauri::command]
pub async fn preferences(state: tauri::State<'_, State>) -> Result<Value> {
    let path = state.path.clone();
    blocking(move || {
        let ledger = open(&path)?;
        let mut values = json!({});
        if setting(&ledger,"ui_theme")?.as_deref()==Some("custom"){
            ledger.set_local_setting("ui_theme","violet").map_err(err)?;
        }
        for key in [
            "game_widgets",
            "game_notices",
            "achievement_notices",
            "game_hotkey",
            "ai_hotkey",
            "ai_voice_hotkey",
            "game_processes",
            "close_to_tray",
            "ui_theme",
            "ui_background",
            "ui_neon",
            "ui_neon_animation",
            "ui_fx_enabled",
            "ui_window_opacity",
            "ui_zoom",
            "ui_reduced_motion",
            "ui_effects",
            "ui_experimental_glass",
            "ui_glass_adaptive",
            "ui_glass_system_blur",
            "ui_glass_blur",
            "ui_backdrop_strength",
            "updates_start",
            "updates_background",
            "updates_notifications",
            "updates_quiet_game",
            "updates_preview",
            "updates_skipped",
            "ui_sidebar_collapsed",
            "ui_star_dismissed",
            "widget_goal",
            "widgets_layout",
            "reconciliation_threshold",
        ] {
            values[key] = json!(setting(&ledger, key)?);
        }
        #[cfg(windows)]
        {
            values["autostart"] = json!(crate::startup::enabled().map_err(err)?);
        }
        precise(&mut values);
        Ok(values)
    })
    .await
}
