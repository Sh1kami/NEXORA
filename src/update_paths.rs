use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const CONTROL: &str = ".nexora-update";
#[allow(dead_code)]
pub const APP: &str = "Nexora.exe";
pub const UPDATER: &str = "update.exe";
pub const RECOVERY: &str = "update-recovery.exe";

pub fn initialize_transparent_webview() {
    #[cfg(windows)]
    std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "00000000");
}

pub fn auxiliary<'a, M: tauri::Manager<tauri::Wry>>(
    manager: &'a M,
    label: &str,
    page: String,
) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, M> {
    tauri::WebviewWindowBuilder::new(manager, label, tauri::WebviewUrl::App(page.into()))
        .decorations(false)
        .transparent(true)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .shadow(false)
        .visible(false)
}

pub fn root() -> io::Result<PathBuf> {
    std::env::current_exe()?
        .parent()
        .ok_or(io::ErrorKind::NotFound.into())
        .and_then(Path::canonicalize)
}

pub fn show_auxiliary(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        let owned = window.clone();
        window.on_window_event(move |event| {
            if matches!(
                event,
                tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. } | tauri::WindowEvent::Focused(_)
            ) {
                apply_auxiliary_frame(&owned);
            }
        });
    }
    let owned = window.clone();
    window.run_on_main_thread(move || {
        #[cfg(windows)]
        if let Ok(hwnd) = owned.hwnd() {
            use windows_sys::Win32::UI::Shell::SetWindowSubclass;
            unsafe {
                SetWindowSubclass(hwnd.0.cast(), Some(frameless_style), 1, 0);
            }
        }
        apply_auxiliary_frame(&owned);
        let _ = owned.show();
    })
}

#[cfg(windows)]
const FRAME: u32 = {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME
};

#[cfg(windows)]
unsafe extern "system" fn frameless_style(
    hwnd: windows_sys::Win32::Foundation::HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
    subclass: usize,
    _: usize,
) -> isize {
    use windows_sys::Win32::UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass},
        WindowsAndMessaging::{GWL_STYLE, STYLESTRUCT, WM_NCDESTROY, WM_STYLECHANGING,WM_NCCALCSIZE,WM_NCPAINT,WM_NCACTIVATE},
    };
    if message == WM_STYLECHANGING && (wparam as i32) == GWL_STYLE && lparam != 0 {
        (*(lparam as *mut STYLESTRUCT)).styleNew &= !FRAME;
    }
    if message == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(frameless_style), subclass);
    }
    if matches!(message,WM_NCCALCSIZE|WM_NCPAINT){return 0;}
    if message==WM_NCACTIVATE{return DefSubclassProc(hwnd,message,wparam,-1);}
    DefSubclassProc(hwnd, message, wparam, lparam)
}

pub fn apply_auxiliary_frame(window: &tauri::WebviewWindow) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn},
            UI::WindowsAndMessaging::{
                GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
            },
        };
        let (Ok(hwnd), Ok(scale)) = (window.hwnd(), window.scale_factor()) else {
            return;
        };
        let hwnd = hwnd.0.cast();
        unsafe {
            use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute,DWMWA_BORDER_COLOR};
            let border_none:u32=0xfffffffe;
            let _=DwmSetWindowAttribute(windows::Win32::Foundation::HWND(hwnd),DWMWA_BORDER_COLOR,(&border_none as *const u32).cast(),std::mem::size_of::<u32>() as u32);
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let frame = FRAME as isize;
            if style & frame != 0 {
                SetWindowLongPtrW(hwnd, GWL_STYLE, style & !frame);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                );
            }
            if let Ok(size) = window.inner_size() {
                let curve = (44.0 * scale).round() as i32;
                let region = CreateRoundRectRgn(
                    0,
                    0,
                    size.width as i32 + 1,
                    size.height as i32 + 1,
                    curve,
                    curve,
                );
                if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
                    DeleteObject(region);
                }
            }
        }
    }
}

pub fn safe(path: &Path, directory: bool) -> io::Result<bool> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(value) => value,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Reparse point",
            ));
        }
    }
    if metadata.file_type().is_symlink()
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unexpected file type",
        ));
    }
    Ok(true)
}

pub fn directory(path: &Path) -> io::Result<()> {
    if !safe(path, true)? {
        match fs::create_dir(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        if !safe(path, true)? {
            return Err(io::ErrorKind::NotFound.into());
        }
    }
    Ok(())
}

pub fn command(executable: &Path) -> std::process::Command {
    let mut command = std::process::Command::new(executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

#[allow(dead_code)]
pub fn data(root: &Path) -> io::Result<PathBuf> {
    let portable = root.join("nexora-data");
    let installed = safe(&root.join("nexora-installed"), false)?;
    let portable_exists = safe(&portable, true)?;
    if !installed && (portable_exists || fs::create_dir(&portable).is_ok()) {
        return Ok(portable.join("ledger.sqlite3"));
    }
    let profile = std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("Nexora");
    safe(&profile, true)?;
    Ok(profile.join("ledger.sqlite3"))
}
