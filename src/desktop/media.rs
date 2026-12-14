use super::{blocking, endpoint, err, open, precise, setting, Result, State};
use base64::{engine::general_purpose::STANDARD, Engine};
use nexora::Ledger;
use serde_json::{json, Value};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Emitter};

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
            let status=sync(&state,false)?;
            if status["refreshed"].as_bool()==Some(true) {
                let _=app.emit("nexora-refresh",());
                let _=app.emit("nexora-photo-refresh",());
            }
            return Ok(status);
        }
        let _guard=state.cloud.lock().map_err(err)?;
        let _file=sync_lock(&state.path)?;
        let mut ledger=open(&state.path)?;
        let get=|key|data[key].as_str().unwrap_or("");
        let result=match name.as_str() {
            "status" => {
                let profile=ledger.cloud_profile().map_err(err)?;
                json!({"connected":profile.as_ref().is_some_and(|p|p.owner.is_some()),
                    "staged":profile.is_some(),"available":endpoint(&ledger)?.is_some(),"endpoint":endpoint(&ledger)?,
                    "enabled":setting(&ledger,"cloud_disabled")?.as_deref()!=Some("1"),
                    "status":ledger.sync_status().map_err(err)?,
                    "conflicts":ledger.cloud_conflicts().map_err(err)?,
                    "stockRejections":ledger.stock_sync_rejections().map_err(err)?})
            }
            "enable" => {
                if ledger.cloud_profile().map_err(err)?.is_none() {
                    let url=endpoint(&ledger)?.ok_or("Облачный сервис не настроен")?;
                    let nick=setting(&ledger,"profile_nickname")?.ok_or("Укажите игровой никнейм")?;
                    let server=ledger.active_server().map_err(err)?.ok_or("Выберите сервер")?;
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
pub async fn storage(state: tauri::State<'_, State>, name: String, data: Value) -> Result<Value> {
    let state = state.inner().clone();
    blocking(move || {
        let path = &state.path;
        let result = match name.as_str() {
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
        for key in [
            "game_widgets",
            "game_notices",
            "game_hotkey",
            "game_processes",
            "close_to_tray",
            "ui_theme",
            "ui_background",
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
