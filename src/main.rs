#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod desktop;
#[cfg(windows)]
mod afk_monitor;
#[cfg(windows)]
mod game_monitor;
mod listing;
#[cfg(windows)]
mod start_menu;
#[cfg(windows)]
mod startup;
mod update_paths;
mod updates;

use std::sync::{atomic::AtomicBool, Arc, Mutex};
use tauri::Manager;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    update_paths::initialize_transparent_webview();
    let probe = std::env::args_os().any(|value| value == "--update-probe");
    let tray_start = std::env::args_os().any(|value| value == "--tray");
    #[cfg(windows)]
    if !probe {
        start_menu::identify();
    }
    let _install_lock = if probe {
        None
    } else {
        match updates::lock_installation() {
            Ok(lock) => lock,
            Err(error) => {
                #[cfg(windows)]
                if !tray_start && start_menu::activate_existing() {
                    return Ok(());
                }
                return Err(error.into());
            }
        }
    };
    let state = desktop::State {
        path: if probe {
            updates::probe_path()?
        } else {
            desktop::data_path()?
        },
        started: desktop::now(),
        cloud: Arc::new(Mutex::new(())),
        game: Arc::new(AtomicBool::new(false)),
    };
    if !probe {
        desktop::media::finish_local_reset(&state.path)?;
    }
    tauri::Builder::default()
        .manage(state)
        .on_window_event(|window, event| {
            #[cfg(windows)]
            if matches!(event, tauri::WindowEvent::Destroyed) {
                desktop::backdrop::remove(window.label());
            }
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    let state = window.state::<desktop::State>();
                    let hidden = desktop::native::tray_available(window.app_handle())
                        && desktop::open(&state.path).ok().is_some_and(|db| {
                            db.active_server().ok().flatten().is_some()
                                && desktop::setting(&db, "close_to_tray")
                                    .ok()
                                    .flatten()
                                    .as_deref()
                                    != Some("0")
                        });
                    desktop::native::remember_widgets(window.app_handle(), &state, None);
                    if hidden {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        window.app_handle().exit(0);
                    }
                }
            }
            if window.label().starts_with("widget-")
                && matches!(event, tauri::WindowEvent::CloseRequested { .. })
            {
                desktop::native::remember_widgets(
                    window.app_handle(),
                    &window.state::<desktop::State>(),
                    Some(window.label()),
                );
                use tauri::Emitter;
                let _ = window
                    .app_handle()
                    .emit_to("main", "nexora-widgets-changed", ());
            }
        })
        .setup(move |app| {
            let state = app.state::<desktop::State>();
            let window =
                tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                    .build()?;
            #[cfg(windows)]
            desktop::backdrop::install_main_frame(&window);
            #[cfg(windows)]
            if !probe {
                start_menu::listen_for_activation(&window);
            }
            if !probe && (!tray_start || desktop::open(&state.path).is_err()) {
                window.show()?;
            }
            if probe {
                return Ok(());
            }
            let has_tray = desktop::native::setup(app.handle(), &state, tray_start)?;
            if tray_start && !has_tray {
                // Autostart cannot leave NEXORA running invisibly if the
                // tray could not be created.
                window.show()?;
            }
            #[cfg(windows)]
            desktop::farm_capture::start(app.handle().clone(),state.inner().clone());
            #[cfg(windows)]
            desktop::afk_monitor::start(app.handle().clone(),state.inner().clone());
            desktop::legal::start(app.handle().clone(), state.path.clone());
            desktop::vexora::start_watchdog(app.handle().clone(),state.inner().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            desktop::bootstrap,
            desktop::app_details,
            desktop::project_link,
            desktop::workspace,
            desktop::history,
            desktop::actions::action,
            desktop::media::cloud,
            desktop::google_drive::google_drive,
            desktop::assistant::assistant,
            desktop::speech::speech,
            desktop::legal::legal,
            desktop::media::storage,
            desktop::media::photo,
            desktop::media::preferences,
            desktop::native::native,
            desktop::vexora::get_vexora_access,
            desktop::vexora::get_vexora_status,
            desktop::vexora::start_vexora,
            desktop::vexora::stop_vexora,
            #[cfg(windows)]
            desktop::farm_capture::farm_capture,
            #[cfg(windows)]
            desktop::afk_monitor::afk_monitor,
            updates::update_command
        ])
        .build(tauri::generate_context!())?
        .run(|_, event| {
            if matches!(event, tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit) {
                desktop::vexora::shutdown();
            }
        });
    Ok(())
}
