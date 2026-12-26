use super::{blocking, err, open, setting, Result, State};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
#[path="achievement_notice.rs"]
pub(crate) mod achievement_notice;

pub const WIDGETS: [&str; 10] = [
    "balance", "goals", "farm", "trade", "goal", "flows", "hourly", "players", "rankings", "chart",
];
const WIDGET_TITLES: [&str; 10] = [
    "Баланс",
    "Цели",
    "Фарм",
    "Перекуп",
    "Цель",
    "Доходы и расходы",
    "Заработок в час",
    "Игроки",
    "Рейтинги",
    "График капитала",
];

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
struct WidgetLayout {
    enabled: bool,
    pinned: bool,
    passthrough: bool,
    opacity: u8,
    zoom: f32,
    background: bool,
    outline: bool,
    blur: Option<u8>,
    size: [f64; 2],
    position: Option<[f64; 2]>,
}

impl Default for WidgetLayout {
    fn default() -> Self {
        Self {
            enabled: false,
            pinned: true,
            passthrough: false,
            opacity: 244,
            zoom: 1.0,
            background: true,
            outline: false,
            blur: None,
            size: [340.0, 174.0],
            position: None,
        }
    }
}

fn widget_minimum(name: &str, zoom: f32) -> [f64; 2] {
    let factor = f64::from(zoom.clamp(0.8, 1.6));
    let height = match name {
        "goal" | "goals" => 230.0,
        "chart" | "players" | "rankings" => 220.0,
        "balance" | "hourly" => 180.0,
        "farm" => 120.0,
        _ => 174.0,
    };
    [340.0 * factor, height * factor]
}

