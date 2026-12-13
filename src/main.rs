#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod desktop;
#[cfg(windows)]
mod game_monitor;
mod listing;
#[cfg(windows)]
mod startup;
mod updates;

use std::sync::{atomic::AtomicBool, Arc, Mutex};
use tauri::Manager;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let state = desktop::State {
        path: desktop::data_path()?,
        started: desktop::now(),
        cloud: Arc::new(Mutex::new(())),
        game: Arc::new(AtomicBool::new(false)),
    };
    let tray_start = std::env::args_os().any(|value| value == "--tray");
    tauri::Builder::default()
        .manage(state)
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    let state = window.state::<desktop::State>();
                    let hidden = desktop::open(&state.path)
                        .ok()
                        .and_then(|db| desktop::setting(&db, "close_to_tray").ok().flatten())
                        .as_deref()
                        == Some("1");
                    if hidden {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        desktop::native::remember_widgets(window.app_handle(), &state, None);
                        window.app_handle().exit(0);
                    }
                }
            }
        })
        .setup(move |app| {
            let state = app.state::<desktop::State>();
            if let Some(window) = app.get_webview_window("main") {
                if !tray_start || desktop::open(&state.path).is_err() {
                    window.show()?;
                }
            }
            desktop::native::setup(app.handle(), &state, tray_start)
        })
        .invoke_handler(tauri::generate_handler![
            desktop::bootstrap,
            desktop::workspace,
            desktop::history,
            desktop::actions::action,
            desktop::media::cloud,
            desktop::media::storage,
            desktop::media::photo,
            desktop::media::preferences,
            desktop::native::native
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
