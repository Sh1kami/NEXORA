//! Optional local VEXORA module. No game-client integration, external network
//! download, arbitrary executable path, or client-decided payment restriction.
//! Access requires a current verified server entitlement for the Google profile.
mod entitlement;
pub use entitlement::{Access as VexoraAccess,Suspension as AccessSuspension};
use tauri::Manager;
use serde::Serialize;

type Result<T> = std::result::Result<T, String>;

#[derive(Serialize)]
pub struct Status {
    state: &'static str,
    detail: Option<String>,
}

impl Status {
    fn new(state: &'static str, detail: Option<&str>) -> Self {
        Self { state, detail: detail.map(str::to_owned) }
    }
}

#[derive(Serialize)]
pub struct Connection {
    url: String,
    token: String,
    generation: String,
}

/// Only the local, top-level main window may start the sidecar or see its
/// ephemeral capability. Tauri's IPC also rejects remote frames by default.
fn trusted_origin(window: &tauri::WebviewWindow) -> Result<String> {
    if window.label() != "main" {
        return Err("VEXORA доступна только в основном окне NEXORA".into());
    }
    let origin = window.url().map_err(|_| "Не удалось определить источник окна")?
        .origin().ascii_serialization();
    if matches!(origin.as_str(), "http://tauri.localhost" | "https://tauri.localhost")
        || (cfg!(debug_assertions) && origin == "http://localhost:1420") {
        Ok(origin)
    } else {
        Err("Источник окна VEXORA не разрешён".into())
    }
}

#[tauri::command]
pub async fn get_vexora_access(window:tauri::WebviewWindow,state:tauri::State<'_,super::State>)->Result<VexoraAccess>{
    trusted_origin(&window)?;
    #[cfg(windows)] {
        let app=window.app_handle().clone();let state=state.inner().clone();
        super::blocking(move||Ok(entitlement::check(&app,&state))).await
    }
    #[cfg(not(windows))] {let _=state;Ok(entitlement::denied())}
}

#[tauri::command]
pub async fn get_vexora_status(window: tauri::WebviewWindow) -> Result<Status> {
    trusted_origin(&window)?;
    #[cfg(windows)]
    {
        if entitlement::current().is_none(){
            return Ok(Status::new("unavailable",Some("Требуется подтверждённый профиль Google.")));
        }
        super::blocking(platform::status).await
    }
    #[cfg(not(windows))]
    { Ok(Status::new("unavailable", Some("Встроенный VEXORA доступен в Windows"))) }
}

#[tauri::command]
pub async fn start_vexora(window: tauri::WebviewWindow,state:tauri::State<'_,super::State>) -> Result<Connection> {
    let origin = trusted_origin(&window)?;
    #[cfg(windows)]
    {
        let app=window.app_handle().clone();let state=state.inner().clone();
        super::blocking(move || {
            // Always request fresh authority before returning a loopback
            // capability. The UI's navigation state is not a permission.
            let ticket=entitlement::authorize(&app,&state,true)?;
            if !entitlement::activate(ticket){return Err("Доступ к VEXORA истёк".into());}
            let result=platform::start(origin,ticket);
            if result.is_err(){entitlement::close();}
            result
        }).await
    }
    #[cfg(not(windows))]
    { let _ = (origin,state); Err("Встроенный VEXORA доступен в Windows".into()) }
}

#[tauri::command]
pub async fn stop_vexora(window: tauri::WebviewWindow) -> Result<Status> {
    trusted_origin(&window)?;
    #[cfg(windows)]
    { entitlement::close();super::blocking(platform::stop).await }
    #[cfg(not(windows))]
    { Ok(Status::new("unavailable", Some("Встроенный VEXORA доступен в Windows"))) }
}

pub fn start_watchdog(app:tauri::AppHandle,state:super::State){
    #[cfg(windows)] entitlement::start_watchdog(app,state);
    #[cfg(not(windows))] let _=(app,state);
}
pub fn suspend_access(app:&tauri::AppHandle)->AccessSuspension{entitlement::suspend(app)}
pub fn revoke_access(app:&tauri::AppHandle){
    #[cfg(windows)] entitlement::revoke(app);
    #[cfg(not(windows))] let _=app;
}
pub fn shutdown() {
    #[cfg(windows)]
    {platform::shutdown();entitlement::shutdown();}
}

