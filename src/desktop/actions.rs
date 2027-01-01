use super::{blocking, endpoint, err, now, open, precise, setting, Result, State};
use nexora::{Allocation, Entry, FarmState, Kind, Ledger, ReportedBalance, StockOperation};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

fn text<'a>(data: &'a Value, key: &str) -> &'a str {
    data[key].as_str().unwrap_or("").trim()
}
fn optional<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    Some(text(data, key)).filter(|v| !v.is_empty())
}
fn number(data: &Value, key: &str) -> Result<i64> {
    data[key]
        .as_i64()
        .or_else(|| {
            text(data, key)
                .replace([' ', '\u{202f}', '\u{a0}'], "")
                .parse()
                .ok()
        })
        .ok_or_else(|| "Проверьте числовые значения".into())
}
fn id(data: &Value, key: &str) -> Result<Uuid> {
    Uuid::parse_str(text(data, key)).map_err(err)
}
fn checked_nick(nick: &str) -> Result<()> {
    if !(3..=32).contains(&nick.chars().count())
        || !nick
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'))
    {
        return Err(
            "Ник должен содержать 3–32 буквы, цифры, пробелы, дефисы или подчёркивания".into(),
        );
    }
    Ok(())
}
fn operation_date(data: &Value) -> Result<i64> {
    let Some(input) = optional(data, "date") else {
        return Ok(now());
    };
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let parsed = time::Date::parse(input, format)
        .map_err(|_| "Укажите дату в формате ГГГГ-ММ-ДД")?
        .midnight()
        .assume_utc()
        .unix_timestamp();
    if parsed > now() || parsed < 0 {
        return Err("Выберите прошедшую дату или сегодня".into());
    }
    if parsed.div_euclid(86400) == now().div_euclid(86400) {
        Ok(now())
    } else {
        Ok(parsed)
    }
}
fn entry<'a>(
    data: &'a Value,
    server: &'a str,
    kind: Kind,
    debit: Option<&'a str>,
    credit: Option<&'a str>,
) -> Result<Entry<'a>> {
    Ok(Entry {
        id: optional(data, "requestId")
            .map(Uuid::parse_str)
            .transpose()
            .map_err(err)?
            .unwrap_or_else(Uuid::new_v4),
        server,
        kind,
        amount: number(data, "amount")?,
        debit,
        credit,
        date: operation_date(data)?,
        category: text(data, "category"),
        comment: text(data, "comment"),
    })
}

#[tauri::command]
pub async fn action(
    app: AppHandle,
    state: tauri::State<'_, State>,
    name: String,
    data: Value,
) -> Result<Value> {
    let state = state.inner().clone();
    let update_farm_widget = name == "farm-start" && data["showWidget"].is_boolean();
    let widget_state = update_farm_widget.then(|| state.clone());
    let appearance_changed = name=="reset-appearance" || (name == "preference" && data["key"].as_str().is_some_and(|key| key.starts_with("ui_") || key == "widgets_layout" || key == "widget_goal"));
    let notify = !matches!(
        name.as_str(),
        "advanced"
            | "stock-quote"
            | "trade-impact"
            | "farm-summary"
            | "analytics"
            | "rental-payments"
            | "deposit-forecast"
            | "onboard"
            | "static-confirm"
            | "static-status"
    );
    let result = blocking(move || {
        let mut ledger = open(&state.path)?;
        let snapshot=if super::native::achievement_notice::can_change(&name){super::native::achievement_notice::before(&ledger)}else{None};
        let mut value = actions(&mut ledger, &name, &data, state.started)?;
        super::native::achievement_notice::after(&mut ledger,snapshot);
        precise(&mut value);
        Ok(value)
    })
    .await?;
    if notify {
        let _ = app.emit("nexora-refresh", ());
    }
    if appearance_changed {
        let _ = app.emit("nexora-appearance-changed", ());
    }
    if let Some(state) = widget_state {
        super::native::apply_farm_widget(&app, &state);
        let _ = app.emit("nexora-widgets-changed", ());
    }
    Ok(result)
}

