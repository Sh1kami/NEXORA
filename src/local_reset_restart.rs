//! Windows-only handoff after the user explicitly confirms a local data reset.
use std::{ffi::{OsString, OsStr}, io, path::Path, sync::OnceLock};
use std::os::windows::ffi::OsStringExt;

const FLAG: &str = "--after-local-reset";
const PROCESS_SYNCHRONIZE: u32 = 0x0010_0000;
const RESTART_TIMEOUT_MS: u32 = 60_000;

fn reset_parent(args: &[OsString]) -> io::Result<Option<u32>> {
    if args.first().and_then(|arg| arg.to_str()) != Some(FLAG) { return Ok(None); }
    let pid = args.get(1).and_then(|arg| arg.to_str()).and_then(|arg| arg.parse::<u32>().ok()).filter(|pid| *pid != 0 && *pid != std::process::id());
    match (args.len(), pid) {
        (2, Some(pid)) => Ok(Some(pid)),
        _ => Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid reset restart arguments")),
    }
}

/// Call before creating any app window, acquiring installation locks, or opening a database.
pub fn wait_for_previous() -> io::Result<bool> {
    use windows_sys::Win32::{Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0, WAIT_TIMEOUT}, System::Threading::{OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION}};
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(pid) = reset_parent(&args)? else { return Ok(true); };
    let data_path = crate::desktop::data_path()?;
    if !has_reset_marker(&data_path)? { return Ok(false); }
    let exe = std::env::current_exe()?.canonicalize()?;
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        let error = io::Error::last_os_error();
        return if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) { has_reset_marker(&data_path) } else { Err(error) };
    }
    let mut image = vec![0u16; 32768];
    let mut length = image.len() as u32;
    let queried = unsafe { QueryFullProcessImageNameW(process, 0, image.as_mut_ptr(), &mut length) };
    let same_exe = queried != 0 && std::path::PathBuf::from(OsString::from_wide(&image[..length as usize])).canonicalize().ok().as_ref() == Some(&exe);
    if !same_exe {
        // The process may have exited between opening the handle and querying it.
        // Never wait on an unverified process that is still running.
        let already_exited = queried == 0 && unsafe { WaitForSingleObject(process, 0) } == WAIT_OBJECT_0;
        unsafe { CloseHandle(process); }
        return if already_exited { has_reset_marker(&data_path) } else { Err(io::Error::new(io::ErrorKind::InvalidInput, "Previous process is not NEXORA")) };
    }
    let status = unsafe { WaitForSingleObject(process, RESTART_TIMEOUT_MS) };
    let error = if status != WAIT_OBJECT_0 && status != WAIT_TIMEOUT { Some(io::Error::last_os_error()) } else { None };
    unsafe { CloseHandle(process); }
    match (status, error) {
        (WAIT_OBJECT_0, _) => has_reset_marker(&data_path),
        (WAIT_TIMEOUT, _) => Err(io::Error::new(io::ErrorKind::TimedOut, "Previous NEXORA process did not exit")),
        (_, Some(error)) => Err(error),
        _ => Err(io::Error::other("Unable to wait for previous NEXORA process")),
    }
}

fn has_reset_marker(path: &Path) -> io::Result<bool> {
    if path.file_name() != Some(OsStr::new("ledger.sqlite3")) { return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid data file")); }
    match std::fs::symlink_metadata(path.with_extension("reset-pending")) {
        Ok(meta) if meta.file_type().is_file() => Ok(true),
        Ok(_) => Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid reset marker")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Caller holds cloud mutex; only one local-reset invocation can launch.
pub fn launch(path: &Path) -> io::Result<()> {
    static LAUNCHED: OnceLock<()> = OnceLock::new();
    if LAUNCHED.get().is_some() { return Ok(()); }
    if !has_reset_marker(path)? { return Err(io::Error::new(io::ErrorKind::NotFound, "Reset marker not found")); }
    let exe = std::env::current_exe()?;
    crate::update_paths::command(&exe).arg(FLAG).arg(std::process::id().to_string()).spawn()?;
    let _ = LAUNCHED.set(());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> io::Result<Option<u32>> { reset_parent(&args.iter().map(|arg| OsString::from(*arg)).collect::<Vec<_>>()) }
    #[test]
    fn restart_requires_regular_marker_at_expected_name() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("nexora-restart-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&root)?;
        let ledger = root.join("ledger.sqlite3");
        let marker = ledger.with_extension("reset-pending");
        assert!(!has_reset_marker(&ledger)?);
        assert!(has_reset_marker(&root.join("other.sqlite3")).is_err());
        std::fs::create_dir(&marker)?;
        assert!(has_reset_marker(&ledger).is_err());
        std::fs::remove_dir(&marker)?;
        std::fs::write(&marker, b"")?;
        assert!(has_reset_marker(&ledger)?);
        std::fs::remove_file(&marker)?;
        std::fs::remove_dir(root)
    }
    #[test]
    fn ordinary_and_tray_launches_never_wait() {
        assert_eq!(parse(&[]).unwrap(), None);
        assert_eq!(parse(&["--tray"]).unwrap(), None);
        assert_eq!(parse(&["--update-probe"]).unwrap(), None);
    }
    #[test]
    fn only_exact_valid_restart_arguments_are_accepted() {
        let pid = if std::process::id() == 1 { 2 } else { 1 };
        let pid = pid.to_string();
        assert_eq!(parse(&[FLAG, &pid]).unwrap(), Some(pid.parse().unwrap()));
        assert!(parse(&[FLAG]).is_err());
        assert!(parse(&[FLAG, "0"]).is_err());
        assert!(parse(&[FLAG, "not-a-pid"]).is_err());
        assert!(parse(&[FLAG, &std::process::id().to_string()]).is_err());
        assert!(parse(&[FLAG, &pid, "--tray"]).is_err());
    }
}