/// Require a dynamically bound loopback HTTP origin. Neither a fully
/// qualified arbitrary URL nor redirect may receive the capability token.
fn ready_url(raw: &str) -> Result<reqwest::Url> {
    let url = reqwest::Url::parse(raw).map_err(|_| "Некорректный адрес VEXORA")?;
    if url.scheme() == "http"
        && url.host_str() == Some("127.0.0.1")
        && url.port().is_some_and(|port| port > 1023)
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && raw == url.as_str()
    {
        return Ok(url);
    }
    Err("Некорректный адрес VEXORA".into())
}

#[cfg(windows)]
mod platform {
    use super::{entitlement,ready_url, Connection, Result, Status};
    use super::entitlement::Ticket;
    use crate::update_paths;
    use reqwest::blocking::Client;
    use serde::Deserialize;
    use sha2::{Digest, Sha256};
    use std::{
        ffi::{c_void, OsStr, OsString},
        fs,
        io::{Read, Write},
        os::windows::{ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle}},
        path::{Component, Path, PathBuf, Prefix},
        sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, Mutex, TryLockError},
        time::{Duration, Instant},
    };
    use windows_sys::Win32::{
        Foundation::{HANDLE, LocalFree, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Security::{
            Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW},
            GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
        },
        Storage::FileSystem::CreateDirectoryW,
        System::{
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob,
                JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            },
            Threading::{
                CreateProcessW, GetCurrentProcess, GetExitCodeProcess, OpenProcess, OpenProcessToken, ResumeThread,
                TerminateProcess, WaitForSingleObject, CREATE_NO_WINDOW, CREATE_SUSPENDED,
                CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
                STARTUPINFOW,
            },
        },
    };
    use zeroize::Zeroizing;

    static BUNDLED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vexora-sidecar.exe"));
    const CHECKSUM: &str = env!("NEXORA_VEXORA_SHA256");
    const EXE: &str = "VEXORA-0.1.0-Portable.exe";
    const START_TIMEOUT: Duration = Duration::from_secs(75); // first PyInstaller extraction
    const GRACE_MS: u32 = 7_000;

    static ACTIVE: Mutex<Option<Session>> = Mutex::new(None);
    static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);
    static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);
    static STOP_REQUESTS: AtomicUsize = AtomicUsize::new(0);

    fn stopping() -> bool {
        SHUTTING_DOWN.load(Ordering::Acquire) || STOP_REQUESTS.load(Ordering::Acquire) != 0
    }

    struct StopGuard;
    impl StopGuard {
        fn new() -> Self { STOP_REQUESTS.fetch_add(1, Ordering::AcqRel); Self }
    }
    impl Drop for StopGuard {
        fn drop(&mut self) { STOP_REQUESTS.fetch_sub(1, Ordering::AcqRel); }
    }

    fn io_error(error: std::io::Error) -> String {
        format!("Локальная ошибка VEXORA (Windows {})", error.raw_os_error().unwrap_or(0))
    }

    fn win_error() -> String { io_error(std::io::Error::last_os_error()) }

    fn owned(handle: HANDLE) -> Result<OwnedHandle> {
        if handle.is_null() { return Err(win_error()); }
        // All callers transfer a non-null process, thread, token or job handle.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }

    fn wide(s: &OsStr) -> Result<Vec<u16>> {
        let mut value: Vec<u16> = s.encode_wide().collect();
        if value.contains(&0) { return Err("Недопустимый путь VEXORA".into()); }
        value.push(0);
        Ok(value)
    }

    struct LocalMemory(*mut c_void);
    impl Drop for LocalMemory {
        fn drop(&mut self) {
            if !self.0.is_null() { unsafe { LocalFree(self.0); } }
        }
    }

    fn current_user_sid() -> Result<String> {
        let mut token: HANDLE = std::ptr::null_mut();
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
            return Err(win_error());
        }
        let token = owned(token)?;
        let mut length = 0u32;
        unsafe { GetTokenInformation(token.as_raw_handle(), TokenUser, std::ptr::null_mut(), 0, &mut length); }
        if length == 0 || length > 64 * 1024 { return Err("Неизвестный владелец сессии VEXORA".into()); }
        // TokenUser contains a pointer; use aligned storage and retain it
        // until SID conversion completes.
        let mut buffer = vec![0usize; (length as usize).div_ceil(std::mem::size_of::<usize>())];
        if unsafe { GetTokenInformation(token.as_raw_handle(), TokenUser, buffer.as_mut_ptr().cast(), length, &mut length) } == 0 {
            return Err(win_error());
        }
        if (length as usize) < std::mem::size_of::<TOKEN_USER>() { return Err("Неизвестный владелец сессии VEXORA".into()); }
        let user = unsafe { &*(buffer.as_ptr().cast::<TOKEN_USER>()) };
        let mut sid_text: *mut u16 = std::ptr::null_mut();
        if unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid_text) } == 0 {
            return Err(win_error());
        }
        let memory = LocalMemory(sid_text.cast());
        let mut n = 0usize;
        while n < 256 && unsafe { *sid_text.add(n) } != 0 { n += 1; }
        if n == 0 || n == 256 { return Err("Неизвестный владелец сессии VEXORA".into()); }
        let result = String::from_utf16(unsafe { std::slice::from_raw_parts(sid_text, n) })
            .map_err(|_| "Неизвестный владелец сессии VEXORA")?;
        drop(memory);
        if !result.starts_with("S-1-") || !result.bytes().all(|b| b.is_ascii_digit() || b == b'S' || b == b'-') {
            return Err("Неизвестный владелец сессии VEXORA".into());
        }
        Ok(result)
    }

    /// A protected DACL allows this Windows account and SYSTEM alone. Both
    /// file and directory children inherit the ACL; no pre-existing path reused.
    fn private_session() -> Result<PathBuf> {
        let base = std::env::temp_dir().canonicalize().map_err(io_error)?;
        if !update_paths::safe(&base, true).map_err(io_error)? {
            return Err("Не найдена временная папка VEXORA".into());
        }
        let directory = base.join(format!("nexora-vexora-{}", uuid::Uuid::new_v4()));
        let sid = current_user_sid()?;
        let sddl = wide(OsStr::new(&format!("D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)")))?;
        let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut descriptor, std::ptr::null_mut()) } == 0 {
            return Err(win_error());
        }
        let memory = LocalMemory(descriptor);
        let attrs = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let path = wide(directory.as_os_str())?;
        if unsafe { CreateDirectoryW(path.as_ptr(), &attrs) } == 0 {
            return Err(win_error());
        }
        drop(memory);
        // PyInstaller's one-file bootloader may propagate the Win32 verbatim
        // prefix to sys.executable / _MEIPASS. Use the ordinary DOS spelling
        // only when reopening it proves this is the exact protected directory.
        let mut components = directory.components();
        if let Some(Component::Prefix(prefix)) = components.next() {
            if let Prefix::VerbatimDisk(drive) = prefix.kind() {
                let mut normal = PathBuf::from(format!("{}:\\", char::from(drive)));
                for component in components {
                    if let Component::Normal(part) = component { normal.push(part); }
                }
                if normal.canonicalize().ok().as_ref() == Some(&directory) {
                    return Ok(normal);
                }
            }
        }
        Ok(directory)
    }

    struct SessionDir(PathBuf);
    impl Drop for SessionDir {
        fn drop(&mut self) {
            // Only the unpredictable, newly created session path. User DB and
            // standalone runtime never reside in this directory.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn digest_ok(bytes: &[u8]) -> bool {
        !CHECKSUM.is_empty() && format!("{:x}", Sha256::digest(bytes)) == CHECKSUM
    }

    fn materialize(directory: &Path) -> Result<PathBuf> {
        if !digest_ok(BUNDLED) { return Err("Встроенный VEXORA не прошёл проверку SHA-256".into()); }
        let path = directory.join(EXE);
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(io_error)?;
        file.write_all(BUNDLED).map_err(io_error)?;
        file.sync_all().map_err(io_error)?;
        drop(file);
        if !update_paths::safe(&path, false).map_err(io_error)? ||
            fs::metadata(&path).map_err(io_error)?.len() != BUNDLED.len() as u64 {
            return Err("Размер VEXORA не подтверждён".into());
        }
        let mut file = fs::File::open(&path).map_err(io_error)?;
        let mut sha = Sha256::new();
        let mut buffer = [0u8; 65_536];
        loop {
            let count = file.read(&mut buffer).map_err(io_error)?;
            if count == 0 { break; }
            sha.update(&buffer[..count]);
        }
        if format!("{:x}", sha.finalize()) != CHECKSUM {
            return Err("Извлечённый VEXORA не прошёл проверку SHA-256".into());
        }
        // Hold a read handle until launch? This directory has a protected
        // user ACL. Processes with the same Windows user are not a boundary.
        Ok(path)
    }

    fn fresh_token() -> Result<Zeroizing<String>> {
        let mut random = Zeroizing::new([0u8; 32]);
        getrandom::fill(random.as_mut()).map_err(|_| "Не удалось создать сессионный ключ")?;
        let mut token = Zeroizing::new(String::with_capacity(64));
        for byte in random.iter() {
            use std::fmt::Write as _;
            write!(token, "{byte:02x}").map_err(|_| "Не удалось создать сессионный ключ")?;
        }
        Ok(token)
    }

    // Windows argv quoting. All paths have a terminating filename rather
    // than a slash, but the routine also handles quoted backslash runs.
    fn append_arg(command: &mut Vec<u16>, value: &OsStr) -> Result<()> {
        if !command.is_empty() { command.push(b' ' as u16); }
        command.push(b'"' as u16);
        let mut slashes = 0usize;
        for ch in value.encode_wide() {
            if ch == 0 { return Err("Недопустимый аргумент VEXORA".into()); }
            if ch == b'\\' as u16 { slashes += 1; continue; }
            let count = if ch == b'"' as u16 { slashes * 2 + 1 } else { slashes };
            command.extend(std::iter::repeat_n(b'\\' as u16, count));
            slashes = 0;
            command.push(ch);
        }
        command.extend(std::iter::repeat_n(b'\\' as u16, slashes * 2));
        command.push(b'"' as u16);
        Ok(())
    }

    /// Pass only ordinary Windows runtime variables to the child. No Nexora
    /// cloud credentials or arbitrary VEXORA environment override is inherited.
    fn child_environment(directory: &Path, token: &str, origin: &str) -> Result<Zeroizing<Vec<u16>>> {
        let mut entries: Vec<(String, OsString)> = Vec::new();
        for key in ["SystemRoot", "WINDIR", "LOCALAPPDATA", "APPDATA", "USERPROFILE", "HOMEDRIVE",
            "HOMEPATH", "ProgramData", "ProgramFiles", "ProgramFiles(x86)", "CommonProgramFiles",
            "COMSPEC", "PROCESSOR_ARCHITECTURE", "NUMBER_OF_PROCESSORS", "USERNAME",
            "SystemDrive", "OS", "ProgramW6432", "CommonProgramW6432", "USERDOMAIN", "PATHEXT"] {
            if let Some(value) = std::env::var_os(key) { entries.push((key.to_owned(), value)); }
        }
        let root = std::env::var_os("SystemRoot").ok_or("Не найдена системная папка Windows")?;
        entries.push(("PATH".to_owned(), PathBuf::from(root).join("System32").into_os_string()));
        for (key, value) in [
            ("TEMP", directory.as_os_str().to_owned()),
            ("TMP", directory.as_os_str().to_owned()),
            ("PYINSTALLER_RESET_ENVIRONMENT", OsString::from("1")),
            ("VEXORA_EMBED_PARENT_ORIGIN", OsString::from(origin)),
            ("VEXORA_EMBED_PARENT_PID", OsString::from(std::process::id().to_string())),
        ] { entries.push((key.to_owned(), value)); }
        entries.sort_by_cached_key(|(key, _)| key.to_ascii_uppercase());
        let mut environment = Zeroizing::new(Vec::<u16>::new());
        // Keep the token out of the temporary OsString map and out of
        // argv; encode it directly into the zeroizing environment block.
        let mut inserted_token = false;
        for (key, value) in entries {
            if !inserted_token && key.to_ascii_uppercase().as_str() > "VEXORA_API_TOKEN" {
                environment.extend("VEXORA_API_TOKEN=".encode_utf16());
                environment.extend(token.encode_utf16());
                environment.push(0);
                inserted_token = true;
            }
            environment.extend(key.encode_utf16());
            environment.push(b'=' as u16);
            for ch in value.encode_wide() {
                if ch == 0 { return Err("Некорректное окружение VEXORA".into()); }
                environment.push(ch);
            }
            environment.push(0);
        }
        if !inserted_token {
            environment.extend("VEXORA_API_TOKEN=".encode_utf16());
            environment.extend(token.encode_utf16());
            environment.push(0);
        }
        environment.push(0);
        Ok(environment)
    }

    struct Child {
        job: OwnedHandle,
        process: OwnedHandle,
    }

    impl Child {
        fn launch(path: &Path, directory: &Path, token: &str, origin: &str) -> Result<Self> {
            let job = owned(unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) })?;
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if unsafe { SetInformationJobObject(job.as_raw_handle(), JobObjectExtendedLimitInformation,
                (&raw const limits).cast(), std::mem::size_of_val(&limits) as u32) } == 0 {
                return Err(win_error());
            }
            let mut command = Vec::new();
            let ready = directory.join("ready.json");
            let stop = directory.join("stop");
            for arg in [path.as_os_str(), OsStr::new("--embedded-core"), OsStr::new("--ready-file"),
                ready.as_os_str(), OsStr::new("--stop-file"), stop.as_os_str()] {
                append_arg(&mut command, arg)?;
            }
            command.push(0);
            let executable = wide(path.as_os_str())?;
            let working = wide(directory.as_os_str())?;
            // Separate extraction workspace with inherited protected ACL, matching
            // the validated standalone embedded-core launch conditions.
            let runtime = directory.join("runtime");
            fs::create_dir(&runtime).map_err(io_error)?;
            let environment = child_environment(&runtime, token, origin)?;
            let mut startup = STARTUPINFOW::default();
            startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
            let mut info = PROCESS_INFORMATION::default();
            // The wrapper is suspended before it can spawn the PyInstaller
            // worker. Attach to an unnamed kill-on-close job BEFORE resuming.
            if unsafe { CreateProcessW(executable.as_ptr(), command.as_mut_ptr(), std::ptr::null(),
                std::ptr::null(), 0, CREATE_SUSPENDED | CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT,
                environment.as_ptr().cast(), working.as_ptr(), &startup, &mut info) } == 0 {
                return Err(win_error());
            }
            let process = owned(info.hProcess)?;
            let thread = owned(info.hThread)?;
            if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process.as_raw_handle()) } == 0 {
                let error = win_error();
                unsafe { TerminateProcess(process.as_raw_handle(), 1); WaitForSingleObject(process.as_raw_handle(), 2_000); }
                return Err(error);
            }
            if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
                return Err(win_error()); // dropping job kills attached wrapper
            }
            Ok(Self { job, process })
        }

        fn running(&self) -> bool {
            unsafe { WaitForSingleObject(self.process.as_raw_handle(), 0) == WAIT_TIMEOUT }
        }

        fn exit_code(&self) -> Option<u32> {
            let mut code = 0u32;
            if unsafe { GetExitCodeProcess(self.process.as_raw_handle(), &mut code) } != 0 {
                Some(code)
            } else {
                None
            }
        }

        fn contains(&self, pid: u32) -> bool {
            if pid == 0 { return false; }
            let Ok(process) = owned(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) }) else { return false; };
            let mut present = 0;
            let checked = unsafe { IsProcessInJob(process.as_raw_handle(), self.job.as_raw_handle(), &mut present) };
            checked != 0 && present != 0
        }

        fn abort_access(&self){
            unsafe {TerminateJobObject(self.job.as_raw_handle(),1);WaitForSingleObject(self.process.as_raw_handle(),2_000);}
        }

        fn stop(&self, stop_file: &Path) {
            let marker = fs::OpenOptions::new().write(true).create_new(true).open(stop_file);
            let wait = if marker.is_ok() || stop_file.is_file() { GRACE_MS } else { 0 };
            if unsafe { WaitForSingleObject(self.process.as_raw_handle(), wait) } != WAIT_OBJECT_0 {
                unsafe { TerminateJobObject(self.job.as_raw_handle(), 1); WaitForSingleObject(self.process.as_raw_handle(), 2_000); }
            }
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Ready { protocol: u32, url: String, pid: u32 }

    struct Session {
        child: Child, // drop handles before directory cleanup
        directory: SessionDir,
        secret: Zeroizing<String>,
        url: Option<String>,
        generation: String,
        parent_origin: String,
        ticket:Ticket,
    }

    impl Session {
        fn launch(origin: String,ticket:Ticket) -> Result<Self> {
            if !entitlement::valid(ticket){return Err("Доступ к VEXORA истёк".into());}
            let directory = SessionDir(private_session()?);
            let path = materialize(&directory.0)?;
            let secret = fresh_token()?;
            if !entitlement::valid(ticket){return Err("Доступ к VEXORA истёк".into());}
            let child = Child::launch(&path, &directory.0, secret.as_str(), &origin)?;
            let mut result = Self {
                child, directory, secret, url: None, generation: uuid::Uuid::new_v4().to_string(), parent_origin: origin,ticket,
            };
            let client = Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_millis(750)).timeout(Duration::from_secs(2))
                .build().map_err(|_| "Не удалось проверить локальный VEXORA")?;
            let started = Instant::now();
            let ready_path = result.directory.0.join("ready.json");
            while started.elapsed() < START_TIMEOUT {
                if stopping()||!entitlement::valid(ticket) {
                    return Err("Запуск VEXORA остановлен".into());
                }
                if !result.child.running() {
                    return Err(match result.child.exit_code() {
                        Some(4) => "VEXORA уже запущена (код 4). Закройте отдельный экземпляр, если он запущен.".into(),
                        Some(code) => format!("VEXORA завершился до запуска (код {code})"),
                        None => "VEXORA завершился до запуска; код завершения недоступен".into(),
                    });
                }
                if update_paths::safe(&ready_path, false).map_err(io_error)? {
                    let file = fs::File::open(&ready_path).map_err(io_error)?;
                    let mut data = Vec::new();
                    file.take(4097).read_to_end(&mut data).map_err(io_error)?;
                    if data.len() > 4096 { return Err("Некорректный ответ готовности VEXORA".into()); }
                    let ready: Ready = serde_json::from_slice(&data).map_err(|_| "Некорректный ответ готовности VEXORA")?;
                    let origin = ready_url(&ready.url)?;
                    if ready.protocol != 1 || !result.child.contains(ready.pid) {
                        return Err("Подлинность локального процесса VEXORA не подтверждена".into());
                    }
                    let status = origin.join("api/status").map_err(|_| "Недействительный адрес VEXORA")?;
                    if client.get(status).bearer_auth(result.secret.as_str()).send()
                        .is_ok_and(|reply| reply.status().is_success()) {
                        result.url = Some(origin.to_string());
                        return Ok(result);
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err("VEXORA не подтвердил готовность за отведённое время".into())
        }

        fn connection(&self) -> Result<Connection> {
            if !entitlement::valid(self.ticket){return Err("Доступ к VEXORA истёк".into());}
            Ok(Connection {
                url: self.url.clone().ok_or("VEXORA ещё запускается")?,
                token: self.secret.as_str().to_owned(),
                generation: self.generation.clone(),
            })
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            if entitlement::valid(self.ticket){self.child.stop(&self.directory.0.join("stop"));}
            else{self.child.abort_access();}
            // Child fields drop before SessionDir cleanup; job close kills any
            // remaining descendant even after wrapper termination.
        }
    }

    fn base_status() -> Status {
        if BUNDLED.is_empty() {
            Status::new("not_installed", Some("В этом выпуске нет проверенного встроенного VEXORA"))
        } else {
            Status::new("idle", None)
        }
    }

    pub fn status() -> Result<Status> {
        if BUNDLED.is_empty() { return Ok(base_status()); }
        match ACTIVE.try_lock() {
            Ok(mut slot) => {
                if slot.as_ref().is_some_and(|session| !session.child.running()) { *slot = None; }
                if slot.is_some() { return Ok(Status::new("running", None)); }
                if let Some(detail) = LAST_ERROR.lock().map_err(|_| "Состояние VEXORA недоступно")?.as_deref() {
                    return Ok(Status::new("error", Some(detail)));
                }
                Ok(base_status())
            }
            Err(TryLockError::WouldBlock) => Ok(Status::new("starting", Some("VEXORA меняет состояние"))),
            Err(TryLockError::Poisoned(_)) => Err("Состояние VEXORA недоступно".into()),
        }
    }

    pub fn start(origin: String,ticket:Ticket) -> Result<Connection> {
        if !entitlement::valid(ticket){return Err("Доступ к VEXORA истёк".into());}
        if BUNDLED.is_empty() {
            return Err("Требуется выпуск NEXORA с проверенным встроенным VEXORA".into());
        }
        if SHUTTING_DOWN.load(Ordering::Acquire) { return Err("NEXORA завершает работу".into()); }
        let mut slot = ACTIVE.lock().map_err(|_| "Состояние VEXORA недоступно")?;
        if stopping() {
            return Err("Запуск VEXORA остановлен".into());
        }
        if let Some(session) = slot.as_ref() {
            if session.child.running() && session.parent_origin == origin && session.ticket==ticket { return session.connection(); }
        }
        *slot = None;
        *LAST_ERROR.lock().map_err(|_| "Состояние VEXORA недоступно")? = None;
        match Session::launch(origin,ticket) {
            Ok(session) => {
                if stopping()||!entitlement::valid(ticket) {
                    return Err("Запуск VEXORA остановлен".into());
                }
                let response = session.connection()?;
                *slot = Some(session);
                Ok(response)
            }
            Err(error) => {
                *LAST_ERROR.lock().map_err(|_| "Состояние VEXORA недоступно")? = Some(error.clone());
                Err(error)
            }
        }
    }

    pub(super) fn stop_revoked(){
        if let Ok(mut slot)=ACTIVE.lock(){
            if slot.as_ref().is_some_and(|v|!entitlement::valid(v.ticket)){*slot=None;}
        }
    }

    pub fn stop() -> Result<Status> {
        let _stop_guard = StopGuard::new();
        let mut slot = ACTIVE.lock().map_err(|_| "Состояние VEXORA недоступно")?;
        *slot = None;
        *LAST_ERROR.lock().map_err(|_| "Состояние VEXORA недоступно")? = None;
        Ok(base_status())
    }


    #[cfg(test)]
    #[test]
    #[ignore="requires exact embedded sidecar and disposable hosted Windows runner"]
    fn native_entitlement_revokes_test_child(){
        // Unit-test synthetic lease only, not Google/server proof or a
        // production bypass. The caller sets all profile roots in RUNNER_TEMP.
        let root=PathBuf::from(std::env::var_os("RUNNER_TEMP").expect("isolated runner temp"))
            .canonicalize().unwrap();
        for key in ["TEMP","TMP","LOCALAPPDATA","APPDATA"]{
            let path=PathBuf::from(std::env::var_os(key).expect("isolated fixture root")).canonicalize().unwrap();
            assert!(path.starts_with(&root)&&path!=root,"refuse non-fixture path");
        }
        assert!(!BUNDLED.is_empty()&&digest_ok(BUNDLED),"exact embedded fixture required");
        let ticket=entitlement::admit_fixture();
        struct Cleanup;
        impl Drop for Cleanup{fn drop(&mut self){entitlement::revoke_fixture();stop_revoked();}}
        let _cleanup=Cleanup;
        let result=start("http://tauri.localhost".into(),ticket);
        let connection=match result {
            Ok(c)=>c,
            Err(e)=>{entitlement::revoke_fixture();stop_revoked();panic!("Synthetic accepted lease launch failed: {e}");}
        };
        assert_eq!(status().unwrap().state,"running");
        // A denied/revoked authority invalidates the live process ticket
        // and all returned ephemeral capabilities, without any renderer event.
        entitlement::revoke_fixture();stop_revoked();
        assert!(ACTIVE.lock().unwrap().is_none());
        assert!(start("http://tauri.localhost".into(),ticket).is_err());
        let client=Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(2)).build().unwrap();
        let url=ready_url(&connection.url).unwrap().join("api/status").unwrap();
        assert!(client.get(url).bearer_auth(connection.token).send().is_err(),"revoked core still listening");
    }

    pub fn shutdown() {
        SHUTTING_DOWN.store(true, Ordering::Release);
        let _ = stop();
    }
}

#[cfg(test)]
mod tests {
    use super::ready_url;

    #[test]
    fn readiness_address_is_exact_loopback_http() {
        assert!(ready_url("http://127.0.0.1:58123/").is_ok());
        for raw in [
            "https://127.0.0.1:58123/", "http://localhost:58123/", "http://127.1:58123/",
            "http://[::1]:58123/", "http://192.168.0.1:58123/", "http://127.0.0.1/",
            "http://user:pass@127.0.0.1:58123/", "http://127.0.0.1:58123/api",
            "http://127.0.0.1:58123/?token=secret", "http://127.0.0.1:58123/#fragment",
            "http://127.0.0.1:80/", "http://127.0.0.1:58123"
        ] { assert!(ready_url(raw).is_err(), "{raw}"); }
    }
}