fn actions(ledger: &mut Ledger, name: &str, data: &Value, started: i64) -> Result<Value> {
    let item = text(data, "id");
    let title = text(data, "title");
    let enabled = data["enabled"].as_bool().unwrap_or_default();
    let date = || operation_date(data);
    let value = || number(data, "amount");
    let text_at = |key| text(data, key);
    let num = |key| number(data, key);
    if name == "locale" {
        let locale = text_at("locale");
        if !matches!(locale, "ru" | "uk" | "en" | "kk") {
            return Err("Unsupported locale".into());
        }
        ledger.set_local_setting("ui_locale", locale).map_err(err)?;
        return Ok(Value::Null);
    }
    if name == "profile_summary" {
        let cloud = ledger.cloud_profile().map_err(err)?;
        let active = ledger.active_server().map_err(err)?;
        if active.is_none() {
            return Err("Сначала выберите сервер".into());
        }
        let id = if let Some(owner) = cloud.as_ref().and_then(|profile| profile.owner) {
            owner.to_string()
        } else if let Some(id) = setting(ledger, "local_profile_id")? {
            id
        } else {
            // Determining the ID and setting it together keeps simultaneous IPC calls consistent.
            ledger.ensure_local_profile_id().map_err(err)?
        };
        return Ok(
            json!({"id":id,"createdAt":setting(ledger,"local_profile_created_at")?
            .and_then(|value|value.parse::<i64>().ok()).filter(|_|cloud.is_none())}),
        );
    }
    if name == "static-status" || name == "static-confirm" {
        let server = text_at("server");
        if name == "static-status" {
            return Ok(json!(ledger.static_status(server).map_err(err)?));
        }
        let status=ledger.confirm_local_static(server,text_at("staticId"),data["staticConfirmed"].as_bool()==Some(true),data["previousStaticId"].as_str()).map_err(err)?;
        return Ok(json!(status));
    }
    if name == "onboard" {
        let nickname = text_at("nickname");
        let server = text_at("server");
        checked_nick(nickname)?;
        if !server.starts_with(char::is_alphanumeric)
            || server.chars().count() > 64
            || !server
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'))
        {
            return Err("Выберите игровой сервер".into());
        }
        if enabled {
            let url=endpoint(ledger)?.ok_or("Облачный сервис не настроен. Выберите локальный режим или повторите вход позже.")?;
            super::google_drive::ensure_identity_token(ledger)?;
            ledger.ensure_new_google_profile(&url).map_err(err)?;
        }
        ledger.confirm_local_static(server,text_at("staticId"),data["staticConfirmed"].as_bool()==Some(true),data["previousStaticId"].as_str()).map_err(err)?;
        let requested = enabled && endpoint(ledger)?.is_some();
        if requested {
            let endpoint = endpoint(ledger)?.ok_or("Облачный сервис недоступен")?;
            ledger
                .register_cloud_profile(&endpoint, nickname, server)
                .map_err(err)?;
        }
        ledger.select_server(server).map_err(err)?;
        ledger
            .set_local_setting("profile_nickname", nickname)
            .map_err(err)?;
        ledger.ensure_local_profile_id().map_err(err)?;
        if setting(ledger, "local_profile_created_at")?.is_none() {
            ledger
                .set_local_setting("local_profile_created_at", &super::now().to_string())
                .map_err(err)?;
        }
        ledger
            .set_local_setting("cloud_disabled", if requested { "0" } else { "1" })
            .map_err(err)?;
        if !requested {ledger.set_local_setting("cloud_prompt_dismissed","1").map_err(err)?;}
        return Ok(json!({"cloud": requested}));
    }
    let server = ledger
        .active_server()
        .map_err(err)?
        .ok_or("Сначала выберите сервер")?;
    let server = server.as_str();
    // Old IPC commands remain compatible, but unified operations route on
    // the active server; never trust account IDs supplied for unified mode.
    let posting_account = if data["unified"].as_bool() == Some(true)
        && matches!(name, "entry" | "goal-purchase" | "stock-buy" | "stock-sell" | "stock-quote" |
            "trade-add" | "trade-sell" | "trade-expense" | "farm-start" | "rental-entry") {
        Some(ledger.unified_posting_account(server).map_err(err)?)
    } else { None };
    let account = posting_account.as_deref().or_else(|| optional(data, "account"));
    match name {
        "server" => {
            let target=text_at("server");
            let current=ledger.static_status(target).map_err(err)?;
            if current.id.is_none()||matches!(current.state,nexora::cloud_static::StaticState::Unconfirmed|nexora::cloud_static::StaticState::Conflict)||data.get("staticId").is_some(){
                ledger.confirm_local_static(target,text_at("staticId"),data["staticConfirmed"].as_bool()==Some(true),data["previousStaticId"].as_str()).map_err(err)?;
            }
            ledger.select_server(target).map_err(err)?;
        },
        "advanced" => ledger
            .set_local_setting("ui_advanced", if enabled { "1" } else { "0" })
            .map_err(err)?,
        "reset-appearance" => {
            ledger.set_local_settings(&[("ui_theme","violet"),("ui_background","gradient"),("ui_neon","0"),("ui_neon_animation","0"),("ui_fx_enabled","1"),("ui_window_opacity","85"),("ui_zoom","1"),("ui_reduced_motion","0"),("ui_effects","balanced"),("ui_experimental_glass","1"),("ui_glass_adaptive","0"),("ui_glass_system_blur","1"),("ui_glass_blur","65"),("ui_backdrop_strength","15"),("ui_sidebar_collapsed","0")]).map_err(err)?;
        }
        "preference" => {
            let key = text_at("key");
            if ![
                "game_widgets",
                "game_notices",
                "achievement_notices",
                "game_hotkey",
                "ai_hotkey",
                "ai_voice_hotkey",
                "game_processes",
                "close_to_tray",
                "cloud_prompt_dismissed",
                "ui_zoom",
                "ui_reduced_motion",
                "ui_effects",
                "ui_experimental_glass",
                "ui_glass_adaptive",
                "ui_glass_system_blur",
                "ui_glass_blur",
                "ui_backdrop_strength",
                "ui_theme",
                "ui_background",
                "ui_neon",
                "ui_neon_animation",
                "ui_fx_enabled",
                "ui_window_opacity",
                "updates_start",
                "updates_background",
                "updates_notifications",
                "updates_quiet_game",
                "updates_preview",
                "ui_sidebar_collapsed",
                "ui_star_dismissed",
                "widget_goal",
                "widgets_layout",
                "reconciliation_threshold",
            ]
            .contains(&key)
            {
                return Err("Неизвестная настройка".into());
            }
            if text_at("value").len() > 16384 {
                return Err("Значение слишком длинное".into());
            }
            let value = text_at("value");
            let allowed = match key {
                "game_hotkey"|"ai_hotkey"|"ai_voice_hotkey"=> {
                    (value.is_empty()||value.len()==1&&value.as_bytes()[0].is_ascii_uppercase())&&
                    (value.is_empty()||["game_hotkey","ai_hotkey","ai_voice_hotkey"].into_iter().filter(|other|*other!=key).all(|other|setting(ledger,other).ok().flatten().as_deref().unwrap_or(if other=="game_hotkey"{"N"}else{""})!=value))
                }
                "ui_theme" => matches!(value, "violet" | "ocean" | "forest" | "ember" | "oled" | "graphite" | "rose-sunset"),
                "ui_background" => matches!(value, "gradient" | "solid"),
                "ui_window_opacity" => value
                    .parse::<u8>()
                    .is_ok_and(|value| value <= 100),
                "ui_glass_blur" | "ui_backdrop_strength" => value.parse::<u8>().is_ok_and(|value| value <= 100),
                "ui_glass_adaptive" | "ui_glass_system_blur" => matches!(value, "0" | "1"),
                "achievement_notices" | "ui_neon" | "ui_neon_animation" | "ui_fx_enabled" => matches!(value,"0"|"1"),
                _ => true,
            };
            if !allowed {
                return Err("Недопустимое значение оформления".into());
            }
            ledger
                .set_local_setting(key, text_at("value"))
                .map_err(err)?;
        }
        "template-add" | "template-remove" => {
            let key = format!("expense_templates/{server}");
            let mut templates = setting(ledger, &key)?
                .and_then(|raw| serde_json::from_str::<Vec<Value>>(&raw).ok())
                .unwrap_or_default();
            if name == "template-remove" {
                let index = usize::try_from(num("index")?).map_err(err)?;
                if index >= templates.len() {
                    return Err("Шаблон больше недоступен".into());
                }
                templates.remove(index);
            } else {
                if title.is_empty()
                    || title.chars().count() > 64
                    || templates.len() >= 100
                    || value()? <= 0
                {
                    return Err("Укажите название и положительную сумму для шаблона".into());
                }
                templates.push(json!({"title":title,"amount":text_at("amount"),"category":text_at("category"),"comment":text_at("comment")}));
            }
            ledger
                .set_local_setting(&key, &serde_json::to_string(&templates).map_err(err)?)
                .map_err(err)?;
        }
        "account-add" => {
            return ledger
                .create_account(server, title, enabled)
                .map(|id| json!(id))
                .map_err(err)
        }
        "account-edit" => ledger
            .update_account(server, item, title, enabled)
            .map_err(err)?,
        "account-archive" => ledger.archive_account(server, item, enabled).map_err(err)?,
        "entry" => {
            let (kind, debit, credit) = match text_at("type") {
                "income" => (Kind::Income, None, account),
                "expense" => (Kind::Expense, account, None),
                "opening" => (Kind::Opening, None, account),
                "transfer" => (Kind::Transfer, account, optional(data, "target")),
                _ => return Err("Выберите вид операции".into()),
            };
            let operation = entry(data, server, kind, debit, credit)?;
            if let Some(session) = optional(data, "session") {
                ledger.post_farm_entry(session, &operation).map_err(err)?;
            } else {
                ledger.post(&operation).map_err(err)?;
            }
            if let Some(account) = account {
                ledger
                    .set_local_setting("last_operation_account", account)
                    .map_err(err)?;
            }
        }
        "entry-edit" => {
            let revision = if enabled {
                None
            } else {
                Some((value()?, text_at("category"), text_at("comment")))
            };
            let routing = if enabled {
                None
            } else {
                Some(nexora::EntryRouting {
                    debit: optional(data, "debit"),
                    credit: optional(data, "credit"),
                    date: date()?,
                })
            };
            ledger
                .revise_routed_entry(server, id(data, "id")?, num("version")?, revision, routing)
                .map_err(err)?;
        }
        "reconcile-total" => {
            let parse_total = |key: &str| -> Result<i128> {
                let raw = data[key].as_str().map(str::to_owned).unwrap_or_else(||data[key].to_string());
                raw.replace([' ', '\u{202f}', '\u{a0}'], "").parse().map_err(err)
            };
            let threshold = setting(ledger, "reconciliation_threshold")?
                .and_then(|s| s.parse().ok()).unwrap_or(200);
            let reason = match text_at("reason") {
                "adjustment" => Some(false),
                "unrecorded" => Some(true),
                _ => None,
            };
            ledger.reconcile_total(server,parse_total("expected")?,parse_total("actual")?,reason,threshold,now()).map_err(err)?;
        }
        "reconcile" => {
            let report = ReportedBalance {
                account: account.unwrap_or_default().into(),
                expected: num("expected")?,
                actual: num("actual")?,
            };
            let delta = i64::try_from(report.difference()).map_err(err)?;
            let allocation = match text_at("reason") {
                "adjustment" => Some([Allocation::Adjustment {
                    account: report.account.clone(),
                    delta,
                }]),
                "unrecorded" => Some([Allocation::Unrecorded {
                    account: report.account.clone(),
                    delta,
                }]),
                _ => None,
            };
            let threshold = setting(ledger, "reconciliation_threshold")?
                .and_then(|s| s.parse().ok())
                .unwrap_or(200);
            ledger
                .reconcile_accounts(
                    server,
                    &[report],
                    allocation.as_ref().map(|v| v.as_slice()),
                    threshold,
                    now(),
                )
                .map_err(err)?;
        }
        "reconcile-multiple" => {
            let input = data["reports"].as_array().ok_or("Укажите счета")?;
            let mut reports = Vec::new();
            for row in input {
                reports.push(ReportedBalance {
                    account: text(row, "account").into(),
                    expected: number(row, "expected")?,
                    actual: number(row, "actual")?,
                });
            }
            let mut allocations = Vec::new();
            for row in data["allocations"].as_array().into_iter().flatten() {
                let account = text(row, "account").to_owned();
                let amount = number(row, "amount")?;
                allocations.push(match text(row, "reason") {
                    "adjustment" => Allocation::Adjustment {
                        account,
                        delta: amount,
                    },
                    "unrecorded" => Allocation::Unrecorded {
                        account,
                        delta: amount,
                    },
                    "transfer" => Allocation::Transfer {
                        source: account,
                        target: text(row, "target").into(),
                        amount,
                    },
                    _ => return Err("Укажите причину расхождения".into()),
                });
            }
            let threshold = setting(ledger, "reconciliation_threshold")?
                .and_then(|s| s.parse().ok())
                .unwrap_or(200);
            ledger
                .reconcile_accounts(
                    server,
                    &reports,
                    (!allocations.is_empty()).then_some(allocations.as_slice()),
                    threshold,
                    now(),
                )
                .map_err(err)?;
        }
        "goal-add" => {
            return ledger
                .create_goal_with_details(server, &goal_details(data)?)
                .map(|id| json!(id))
                .map_err(err)
        }
        "goal-edit" => ledger
            .update_goal(server, item, &goal_details(data)?)
            .map_err(err)?,
        "goal-archive" => ledger.archive_goal(server, item, enabled).map_err(err)?,
        "goal-visibility" => ledger
            .set_goal_visibility(
                server,
                item,
                enabled,
                data["photo"].as_bool().unwrap_or(false),
            )
            .map_err(err)?,
        "goal-purchase" => ledger
            .purchase_goal(server, item, account.unwrap_or_default(), value()?, date()?)
            .map_err(err)?,
        "goal-link" => ledger
            .link_goal_expense(server, item, id(data, "entry")?)
            .map_err(err)?,
        "stock-buy" | "stock-sell" | "stock-quote" => {
            let product = optional(data, "product")
                .map(Uuid::parse_str)
                .transpose()
                .map_err(err)?
                .unwrap_or_else(Uuid::new_v4);
            let operation = StockOperation {
                id: optional(data, "requestId")
                    .map(Uuid::parse_str)
                    .transpose()
                    .map_err(err)?
                    .unwrap_or_else(Uuid::new_v4),
                server,
                product,
                account: account.unwrap_or_default(),
                units: num("units")?,
                date: now(),
            };
            let price = value()?;
            if name == "stock-buy" {
                let costs = num("costs").unwrap_or(0);
                let total = price
                    .checked_mul(operation.units)
                    .and_then(|v| v.checked_add(costs))
                    .filter(|_| costs >= 0 && price > 0)
                    .ok_or("Проверьте цену и расходы")?;
                ledger
                    .purchase_stock(&operation, title, total)
                    .map_err(err)?;
                return Ok(json!(product));
            }
            let fee = u16::try_from(num("commission").unwrap_or(0)).map_err(err)?;
            let quote = ledger.stock_quote(&operation, price, fee).map_err(err)?;
            if name == "stock-quote" {
                return Ok(json!(quote));
            }
            ledger
                .sell_stock(&operation, price, fee, num("quotedCost")?, text_at("buyer"))
                .map_err(err)?;
        }
        "trade-add" => {
            let mut operation = entry(data, server, Kind::InventoryPurchase, account, None)?;
            operation.comment = title;
            ledger
                .purchase_item_with_details(operation, &trade_details(data))
                .map_err(err)?;
        }
        "trade-sell" => ledger
            .sell_item(
                item,
                entry(data, server, Kind::InventorySale, None, account)?,
            )
            .map_err(err)?,
        "trade-expense" => ledger
            .add_trade_expense(item, entry(data, server, Kind::Expense, account, None)?)
            .map_err(err)?,
        "trade-link" => ledger
            .link_trade_expense(server, item, id(data, "entry")?)
            .map_err(err)?,
        "trade-edit" | "trade-impact" => {
            let edit = nexora::TradeEdit {
                title,
                purchase: value()?,
                sale: num("sale").ok(),
                removed: enabled,
                version: num("version")?,
            };
            if name == "trade-impact" {
                return ledger
                    .trade_impact(server, item, &edit)
                    .map(|v| json!(v))
                    .map_err(err);
            }
            ledger
                .edit_trade_with_details(server, item, &edit, Some(&trade_details(data)))
                .map_err(err)?;
        }
        "farm-start" => {
            let capture=data["autoCapture"].as_bool()==Some(true);
            if capture&&!super::farm_capture::hud_configured(ledger,server,title)?{return Err("Сначала настройте автоучёт HUD в разделе Фарм".into());}
            if data["favorite"].as_bool() == Some(true) {
                if title.is_empty() || title.chars().count() > 128 { return Err("Проверьте название работы".into()); }
                ledger.set_local_setting("favorite_farm", title).map_err(err)?;
            }
            if let Some(show) = data["showWidget"].as_bool() {
                super::native::set_farm_widget(ledger, show)?;
            }
            return ledger
                .start_farm_with_capture(server, account.unwrap_or_default(), title, now(),capture)
                .map(|id| json!(id))
                .map_err(err)
        }
        "farm-confirm" => {
            let clock = now();
            let session = ledger
                .farm_sessions(server, clock)
                .map_err(err)?
                .into_iter()
                .find(|session| session.id == item)
                .ok_or("Сессия больше недоступна")?;
            if super::farm_needs_confirmation(ledger, &session, started) {
                let key = format!("farm_checkpoint/{item}");
                if !enabled {
                    let cutoff = setting(ledger, &key)?
                        .and_then(|value| value.parse::<i64>().ok())
                        .unwrap_or(session.transition_at);
                    ledger
                        .change_farm_state(
                            server,
                            item,
                            FarmState::Paused,
                            cutoff.clamp(session.transition_at, clock),
                            None,
                        )
                        .map_err(err)?;
                }
                ledger
                    .set_local_setting(&key, &clock.to_string())
                    .map_err(err)?;
            }
        }
        "farm-summary" => {
            if text_at("expectedServer") != server { return Err("Сессия больше недоступна".into()); }
            let session=id(data,"id")?.to_string();
            let offset=u32::try_from(num("offset")?).map_err(err)?;
            return ledger.farm_session_report(server,&session,now(),offset).map_err(err);
        }
        "farm-state" => {
            if data.get("expectedServer").is_some() && text_at("expectedServer") != server {
                return Err("Сессия больше недоступна".into());
            }
            let next = FarmState::try_from(num("state")?).map_err(err)?;
            if let Ok(actual) = num("actual") {
                ledger
                    .settle_farm(server, item, now(), actual, num("expected")?)
                    .map_err(err)?;
            } else {
                ledger
                    .change_farm_state(server, item, next, now(), None)
                    .map_err(err)?;
            }
        }
        "farm-edit" => ledger
            .edit_farm(server, item, title, text_at("comment"), num("seconds").ok())
            .map_err(err)?,
        "farm-link" => {
            ledger
                .link_farm_entry(server, item, id(data, "entry")?)
                .map_err(err)?;
        }
        "deposit-add" => {
            let terms = nexora::DepositTerms {
                rate_bps: u32::try_from(num("rate")?).map_err(err)?,
                period_days: u32::try_from(num("period")?).map_err(err)?,
                compound: data["compound"].as_bool().unwrap_or(false),
            };
            ledger
                .open_deposit(server, title, enabled, terms, date()?)
                .map_err(err)?;
        }
        "deposit-forecast" => {
            let deposit = ledger
                .deposits(server)
                .map_err(err)?
                .into_iter()
                .find(|deposit| deposit.account == item)
                .ok_or("Вклад больше недоступен")?;
            return deposit
                .estimate(u32::try_from(num("days")?).map_err(err)?)
                .map(|value| json!(value))
                .map_err(err);
        }
        "deposit-entry" => {
            let (kind, debit, credit) = match text_at("type") {
                "in" => (Kind::DepositIn, account, Some(item)),
                "out" => (Kind::DepositOut, Some(item), account),
                _ => (Kind::Interest, None, Some(item)),
            };
            ledger
                .post_deposit_entry(item, &entry(data, server, kind, debit, credit)?)
                .map_err(err)?;
        }
        "rental-asset" => {
            ledger
                .add_rental_asset(server, title, text_at("category"), value()?)
                .map_err(err)?;
        }
        "rental-asset-edit" => ledger.edit_rental_asset(server,item,title,text_at("category"),value()?).map_err(err)?,
        "rental-start" => {
            let terms = nexora::RentalTerms {
                renter: text_at("renter"),
                static_id: text_at("staticId"),
                rate: value()?,
                period_days: num("period")?,
                duration_days: num("days")?,
                started: date()?,
            };
            ledger.start_rental(server, item, &terms).map_err(err)?;
        }
        "rental-extend" => ledger
            .extend_rental(server, item, num("due")?, num("days")?)
            .map_err(err)?,
        "rental-end" => ledger.end_rental(server, item, date()?).map_err(err)?,
        "rental-entry" => {
            let (kind, debit, credit) = if enabled {
                (Kind::Expense, account, None)
            } else {
                (Kind::Income, None, account)
            };
            ledger
                .post_rental_entry(item, &entry(data, server, kind, debit, credit)?)
                .map_err(err)?;
        }
        "rental-payments" => {
            return ledger
                .rental_payments(server, item)
                .map(|v| json!(v))
                .map_err(err)
        }
        "analytics" => {
            let to = num("to")?;
            let from = if num("from")? == 0 {
                ledger.first_entry_day(server).map_err(err)?.unwrap_or(to)
            } else {
                num("from")?
            };
            let first = from.checked_mul(86400).ok_or("Недопустимая дата")?;
            let last = to
                .checked_add(1)
                .and_then(|v| v.checked_mul(86400))
                .ok_or("Недопустимая дата")?;
            return Ok(json!({"days":ledger.timeline(server,from,to).map_err(err)?,
                "categories":ledger.category_totals(server,first,last).map_err(err)?}));
        }
        _ => return Err("Неизвестное действие".into()),
    }
    Ok(Value::Null)
}

