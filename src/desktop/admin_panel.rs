//! Fixed, non-elevated local launch of an already installed private console.
//! The console's privileged operations must separately authenticate; this
//! module never stores, issues or passes an administrator credential.
use super::{err, setting, Result};
use nexora::Ledger;
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};
use tauri::AppHandle;

const PRIVATE_DIR: &str = "NEXORA-Admin-Private";
const PRIVATE_EXE: &str = "NEXORA-Admin.exe";

pub fn action(app:&AppHandle,ledger:&Ledger,name:&str,data:&Value)->Result<Value>{
    if !data.as_object().is_some_and(|fields|fields.is_empty()){
        return Err("Недопустимые параметры админ-панели".into());
    }
    let launch=match name{
        "admin-panel-status"=>false,
        "admin-panel-launch"=>true,
        _=>return Err("Неизвестное действие админ-панели".into()),
    };
    // The caller holds the same cloud lock used by Google sign-in/out,
    // profile recovery and key rotation. Recheck on EVERY call, including
    // launch; the frontend's previous status is not an authorization.
    Ok(checked_action(launch,||{
        cfg!(windows)
            && setting(ledger,"cloud_disabled").is_ok_and(|value|value.as_deref()!=Some("1"))
            && matches!(ledger.cloud_profile(),Ok(Some(profile)) if profile.owner.is_some())
            && (if launch {super::google_drive::refresh_admin_identity_token(ledger)} else {super::google_drive::ensure_identity_token(ledger)}).is_ok()
            && ledger.admin_panel_authorized().unwrap_or(false)
    },||private_executable(app),launch_executable))
}

fn checked_action(launch:bool,authorize:impl FnOnce()->bool,
    resolve:impl FnOnce()->Option<PathBuf>,spawn:impl FnOnce(&Path)->Result<()>)->Value{
    if !authorize(){return json!({"authorized":false,"installed":false,"launched":false});}
    let Some(path)=resolve() else{
        return json!({"authorized":true,"installed":false,"launched":false});
    };
    if !launch{return json!({"authorized":true,"installed":true,"launched":false});}
    if spawn(&path).is_err(){
        return json!({"authorized":true,"installed":true,"launched":false,"error":"launch_failed"});
    }
    json!({"authorized":true,"installed":true,"launched":true})
}

fn regular_path(path:&Path,dir:bool)->Option<()>{
    let metadata=fs::symlink_metadata(path).ok()?;
    if metadata.file_type().is_symlink(){return None;}
    // Junctions/other redirecting reparse points are not acceptable either.
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes()&0x400!=0{return None;}
    }
    if (dir&&metadata.is_dir())||(!dir&&metadata.is_file()){Some(())}else{None}
}
fn resolve_private_executable(local_data:&Path)->Option<PathBuf>{
    if !local_data.is_absolute(){return None;}
    let base=fs::canonicalize(local_data).ok()?;
    let directory=base.join(PRIVATE_DIR);
    regular_path(&directory,true)?;
    let canonical=fs::canonicalize(&directory).ok()?;
    if canonical.parent()!=Some(base.as_path()){return None;}
    let executable=canonical.join(PRIVATE_EXE);
    regular_path(&executable,false)?;
    let canonical_exe=fs::canonicalize(executable).ok()?;
    if canonical_exe.parent()!=Some(canonical.as_path()){return None;}
    if !canonical_exe.file_name().and_then(|name|name.to_str()).is_some_and(|name|name.eq_ignore_ascii_case(PRIVATE_EXE)){
        return None;
    }
    Some(canonical_exe)
}

#[cfg(windows)]
fn private_executable(app:&AppHandle)->Option<PathBuf>{
    use tauri::Manager;
    resolve_private_executable(&app.path().local_data_dir().ok()?)
}
#[cfg(not(windows))]
fn private_executable(_: &AppHandle)->Option<PathBuf>{None}

