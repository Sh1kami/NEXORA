use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{io, ptr::null_mut, sync::mpsc, thread};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        Threading::GetCurrentThreadId,
    },
    UI::{
        Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_NOREPEAT},
        WindowsAndMessaging::{
            GetMessageW, IsWindowVisible, KillTimer, PeekMessageW, PostMessageW,
            PostThreadMessageW, SetTimer, MSG, PM_NOREMOVE, WM_APP, WM_HOTKEY, WM_PAINT, WM_QUIT,
            WM_TIMER,
        },
    },
};

const RECONFIGURE: u32 = WM_APP + 17;
const HOTKEY: i32 = 1;
pub const GAME_PROCESSES: &str = "GTA5.exe, GTA5_Enhanced.exe, ragemp_v.exe";

#[derive(Clone)]
pub struct RootWake {
    context: egui::Context,
    window: Option<isize>,
}

impl RootWake {
    pub fn new(context: &eframe::CreationContext<'_>) -> Self {
        let window = context
            .window_handle()
            .ok()
            .and_then(|handle| match handle.as_raw() {
                RawWindowHandle::Win32(window) => Some(window.hwnd.get()),
                _ => None,
            });
        Self {
            context: context.egui_ctx.clone(),
            window,
        }
    }

    pub fn request(&self) {
        self.context.request_repaint_of(egui::ViewportId::ROOT);
        if let Some(window) = self.window {
            let hwnd = window as windows_sys::Win32::Foundation::HWND;
            // A hidden winit root does not receive the normal redraw notification.
            unsafe {
                if IsWindowVisible(hwnd) == 0 {
                    PostMessageW(hwnd, WM_PAINT, 0, 0);
                }
            }
        }
    }
}

#[derive(PartialEq, Eq, Clone)]
pub struct Options {
    pub names: Vec<String>,
    pub hotkey: Option<u8>,
}

pub enum Event {
    Game(bool),
    QuickMenu,
    HotkeyUnavailable,
}

pub struct Worker {
    thread: u32,
    join: Option<thread::JoinHandle<()>>,
    events: mpsc::Receiver<Event>,
    options: mpsc::Sender<Options>,
}

impl Worker {
    pub fn new(wake: RootWake, initial: Options) -> io::Result<Self> {
        let (send, events) = mpsc::channel();
        let (options, updates) = mpsc::channel();
        let (ready, id) = mpsc::sync_channel(1);
        let join = thread::Builder::new()
            .name("nexora-game-monitor".into())
            .spawn(move || {
                run(&wake, initial, send, updates, ready);
            })?;
        let thread = id.recv().map_err(io::Error::other)?;
        Ok(Self {
            thread,
            join: Some(join),
            events,
            options,
        })
    }

    pub fn reconfigure(&self, options: Options) {
        if self.options.send(options).is_ok() {
            // The worker has initialized its thread message queue.
            unsafe {
                PostThreadMessageW(self.thread, RECONFIGURE, 0, 0);
            }
        }
    }

    pub fn events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // WM_QUIT ends GetMessageW and unregisters this thread's hotkey.
        unsafe {
            PostThreadMessageW(self.thread, WM_QUIT, 0, 0);
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn run(
    wake: &RootWake,
    initial: Options,
    send: mpsc::Sender<Event>,
    updates: mpsc::Receiver<Options>,
    ready: mpsc::SyncSender<u32>,
) {
    let mut current = initial;
    let mut message = MSG::default();
    // No HWND is needed. This thread has a private message queue.
    let timer = unsafe {
        PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE);
        if ready.send(GetCurrentThreadId()).is_err() {
            return;
        }
        SetTimer(null_mut(), 0, 3_000, None)
    };
    let event = |event| {
        if send.send(event).is_ok() {
            wake.request();
        }
    };
    let register = |key: Option<u8>| {
        if let Some(key) = key {
            // MOD_NOREPEAT prevents holding a shortcut from reopening the menu.
            if unsafe { RegisterHotKey(null_mut(), HOTKEY, MOD_ALT | MOD_NOREPEAT, u32::from(key)) }
                == 0
            {
                event(Event::HotkeyUnavailable);
            }
        }
    };
    register(current.hotkey);
    let mut running = false;
    let mut sample = |names: &[String]| {
        if let Ok(next) = game_running(names) {
            if next != running {
                running = next;
                event(Event::Game(next));
            }
        }
    };
    sample(&current.names);
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        match message.message {
            WM_HOTKEY if message.wParam == HOTKEY as usize => event(Event::QuickMenu),
            WM_TIMER if message.wParam == timer => sample(&current.names),
            RECONFIGURE => {
                if let Some(next) = updates.try_iter().last() {
                    if next.hotkey != current.hotkey {
                        // Registration belongs to this thread and must be replaced here.
                        unsafe {
                            UnregisterHotKey(null_mut(), HOTKEY);
                        }
                        register(next.hotkey);
                    }
                    current = next;
                    sample(&current.names);
                }
            }
            _ => {}
        }
    }
    unsafe {
        if timer != 0 {
            KillTimer(null_mut(), timer);
        }
        UnregisterHotKey(null_mut(), HOTKEY);
    }
}

pub fn process_names(input: &str) -> Vec<String> {
    let mut names: Vec<_> = input
        .split([',', ';', '\n'])
        .map(str::trim)
        .filter(|name| {
            !name.is_empty()
                && !name.contains(['/', '\\', ':'])
                && name.to_lowercase().ends_with(".exe")
                && name.chars().count() <= 255
        })
        .take(32)
        .map(str::to_lowercase)
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

fn game_running(names: &[String]) -> io::Result<bool> {
    if names.is_empty() {
        return Ok(false);
    }
    // Only executable basenames from the process list are queried.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..PROCESSENTRY32W::default()
    };
    let mut present = unsafe { Process32FirstW(snapshot, &mut entry) };
    let mut found = false;
    while present != 0 {
        let length = entry
            .szExeFile
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..length]).to_lowercase();
        if names.contains(&name) {
            found = true;
            break;
        }
        present = unsafe { Process32NextW(snapshot, &mut entry) };
    }
    unsafe {
        CloseHandle(snapshot);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executable_matching_reads_the_system_snapshot() -> io::Result<()> {
        let executable = std::env::current_exe()?;
        let name = executable
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_uppercase();
        assert!(game_running(&process_names(&name))?);
        assert!(!game_running(&process_names(
            "NEXORA-absent-process-probe.exe"
        ))?);
        assert!(process_names("C:\\gta.exe, https://gta.exe, query.dll").is_empty());
        Ok(())
    }
}