fn goal_details(data: &Value) -> Result<nexora::GoalDetails<'_>> {
    Ok(nexora::GoalDetails {
        name: text(data, "title"),
        price: number(data, "amount")?,
        description: text(data, "description"),
        category: text(data, "category"),
        priority: u8::try_from(number(data, "priority").unwrap_or(1)).map_err(err)?,
        main: data["enabled"].as_bool().unwrap_or(false),
        desired_date: optional(data, "desiredDate"),
    })
}

fn trade_details(data: &Value) -> nexora::TradeDetails {
    nexora::TradeDetails {
        category: text(data, "category").into(),
        note: text(data, "comment").into(),
        seller: text(data, "seller").into(),
        seller_static: text(data, "sellerStatic").into(),
        buyer: text(data, "buyer").into(),
        buyer_static: text(data, "buyerStatic").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_onboarding_preserves_server_profiles_and_creates_no_cloud_identity() -> Result<()> {
        let mut ledger = Ledger::open(":memory:").map_err(err)?;
        let local = actions(
            &mut ledger,
            "onboard",
            &json!({"nickname":"Игрок QA","server":"Phoenix","enabled":false,"staticId":"12345","staticConfirmed":true}),
            now(),
        )?;
        assert_eq!(local["cloud"], false);
        assert_eq!(
            ledger.active_server().map_err(err)?.as_deref(),
            Some("Phoenix")
        );
        assert_eq!(ledger.accounts("Phoenix").map_err(err)?.len(), 2);
        assert!(ledger.cloud_profile().map_err(err)?.is_none());
        assert_eq!(
            setting(&ledger, "profile_nickname")?.as_deref(),
            Some("Игрок QA")
        );
        let account = ledger.accounts("Phoenix").map_err(err)?.remove(0).id;
        let operation = json!({"type":"income","account":account,"amount":"9 007 199 254 740 993","requestId":Uuid::new_v4()});
        actions(&mut ledger, "entry", &operation, now())?;
        actions(&mut ledger, "entry", &operation, now())?;
        assert_eq!(
            ledger.balance("Phoenix", &account).map_err(err)?,
            9_007_199_254_740_993
        );
        assert!(actions(&mut ledger,"server",&json!({"server":"Portland"}),now()).is_err());
        actions(&mut ledger, "server", &json!({"server":"Portland","staticId":"777","staticConfirmed":true}), now())?;
        assert_eq!(ledger.accounts("Phoenix").map_err(err)?.len(), 2);
        assert_eq!(ledger.accounts("Portland").map_err(err)?.len(), 2);
        let mut wire = json!({"value":9_007_199_254_740_993_i64,"total":u64::MAX as i128+12});
        precise(&mut wire);
        assert_eq!(wire["value"], "9007199254740993");
        assert_eq!(wire["total"], (u64::MAX as i128 + 12).to_string());
        Ok(())
    }

    #[test]
    fn decorative_fx_preference_is_validated_and_independent_of_glass() -> Result<()> {
        let mut ledger = Ledger::open(":memory:").map_err(err)?;
        ledger.select_server("Phoenix").map_err(err)?;
        actions(&mut ledger,"preference",&json!({"key":"ui_neon","value":"1"}),now())?;
        actions(&mut ledger,"preference",&json!({"key":"ui_fx_enabled","value":"0"}),now())?;
        assert_eq!(setting(&ledger,"ui_fx_enabled")?.as_deref(),Some("0"));
        assert_eq!(setting(&ledger,"ui_neon")?.as_deref(),Some("1"));
        assert!(actions(&mut ledger,"preference",&json!({"key":"ui_fx_enabled","value":"invalid"}),now()).is_err());
        assert_eq!(setting(&ledger,"ui_fx_enabled")?.as_deref(),Some("0"));
        actions(&mut ledger,"reset-appearance",&json!({}),now())?;
        assert_eq!(setting(&ledger,"ui_fx_enabled")?.as_deref(),Some("1"));
        assert_eq!(setting(&ledger,"ui_experimental_glass")?.as_deref(),Some("1"));
        assert_eq!(setting(&ledger,"ui_window_opacity")?.as_deref(),Some("85"));
        assert_eq!(setting(&ledger,"ui_glass_system_blur")?.as_deref(),Some("1"));
        assert_eq!(setting(&ledger,"ui_backdrop_strength")?.as_deref(),Some("15"));
        Ok(())
    }

    #[test]
    fn invalid_goal_fields_do_not_create_a_partial_goal() -> Result<()> {
        let mut ledger = Ledger::open(":memory:").map_err(err)?;
        ledger.select_server("Phoenix").map_err(err)?;
        let invalid = json!({"title":"Цель","amount":"200","desiredDate":"2026-02-30"});
        assert!(actions(&mut ledger, "goal-add", &invalid, now()).is_err());
        assert!(ledger.goals("Phoenix").map_err(err)?.is_empty());
        Ok(())
    }
}