fn read_layouts(ledger: &nexora::Ledger) -> Vec<WidgetLayout> {
    setting(ledger, "widgets_layout").ok().flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn layouts(state: &State) -> Vec<WidgetLayout> {
    open(&state.path).map(|db| read_layouts(&db)).unwrap_or_default()
}

pub fn farm_widget_enabled(ledger: &nexora::Ledger) -> bool {
    read_layouts(ledger).get(2).is_some_and(|widget| widget.enabled)
}

pub fn set_farm_widget(ledger: &nexora::Ledger, enabled: bool) -> Result<()> {
    let mut widgets = read_layouts(ledger);
    widgets.resize_with(WIDGETS.len(), WidgetLayout::default);
    widgets[2].enabled = enabled;
    ledger.set_local_setting("widgets_layout", &serde_json::to_string(&widgets).map_err(err)?).map_err(err)
}
fn vacant_widget_position(area: [f64; 4], size: [f64; 2], occupied: &[[f64; 4]]) -> [f64; 2] {
    const GAP: f64 = 12.0;
    let [left, top, width, height] = area;
    let [w, h] = size;
    let (right, bottom) = (left + width, top + height);
    let mut x_candidates = vec![(right - w - GAP).max(left + GAP)];
    let mut y_candidates = vec![top + GAP];
    for &[x, y, _, used_height] in occupied {
        x_candidates.push(x - w - GAP);
        y_candidates.push(y + used_height + GAP);
    }
    x_candidates.sort_by(|a, b| b.total_cmp(a));
    y_candidates.sort_by(f64::total_cmp);
    for x in x_candidates {
        for &y in &y_candidates {
            if x < left + GAP || y < top + GAP || x + w > right - GAP || y + h > bottom - GAP {
                continue;
            }
            if occupied
                .iter()
                .all(|&[other_x, other_y, other_w, other_h]| {
                    x + w + GAP <= other_x
                        || other_x + other_w + GAP <= x
                        || y + h + GAP <= other_y
                        || other_y + other_h + GAP <= y
                })
            {
                return [x, y];
            }
        }
    }
    [left + GAP, top + GAP]
}

#[cfg(test)]
#[test]
fn new_widgets_have_a_gap_and_wrap_to_another_column() {
    let area = [0.0, 0.0, 800.0, 415.0];
    let size = [340.0, 174.0];
    let first = vacant_widget_position(area, size, &[]);
    let occupied = [first[0], first[1], size[0], size[1]];
    assert_eq!(first, [448.0, 12.0]);
    assert_eq!(
        vacant_widget_position(area, size, &[occupied]),
        [448.0, 198.0]
    );
    assert_eq!(
        vacant_widget_position(area, size, &[occupied, [448.0, 198.0, 340.0, 174.0]]),
        [96.0, 12.0]
    );
}

pub fn remember_widgets(app: &AppHandle, state: &State, closed: Option<&str>) {
    let mut config = layouts(state);
    config.resize_with(WIDGETS.len(), WidgetLayout::default);
    let mut changed = false;
    for (index, name) in WIDGETS.iter().enumerate() {
        let label = format!("widget-{name}");
        let Some(window) = app.get_webview_window(&label) else {
            continue;
        };
        let (Ok(size), Ok(position), Ok(scale)) = (
            window.inner_size(),
            window.outer_position(),
            window.scale_factor(),
        ) else {
            continue;
        };
        if scale <= 0.0 {
            continue;
        }
        let item = &mut config[index];
        item.size = [
            f64::from(size.width) / scale,
            f64::from(size.height) / scale,
        ];
        item.position = Some([f64::from(position.x) / scale, f64::from(position.y) / scale]);
        if closed == Some(label.as_str()) {
            item.enabled = false;
        }
        changed = true;
    }
    if changed {
        if let (Ok(ledger), Ok(value)) = (open(&state.path), serde_json::to_string(&config)) {
            let _ = ledger.set_local_setting("widgets_layout", &value);
        }
    }
}

pub fn apply_widgets(app: &AppHandle, state: &State, show: bool) {
    apply_selected_widgets(app,state,show,None);
}

pub fn apply_farm_widget(app:&AppHandle,state:&State) {
    apply_selected_widgets(app,state,true,Some("farm"));
}

fn apply_selected_widgets(app: &AppHandle, state: &State, show: bool, only: Option<&str>) {
    if !show {
        remember_widgets(app, state, None);
    }
    let config = layouts(state);
    let monitor = app
        .get_webview_window("main")
        .and_then(|window| window.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let mut occupied: Vec<[f64; 4]> = WIDGETS
        .iter()
        .filter_map(|name| {
            let window = app.get_webview_window(&format!("widget-{name}"))?;
            let scale = window.scale_factor().ok()?;
            let size = window.inner_size().ok()?;
            let position = window.outer_position().ok()?;
            Some([
                f64::from(position.x) / scale,
                f64::from(position.y) / scale,
                f64::from(size.width) / scale,
                f64::from(size.height) / scale,
            ])
        })
        .collect();
    for (index, name) in WIDGETS.iter().enumerate() {
        if only.is_some_and(|selected|selected!=*name) {continue;}
        let label = format!("widget-{name}");
        let layout = config.get(index).cloned().unwrap_or_default();
        let minimum = widget_minimum(name, layout.zoom);
        if show && layout.enabled {
            let existing = app.get_webview_window(&label);
            let window = existing.or_else(|| {
                let page = format!("index.html?view=widget&widget={name}");
                let size = minimum;
                let mut builder = crate::update_paths::auxiliary(app, &label, page)
                    .title(format!("NEXORA · {}", WIDGET_TITLES[index]))
                    .skip_taskbar(true)
                    .inner_size(size[0], size[1])
                    .min_inner_size(minimum[0], minimum[1])
                    .resizable(false)
                    .focused(false)
                    .always_on_top(layout.pinned);
                let position =
                    layout
                        .position
                        .filter(|&[x, y]| {
                            x.is_finite()
                                && y.is_finite()
                                && app.available_monitors().unwrap_or_default().iter().any(
                                    |monitor| {
                                        let scale = monitor.scale_factor();
                                        let origin = monitor.position();
                                        let size = monitor.size();
                                        let (x, y) = (x * scale, y * scale);
                                        x >= f64::from(origin.x) - 80.0
                                            && y >= f64::from(origin.y) - 40.0
                                            && x < f64::from(origin.x) + f64::from(size.width)
                                            && y < f64::from(origin.y) + f64::from(size.height)
                                    },
                                )
                        })
                        .or_else(|| {
                            monitor.as_ref().map(|monitor| {
                                let scale = monitor.scale_factor();
                                let area = monitor.work_area();
                                vacant_widget_position(
                                    [
                                        f64::from(area.position.x) / scale,
                                        f64::from(area.position.y) / scale,
                                        f64::from(area.size.width) / scale,
                                        f64::from(area.size.height) / scale,
                                    ],
                                    size,
                                    &occupied,
                                )
                            })
                        });
                if let Some([x, y]) = position {
                    builder = builder.position(x, y);
                    occupied.push([x, y, size[0], size[1]]);
                }
                let window = builder.build().ok()?;
                let _ = crate::update_paths::show_auxiliary(&window);
                Some(window)
            });
            if let Some(window) = window {
                let _ = window.set_resizable(false);
                let _ = window.set_min_size(Some(tauri::LogicalSize::new(minimum[0], minimum[1])));
                if let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
                    let width = f64::from(size.width) / scale;
                    let height = f64::from(size.height) / scale;
                    let expanded_farm=*name=="farm"&&height>=minimum[1]-1.0&&height<=174.0*f64::from(layout.zoom.clamp(0.8,1.6))+1.0;
                    if (width-minimum[0]).abs()>1.0 || ((height-minimum[1]).abs()>1.0&&!expanded_farm) {
                        let _ = window.set_size(tauri::LogicalSize::new(minimum[0], minimum[1]));
                    }
                }
                let _ = window.set_always_on_top(layout.pinned);
                let _ = window.set_ignore_cursor_events(layout.passthrough);
                let framed = window.clone();
                let _ = window.run_on_main_thread(move || {
                    crate::update_paths::apply_auxiliary_frame(&framed)
                });
                let _ = window.emit("nexora-refresh", ());
            }
        } else if let Some(window) = app.get_webview_window(&label) {
            let _ = window.destroy();
        }
    }
}

pub fn main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn overlay(app: &AppHandle, name: &str, width: f64, height: f64) -> Result<()> {
    if let Some(window) = app.get_webview_window(name) {
        if name == "notice" {
            let _ = window.emit("nexora-refresh", ());
            return Ok(());
        }
        return window.destroy().map_err(err);
    }
    let page = format!("index.html?view={name}");
    let builder = crate::update_paths::auxiliary(app, name, page)
        .title(if name == "notice" {
            "NEXORA · Игровой помощник"
        } else {
            "NEXORA · Быстрое меню"
        })
        .resizable(false)
        .inner_size(width, height)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(name != "notice");
    let window = builder.build().map_err(err)?;
    crate::update_paths::show_auxiliary(&window).map_err(err)?;
    Ok(())
}

fn assistant_overlay(app:&AppHandle,voice:bool)->Result<()> {
    if let Some(window)=app.get_webview_window("assistant"){
        if voice{window.show().map_err(err)?;window.set_focus().map_err(err)?;window.emit("nexora-voice-start",()).map_err(err)?;return Ok(());}
        return window.destroy().map_err(err);
    }
    let page=format!("index.html?view=assistant&voice={}",if voice{1}else{0});
    let window=crate::update_paths::auxiliary(app,"assistant",page).title("NEXORA AI").resizable(false)
        .inner_size(480.0,650.0).skip_taskbar(true).always_on_top(true).focused(true).build().map_err(err)?;
    crate::update_paths::show_auxiliary(&window).map_err(err)?;
    Ok(())
}

#[tauri::command]
pub async fn native(
    app: AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    name: String,
    data: Value,
) -> Result<Value> {
    match name.as_str() {
        "show" => window.show().map_err(err)?,
        "minimize" => window.minimize().map_err(err)?,
        "maximize" => {
            if window.is_maximized().map_err(err)? {
                window.unmaximize().map_err(err)?
            } else {
                window.maximize().map_err(err)?
            }
        }
        "close" => window.close().map_err(err)?,
        "window-state" => {
            if window.label()!="main"{return Err("Состояние главного окна недоступно".into());}
            #[cfg(windows)]
            {
                let on_main=window.clone();
                window.run_on_main_thread(move||super::backdrop::sync_main_frame(&on_main,true)).map_err(err)?;
            }
            #[cfg(not(windows))]
            window.emit("nexora-window-state",window.is_maximized().map_err(err)?).map_err(err)?;
        }
        "widget-expanded" => {
            if window.label()!="widget-farm" {return Err("Изменение размера доступно только виджету фарма".into());}
            let layout=layouts(&state).get(2).cloned().unwrap_or_default();
            let minimum=widget_minimum("farm",layout.zoom);
            let height=if data["expanded"].as_bool()==Some(true){174.0*f64::from(layout.zoom.clamp(0.8,1.6))}else{minimum[1]};
            window.set_size(tauri::LogicalSize::new(minimum[0],height)).map_err(err)?;
        }
        #[cfg(windows)]
        "backdrop-radius" => {
            let strength = data["strength"]
                .as_u64()
                .filter(|&value| value <= 100)
                .ok_or("Укажите силу размытия от 0 до 100")? as u8;
            let on_main = window.clone();
            let (reply, result) = std::sync::mpsc::sync_channel(1);
            window
                .run_on_main_thread(move || {
                    let _ = reply.send(super::backdrop::set(&on_main, strength));
                })
                .map_err(err)?;
            let outcome=blocking(move || result.recv_timeout(Duration::from_secs(3)).map_err(err)?).await?;
            return serde_json::to_value(outcome).map_err(err);
        }
        #[cfg(windows)]
        "start-menu" => {
            blocking(|| {
                use std::os::windows::process::CommandExt;
                let shortcut = crate::start_menu::register().map_err(err)?;
                std::process::Command::new("explorer.exe")
                    .raw_arg(format!("/select,\"{}\"", shortcut.display()))
                    .spawn()
                    .map_err(err)?;
                Ok(())
            })
            .await?;
        }
        "drag" => window.start_dragging().map_err(err)?,
        "quick" => overlay(&app, "quick", 460.0, 390.0)?,
        "assistant" => {
            assistant_overlay(&app,data["voice"].as_bool().unwrap_or(false))?;
            if window.label()=="quick"{window.destroy().map_err(err)?;}
        }
        "navigate" => {
            main_window(&app);
            let mode = data["mode"].as_str().unwrap_or("");
            app.emit_to("main", "nexora-navigate", mode).map_err(err)?;
            if window.label() != "main" {
                window.destroy().map_err(err)?;
            }
        }
        "widgets" => {
            let state = state.inner().clone();
            let show = data["show"].as_bool().unwrap_or(true);
            apply_widgets(&app, &state, show);
        }
        "farm-widget" => {
            let ledger=open(&state.path)?;
            set_farm_widget(&ledger,data["enabled"].as_bool().unwrap_or(false))?;
            apply_farm_widget(&app,&state);
            let _=app.emit("nexora-refresh",());
            let _=app.emit("nexora-widgets-changed",());
        }
        "autostart" => {
            #[cfg(windows)]
            crate::startup::set_enabled(data["enabled"].as_bool().unwrap_or(false)).map_err(err)?;
        }
        _ => return Err("Неизвестное действие окна".into()),
    }
    Ok(Value::Null)
}

const TRAY_ID: &str = "nexora";

/// Never hide the main window into a tray that failed to register.
pub fn tray_available(app: &AppHandle) -> bool {
    app.tray_by_id(TRAY_ID).is_some()
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    use tauri::{
        menu::{Menu, MenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    };
    let show = MenuItem::with_id(app, "show", "Открыть NEXORA", true, None::<&str>)?;
    let quick = MenuItem::with_id(app, "quick", "Быстрое меню", true, None::<&str>)?;
    let widgets = MenuItem::with_id(app, "widgets", "Показать виджеты", true, None::<&str>)?;
    let sync = MenuItem::with_id(app, "sync", "Синхронизировать", true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "exit", "Выйти", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quick, &widgets, &sync, &exit])?;
    let mut tray = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("NEXORA")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => main_window(app),
            "quick" => {
                let _ = overlay(app, "quick", 460.0, 390.0);
            }
            "widgets" => apply_widgets(app, &app.state::<State>(), true),
            "sync" => {
                let state = app.state::<State>().inner().clone();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = blocking(move || super::media::sync(&state, false)).await;
                    let _ = app.emit("nexora-refresh", ());
                    let _ = app.emit("nexora-photo-refresh", ());
                });
            }
            "exit" => {
                remember_widgets(app, &app.state::<State>(), None);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn setup(
    app: &AppHandle,
    state: &State,
    tray_start: bool,
) -> std::result::Result<bool, Box<dyn std::error::Error>> {
    // A missing shell notification area (including shell replacements) must
    // not make the actual desktop application unusable. Only tray/menu setup
    // failures are recoverable here; the remaining initialization still
    // propagates its own errors normally.
    if let Err(error) = setup_tray(app) {
        use std::io::Write;
        let _ = writeln!(std::io::stderr().lock(), "NEXORA: system tray unavailable: {error}");
    }
    let has_tray = tray_available(app);
    let tray_start = tray_start && has_tray;
    if !tray_start {
        apply_widgets(app, state, true);
    }
    let handle = app.clone();
    let state = state.clone();
    std::thread::Builder::new()
        .name("nexora-service".into())
        .spawn(move || monitor(handle, state, tray_start))?;
    Ok(has_tray)
}

fn monitor(app: AppHandle, state: State, tray_start: bool) {
    use std::sync::atomic::Ordering;
    #[cfg(windows)]
    let mut monitor_options = read_options(&state);
    #[cfg(windows)]
    let worker = crate::game_monitor::Worker::new(
        crate::game_monitor::RootWake::new(app.clone()),
        monitor_options.clone(),
    )
    .ok();
    let mut last_check = std::time::Instant::now();
    let mut next_checkpoint = std::time::Instant::now() + Duration::from_secs(30);
    let mut next_sync = std::time::Instant::now();
    let mut game_widgets_open = false;
    let mut achievement_presenter=achievement_notice::Presenter::default();
    loop {
        std::thread::sleep(Duration::from_millis(400));
        achievement_presenter.tick(&app,&state);
        #[cfg(windows)]
        if let Some(worker) = &worker {
            if last_check.elapsed() >= Duration::from_secs(3) {
                last_check = std::time::Instant::now();
                let options = read_options(&state);
                if options != monitor_options {
                    worker.reconfigure(options.clone());
                    monitor_options = options;
                }
            }
            for event in worker.events() {
                use crate::game_monitor::Event;
                match event {
                    Event::QuickMenu => {
                        let hidden = app
                            .get_webview_window("main")
                            .is_some_and(|window| matches!(window.is_visible(), Ok(false)));
                        if hidden && !state.game.load(Ordering::Relaxed) {
                            main_window(&app);
                        } else {
                            let _ = overlay(&app, "quick", 460.0, 390.0);
                        }
                    }
                    Event::HotkeyUnavailable => {
                        let _ = app.emit("nexora-hotkey-error", ());
                    }
                    Event::Assistant(voice)=>{let _=assistant_overlay(&app,voice);}
                    Event::Game(running) => {
                        state.game.store(running, Ordering::Relaxed);
                        if running {super::ollama_backend::stop_for_game();}
                        let db = open(&state.path).ok();
                        let option = |key| {
                            db.as_ref()
                                .and_then(|ledger| setting(ledger, key).ok().flatten())
                        };
                        if running && option("game_widgets").as_deref() == Some("1") {
                            apply_widgets(&app, &state, true);
                            game_widgets_open = tray_start;
                        }
                        if !running && game_widgets_open {
                            apply_widgets(&app, &state, false);
                            game_widgets_open = false;
                        }
                        let _ = app.emit("nexora-refresh", ());
                    }
                }
            }
        }
        if std::time::Instant::now() >= next_checkpoint {
            next_checkpoint = std::time::Instant::now() + Duration::from_secs(30);
            if let Ok(ledger) = open(&state.path) {
                if let Ok(Some(server)) = ledger.active_server() {
                    let clock = super::now();
                    if let Ok(sessions) = ledger.farm_sessions(&server, clock) {
                        for session in sessions.iter().filter(|session| {
                            session.state == nexora::FarmState::Running
                                && !super::farm_needs_confirmation(&ledger, session, state.started)
                        }) {
                            let _ = ledger.set_local_setting(
                                &format!("farm_checkpoint/{}", session.id),
                                &clock.to_string(),
                            );
                        }
                    }
                }
            }
        }
        if std::time::Instant::now() >= next_sync {
            next_sync = std::time::Instant::now() + Duration::from_secs(60);
            let state = state.clone();
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                match super::media::sync(&state, true) {
                    Ok(status) if status["refreshed"].as_bool() == Some(true) => {
                        let _ = app.emit("nexora-refresh", ());
                        let _ = app.emit("nexora-photo-refresh", ());
                    }
                    Err(_) => { let _ = app.emit("nexora-cloud-session-invalid", ()); }
                    _ => {}
                }
            });
        }
    }
}

#[cfg(windows)]
fn read_options(state: &State) -> crate::game_monitor::Options {
    let db = open(&state.path).ok();
    let option = |key| db.as_ref().and_then(|db| setting(db, key).ok().flatten());
    let names =
        option("game_processes").unwrap_or_else(|| crate::game_monitor::GAME_PROCESSES.into());
    let hotkey = option("game_hotkey").unwrap_or_else(|| "N".into());
    let key=|name:&'static str|option(name).and_then(|value|value.as_bytes().first().copied().filter(u8::is_ascii_uppercase));
    crate::game_monitor::Options {
        names: crate::game_monitor::process_names(&names),
        hotkey: hotkey
            .as_bytes()
            .first()
            .copied()
            .filter(u8::is_ascii_uppercase),
        ai_hotkey:key("ai_hotkey"),
        voice_hotkey:key("ai_voice_hotkey"),
    }
}