#[cfg(windows)]
fn launch_executable(path:&Path)->Result<()>{
    use std::process::{Command,Stdio};
    let mut command=Command::new(path);
    let directory=path.parent().ok_or("Не найдена папка админ-панели")?;
    command.current_dir(directory).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).env_clear();
    // Ordinary Windows runtime environment only. Do not forward tokens,
    // secrets, arbitrary command line arguments or an inherited search PATH.
    for key in ["SystemRoot","WINDIR","LOCALAPPDATA","APPDATA","USERPROFILE","HOMEDRIVE",
        "HOMEPATH","ProgramData","ProgramFiles","ProgramFiles(x86)","CommonProgramFiles",
        "COMSPEC","PROCESSOR_ARCHITECTURE","NUMBER_OF_PROCESSORS","USERNAME","SystemDrive",
        "OS","ProgramW6432","CommonProgramW6432","USERDOMAIN","PATHEXT","TEMP","TMP"]{
        if let Some(value)=std::env::var_os(key){command.env(key,value);}
    }
    let root=std::env::var_os("SystemRoot").ok_or("Не найдена системная папка Windows")?;
    command.env("PATH",PathBuf::from(root).join("System32"));
    // No shell, no 'runas', no installer, no download and no credentials.
    command.spawn().map(|_|()).map_err(err)
}
#[cfg(not(windows))]
fn launch_executable(_: &Path)->Result<()>{Err("Админ-панель доступна в Windows".into())}

#[cfg(test)]
mod tests{
    use super::*;
    use std::cell::Cell;

    #[test]
    fn status_never_launches_and_launch_rechecks_even_after_positive_status(){
        let checks=Cell::new(0);
        let authorize=||{checks.set(checks.get()+1);checks.get()==1};
        let positive=checked_action(false,authorize,||Some(PathBuf::from(PRIVATE_EXE)),|_|panic!("status spawned"));
        assert_eq!(positive,json!({"authorized":true,"installed":true,"launched":false}));
        let revoked=checked_action(true,authorize,||panic!("denial resolved file"),|_|panic!("denial spawned"));
        assert_eq!(revoked,json!({"authorized":false,"installed":false,"launched":false}));
        assert_eq!(checks.get(),2);
    }

    #[test]
    fn owner_launcher_calls_only_resolved_exe_and_handles_missing_or_failed_launch(){
        let fixed=PathBuf::from(PRIVATE_DIR).join(PRIVATE_EXE);
        let result=checked_action(true,||true,||Some(fixed.clone()),|path|{
            assert_eq!(path,fixed);Ok(())
        });
        assert_eq!(result["launched"],true);
        let missing=checked_action(true,||true,||None,|_|panic!("missing spawned"));
        assert_eq!(missing["installed"],false);
        let failed=checked_action(true,||true,||Some(fixed),|_|Err("test".into()));
        assert_eq!(failed["launched"],false);
        assert_eq!(failed["error"],"launch_failed");
    }

    #[test]
    fn only_fixed_private_executable_and_no_redirects(){
        let root=std::env::temp_dir().join(format!("nexora-admin-launch-test-{}",uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let directory=root.join(PRIVATE_DIR);
        fs::create_dir(&directory).unwrap();
        fs::write(directory.join("other.exe"),b"fixture").unwrap();
        assert!(resolve_private_executable(&root).is_none());
        let path=directory.join(PRIVATE_EXE);
        fs::create_dir(&path).unwrap();
        assert!(resolve_private_executable(&root).is_none());
        fs::remove_dir(&path).unwrap();
        fs::write(&path,b"fixture").unwrap();
        assert_eq!(resolve_private_executable(&root),Some(fs::canonicalize(&path).unwrap()));
        #[cfg(unix)]
        {
            fs::remove_file(&path).unwrap();
            std::os::unix::fs::symlink(directory.join("other.exe"),&path).unwrap();
            assert!(resolve_private_executable(&root).is_none());
        }
        fs::remove_dir_all(root).unwrap();
    }
}
