use std::{
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use tauri::Manager;
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
            StructuredStorage::PROPVARIANT, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
            STGM_READ,
        },
        UI::Shell::{
            FOLDERID_Programs, IShellLinkW, PropertiesSystem::IPropertyStore, SHGetKnownFolderPath,
            SetCurrentProcessExplicitAppUserModelID, ShellLink, KF_FLAG_DEFAULT,
        },
    },
};

const APP_ID: &str = "com.nexora.desktop";
const ACTIVATE: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 31;

pub fn identify() {
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID)) };
}

pub fn listen_for_activation(window: &tauri::WebviewWindow) {
    use windows_sys::Win32::{
        Foundation::HWND,
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::WM_NCDESTROY,
        },
    };
    unsafe extern "system" fn dispatch(
        hwnd: HWND,
        message: u32,
        w: usize,
        l: isize,
        subclass: usize,
        data: usize,
    ) -> isize {
        let app = data as *mut tauri::AppHandle;
        if message == ACTIVATE {
            let owned = (*app).clone();
            let _ = (*app).run_on_main_thread(move || crate::desktop::native::main_window(&owned));
            return 0;
        }
        if message == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(dispatch), subclass);
            drop(Box::from_raw(app));
        }
        DefSubclassProc(hwnd, message, w, l)
    }
    if let Ok(hwnd) = window.hwnd() {
        let app = Box::into_raw(Box::new(window.app_handle().clone()));
        unsafe {
            if SetWindowSubclass(hwnd.0.cast(), Some(dispatch), 1, app as usize) == 0 {
                drop(Box::from_raw(app));
            }
        }
    }
}

pub fn activate_existing() -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HWND, LPARAM},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
            PostMessageW,
        },
    };
    struct Match {
        executable: PathBuf,
        window: HWND,
        pid: u32,
    }
    unsafe extern "system" fn find(window: HWND, context: LPARAM) -> i32 {
        let candidate = &mut *(context as *mut Match);
        let mut title = [0u16; 32];
        if GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) != 6
            || title[..6] != [78, 69, 88, 79, 82, 65]
        {
            return 1;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        if pid == std::process::id() {
            return 1;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return 1;
        }
        let mut image = vec![0u16; 32768];
        let mut length = image.len() as u32;
        let read = QueryFullProcessImageNameW(process, 0, image.as_mut_ptr(), &mut length);
        CloseHandle(process);
        if read != 0
            && PathBuf::from(std::ffi::OsString::from_wide(&image[..length as usize]))
                .canonicalize()
                .ok()
                .as_ref()
                == Some(&candidate.executable)
        {
            candidate.window = window;
            candidate.pid = pid;
            return 0;
        }
        1
    }
    let Ok(executable) = std::env::current_exe().and_then(|path| path.canonicalize()) else {
        return false;
    };
    let mut matched = Match {
        executable,
        window: std::ptr::null_mut(),
        pid: 0,
    };
    unsafe {
        EnumWindows(Some(find), (&mut matched as *mut Match) as LPARAM);
        if matched.window.is_null() {
            return false;
        }
        AllowSetForegroundWindow(matched.pid);
        PostMessageW(matched.window, ACTIVATE, 0, 0) != 0
    }
}

pub fn register() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let programs = unsafe {
        let value = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None)?;
        let path = PathBuf::from(std::ffi::OsString::from_wide(value.as_wide()));
        CoTaskMemFree(Some(value.0.cast()));
        path
    };
    let path = programs.join("NEXORA").join("NEXORA.lnk");
    write_shortcut(&std::env::current_exe()?, &path)?;
    Ok(path)
}

fn write_shortcut(exe: &Path, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }
    let folder = path.parent().ok_or("Нет папки ярлыка")?;
    std::fs::create_dir_all(folder)?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _com = Com;
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        let save_to = HSTRING::from(path.as_os_str());
        if path.is_file() {
            let existing_link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            existing_link
                .cast::<IPersistFile>()?
                .Load(&save_to, STGM_READ)?;
            let mut target = [0u16; 32768];
            existing_link.GetPath(&mut target, std::ptr::null_mut(), 0)?;
            let len = target
                .iter()
                .position(|entry| *entry == 0)
                .unwrap_or(target.len());
            let existing = PathBuf::from(std::ffi::OsString::from_wide(&target[..len]));
            // Preserve an existing valid installation when a separate Portable copy is opened.
            if existing.is_file() && existing.canonicalize()? != exe.canonicalize()? {
                return Ok(());
            }
        }
        let target = HSTRING::from(exe.as_os_str());
        link.SetPath(&target)?;
        link.SetWorkingDirectory(&HSTRING::from(
            exe.parent().ok_or("Нет папки NEXORA")?.as_os_str(),
        ))?;
        link.SetIconLocation(&target, 0)?;
        link.SetDescription(&HSTRING::from("NEXORA — финансовый помощник Majestic RP"))?;
        let properties: IPropertyStore = link.cast()?;
        properties.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(APP_ID))?;
        properties.Commit()?;
        file.Save(&save_to, true)?;
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn shortcut_contains_the_registered_app_id() -> Result<(), Box<dyn std::error::Error>> {
    use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
    let folder = std::env::temp_dir().join(format!("nexora-shortcut-{}", uuid::Uuid::new_v4()));
    let path = folder.join("NEXORA.lnk");
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let exe = std::env::current_exe()?;
        write_shortcut(&exe, &path)?;
        write_shortcut(&exe, &path)?;
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let actual = (|| -> windows::core::Result<String> {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                link.cast::<IPersistFile>()?
                    .Load(&HSTRING::from(path.as_os_str()), STGM_READ)?;
                let property = link
                    .cast::<IPropertyStore>()?
                    .GetValue(&PKEY_AppUserModel_ID)?;
                let value = PropVariantToStringAlloc(&property)?;
                let text = value.to_string();
                CoTaskMemFree(Some(value.0.cast()));
                Ok(text?)
            })();
            CoUninitialize();
            assert_eq!(actual?, APP_ID);
        }
        Ok(())
    })();
    std::fs::remove_file(&path).ok();
    std::fs::remove_dir(&folder).ok();
    result
}
