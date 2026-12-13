use super::{blocking, err, open, setting, Result, State};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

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
    framed: bool,
    opacity: u8,
    zoom: f32,
    size: [f64; 2],
    position: Option<[f64; 2]>,
}

impl Default for WidgetLayout {
    fn default() -> Self {
        Self {
            enabled: false,
            pinned: true,
            passthrough: false,
            framed: false,
            opacity: 244,
            zoom: 1.0,
            size: [340.0, 174.0],
            position: None,
        }
    }
}

#[cfg(windows)]
fn acrylic() -> tauri::utils::config::WindowEffectsConfig {
    tauri::window::EffectsBuilder::new()
        .effect(tauri::window::Effect::Acrylic)
        .color(tauri::window::Color(24, 27, 42, 180))
        .build()
}

#[cfg(windows)]
fn acrylic_enabled(state: &State) -> bool {
    open(&state.path)
        .ok()
        .and_then(|db| setting(&db, "ui_effects").ok().flatten())
        .as_deref() != Some("minimal")
}

fn layouts(state: &State) -> Vec<WidgetLayout> {
    open(&state.path)
        .ok()
        .and_then(|db| setting(&db, "widgets_layout").ok().flatten())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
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
    if !show {
        remember_widgets(app, state, None);
    }
    let config = layouts(state);
    #[cfg(windows)]
    let use_acrylic = acrylic_enabled(state);
    for (index, name) in WIDGETS.iter().enumerate() {
        let label = format!("widget-{name}");
        let layout = config.get(index).cloned().unwrap_or_default();
        if show && layout.enabled {
            let existing = app.get_webview_window(&label);
            let window = existing.or_else(|| {
                let page = format!("index.html?view=widget&widget={name}");
                let mut builder =
                    WebviewWindowBuilder::new(app, &label, WebviewUrl::App(page.into()))
                        .title(format!("NEXORA · {}", WIDGET_TITLES[index]))
                        .decorations(layout.framed)
                        .transparent(!layout.framed)
                        .skip_taskbar(true)
                        .inner_size(
                            layout.size[0].clamp(200.0, 1600.0),
                            layout.size[1].clamp(120.0, 1200.0),
                        )
                        .min_inner_size(200.0, 120.0)
                        .focused(false)
                        .always_on_top(layout.pinned);
                if let Some([x, y]) = layout.position {
                    if x.is_finite()
                        && y.is_finite()
                        && app
                            .available_monitors()
                            .unwrap_or_default()
                            .iter()
                            .any(|monitor| {
                                let scale = monitor.scale_factor();
                                let origin = monitor.position();
                                let size = monitor.size();
                                let (x, y) = (x * scale, y * scale);
                                x >= f64::from(origin.x) - 80.0
                                    && y >= f64::from(origin.y) - 40.0
                                    && x < f64::from(origin.x) + f64::from(size.width)
                                    && y < f64::from(origin.y) + f64::from(size.height)
                            })
                    {
                        builder = builder.position(x, y);
                    }
                }
                #[cfg(windows)]
                if !layout.framed && use_acrylic {
                    builder = builder.effects(acrylic());
                }
                builder.build().ok()
            });
            if let Some(window) = window {
                let _ = window.set_always_on_top(layout.pinned);
                let _ = window.set_decorations(layout.framed);
                let _ = window.set_ignore_cursor_events(layout.passthrough);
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
    let builder = WebviewWindowBuilder::new(app, name, WebviewUrl::App(page.into()))
        .title(if name == "notice" {
            "NEXORA · Игровой помощник"
        } else {
            "NEXORA · Быстрое меню"
        })
        .transparent(true)
        .decorations(false)
        .resizable(false)
        .inner_size(width, height)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(name != "notice");
    #[cfg(windows)]
    let builder = if acrylic_enabled(&app.state::<State>()) { builder.effects(acrylic()) } else { builder };
    builder.build().map_err(err)?;
    Ok(())
}

#[tauri::command]
pub async fn native(
    app: AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, State>,
    name: String,
    data: Value,
) -> Result<()> {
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
        "close" => {
            if window.label().starts_with("widget-") {
                remember_widgets(&app, &state, Some(window.label()));
            }
            window.close().map_err(err)?;
        }
        "drag" => window.start_dragging().map_err(err)?,
        "quick" => overlay(&app, "quick", 460.0, 390.0)?,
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
        "autostart" => {
            #[cfg(windows)]
            crate::startup::set_enabled(data["enabled"].as_bool().unwrap_or(false)).map_err(err)?;
        }
        _ => return Err("Неизвестное действие окна".into()),
    }
    Ok(())
}

pub fn setup(
    app: &AppHandle,
    state: &State,
    tray_start: bool,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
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
    let mut tray = TrayIconBuilder::with_id("nexora")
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
                    let _ = blocking(move || super::media::sync(&state)).await;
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
    if !tray_start {
        apply_widgets(app, state, true);
    }
    let handle = app.clone();
    let state = state.clone();
    std::thread::Builder::new()
        .name("nexora-service".into())
        .spawn(move || monitor(handle, state, tray_start))?;
    Ok(())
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
    loop {
        std::thread::sleep(Duration::from_millis(400));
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
                        let _ = overlay(&app, "quick", 460.0, 390.0);
                    }
                    Event::HotkeyUnavailable => {
                        let _ = app.emit("nexora-hotkey-error", ());
                    }
                    Event::Game(running) => {
                        state.game.store(running, Ordering::Relaxed);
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
                        if option("game_notices").as_deref() != Some("0") {
                            let _ = overlay(&app, "notice", 420.0, 174.0);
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
                if let Ok(status) = super::media::sync(&state) {
                    if status["refreshed"].as_bool() == Some(true) {
                        let _ = app.emit("nexora-refresh", ());
                        let _ = app.emit("nexora-photo-refresh", ());
                    }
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
    crate::game_monitor::Options {
        names: crate::game_monitor::process_names(&names),
        hotkey: hotkey
            .as_bytes()
            .first()
            .copied()
            .filter(u8::is_ascii_uppercase),
    }
}
