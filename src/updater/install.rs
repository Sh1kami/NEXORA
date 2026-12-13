use crate::{
    paths,
    release::{self, Failure, Result},
    Options,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const JOURNAL: &str = "transaction.json";
const VERSION: &str = "installed-manifest.json";

#[derive(Default)]
pub struct Job(AtomicU8);
impl Job {
    pub fn cancel(&self) {
        let _ = self
            .0
            .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst);
    }
    pub fn check_cancel(&self) -> Result<()> {
        if self.0.load(Ordering::SeqCst) == 1 {
            Err(Failure::new("cancelled", "Обновление отменено."))
        } else {
            Ok(())
        }
    }
    fn critical(&self) -> Result<()> {
        self.0
            .compare_exchange(0, 2, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| ())
            .map_err(|_| Failure::new("cancelled", "Обновление отменено."))
    }
}

pub fn epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn control(root: &Path) -> Result<PathBuf> {
    let path = root.join(paths::CONTROL);
    paths::directory(&path)?;
    Ok(path)
}

fn lock(path: &Path) -> Result<File> {
    paths::safe(path, false)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)?;
    fs2::FileExt::try_lock_exclusive(&lock)
        .map_err(|_| Failure::new("busy", "Другой процесс уже использует эту установку."))?;
    Ok(lock)
}

pub fn windows_build() -> u32 {
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
        return RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
            .and_then(|key| key.get_value::<String, _>("CurrentBuildNumber"))
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
    }
    #[cfg(not(windows))]
    0
}

fn version_of(path: &Path) -> Option<semver::Version> {
    #[cfg(windows)]
    {
        use std::{os::windows::ffi::OsStrExt, ptr};
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
        };
        paths::safe(path, false).ok()?.then_some(())?;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut ignored = 0;
        let size = unsafe { GetFileVersionInfoSizeW(wide.as_ptr(), &mut ignored) };
        if size == 0 || size > 1_000_000 {
            return None;
        }
        let mut bytes = vec![0u8; size as usize];
        if unsafe { GetFileVersionInfoW(wide.as_ptr(), 0, size, bytes.as_mut_ptr().cast()) } == 0 {
            return None;
        }
        let mut info = ptr::null_mut();
        let mut len = 0;
        if unsafe {
            VerQueryValueW(
                bytes.as_ptr().cast(),
                [92u16, 0].as_ptr(),
                &mut info,
                &mut len,
            )
        } == 0
            || info.is_null()
            || len < std::mem::size_of::<VS_FIXEDFILEINFO>() as u32
        {
            return None;
        }
        let info = unsafe { ptr::read_unaligned(info.cast::<VS_FIXEDFILEINFO>()) };
        return Some(semver::Version::new(
            (info.dwFileVersionMS >> 16) as u64,
            (info.dwFileVersionMS & 65535) as u64,
            (info.dwFileVersionLS >> 16) as u64,
        ));
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

pub fn installed_version(root: &Path) -> semver::Version {
    let executable = version_of(&root.join(paths::APP));
    let recorded = receipt(root).map(|value| value.version);
    if let (Some(actual), Some(signed)) = (&executable, &recorded) {
        if (actual.major, actual.minor, actual.patch) == (signed.major, signed.minor, signed.patch)
        {
            return signed.clone();
        }
    }
    if let Some(actual) = &executable {
        let own = semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("package version");
        if (actual.major, actual.minor, actual.patch) == (own.major, own.minor, own.patch) {
            return own;
        }
    }
    // Preserve the version floor when repair is requested for a missing executable.
    executable
        .into_iter()
        .chain(recorded)
        .max()
        .unwrap_or_else(|| semver::Version::new(0, 4, 0))
}

fn receipt(root: &Path) -> Option<release::Manifest> {
    let dir = root.join(paths::CONTROL);
    let path = dir.join(VERSION);
    if !paths::safe(&dir, true).ok()?
        || !paths::safe(&path, false).ok()?
        || fs::metadata(&path).ok()?.len() > 32768
    {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let manifest: release::Manifest = serde_json::from_slice(&bytes).ok()?;
    let sig = dir.join("installed-manifest.sig");
    if !paths::safe(&sig, false).ok()? || fs::metadata(&sig).ok()?.len() > 512 {
        return None;
    }
    release::verify(&bytes, &fs::read(sig).ok()?, &manifest.version, true).ok()
}

pub fn refresh_recovery(root: &Path) -> Result<()> {
    let Some(manifest) = receipt(root) else {
        return Ok(());
    };
    let dir = control(root)?;
    let _lock = lock(&dir.join("updater.lock"))?;
    if paths::safe(&dir.join(JOURNAL), false)? {
        return Ok(());
    }
    let entry = manifest
        .files
        .iter()
        .find(|file| file.path == paths::UPDATER)
        .expect("verified manifest");
    let updater = root.join(paths::UPDATER);
    let recovery = root.join(paths::RECOVERY);
    if !release::matches(&updater, entry)? || release::matches(&recovery, entry)? {
        return Ok(());
    }
    let staged = dir.join(format!("recovery-{}", Uuid::new_v4()));
    let result =
        copy(&updater, &staged).and_then(|_| replace(&staged, &recovery).map_err(Into::into));
    if result.is_err() {
        let _ = remove(&staged);
    }
    result
}

pub fn replace(source: &Path, destination: &Path) -> io::Result<()> {
    paths::safe(destination, false)?;
    if !paths::safe(source, false)? {
        return Err(io::ErrorKind::NotFound.into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        let encode = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
        if unsafe {
            MoveFileExW(
                encode(source).as_ptr(),
                encode(destination).as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    fs::rename(source, destination)
}

pub fn atomic_write(destination: &Path, body: &[u8]) -> io::Result<()> {
    let temp = destination.with_file_name(format!(".write-{}", Uuid::new_v4()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)?;
        file.write_all(body)?;
        file.sync_all()?;
        drop(file);
        replace(&temp, destination)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn copy(source: &Path, dest: &Path) -> Result<()> {
    if !paths::safe(source, false)? {
        return Err(io::Error::from(io::ErrorKind::NotFound).into());
    }
    let mut in_file = File::open(source)?;
    let mut out_file = OpenOptions::new().write(true).create_new(true).open(dest)?;
    io::copy(&mut in_file, &mut out_file)?;
    out_file.sync_all()?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Journal {
    old_app: bool,
    old_updater: bool,
    change_app: bool,
    change_updater: bool,
}

fn remove(path: &Path) -> Result<()> {
    if paths::safe(path, false)? {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn log(dir: &Path, message: &str) {
    let file = dir.join("updater.log");
    if paths::safe(&file, false).is_err() {
        return;
    }
    if fs::metadata(&file).is_ok_and(|m| m.len() > 256000) {
        let _ = replace(&file, &dir.join("updater.log.1"));
    }
    if let Ok(mut output) = OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(output, "{} {}", epoch(), message);
    }
}

fn read_json(path: &Path) -> Option<Value> {
    if !paths::safe(path, false).ok()? || fs::metadata(path).ok()?.len() > 256000 {
        return None;
    }
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn record(dir: &Path, item: Value) -> Result<()> {
    let mut values = read_json(&dir.join("history.json"))
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    values.insert(0, item);
    values.truncate(20);
    atomic_write(
        &dir.join("history.json"),
        &serde_json::to_vec(&values).expect("serialize history"),
    )?;
    Ok(())
}

pub fn status(root: &Path) -> Value {
    let dir = root.join(paths::CONTROL);
    let available = paths::safe(&dir, true).unwrap_or(false);
    json!({"status":"ready","current_version":installed_version(root),
        "history":if available {read_json(&dir.join("history.json")).unwrap_or(json!([]))}else{json!([])},
        "last_check":if available {read_json(&dir.join("last-check.json"))}else{None}})
}

fn rollback(root: &Path, dir: &Path) -> Result<bool> {
    let journal = dir.join(JOURNAL);
    if !paths::safe(&journal, false)? {
        return Ok(false);
    }
    let data = read_json(&journal)
        .and_then(|v| serde_json::from_value::<Journal>(v).ok())
        .ok_or_else(|| Failure::new("error", "Журнал восстановления повреждён."))?;
    for (name, changed, existed) in [
        (paths::APP, data.change_app, data.old_app),
        (paths::UPDATER, data.change_updater, data.old_updater),
    ] {
        if !changed {
            continue;
        }
        let target = root.join(name);
        if existed {
            let backup = dir.join(format!("{name}.backup"));
            let temp = dir.join(format!("restore-{}", Uuid::new_v4()));
            copy(&backup, &temp)?;
            replace(&temp, &target)?;
        } else {
            remove(&target)?;
        }
    }
    remove(&journal)?;
    log(dir, "rollback complete");
    Ok(true)
}

pub fn recover(root: &Path) -> Result<Value> {
    let dir = control(root)?;
    let _guard = lock(&dir.join("updater.lock"))?;
    let _app = lock(&dir.join("app.lock"))?;
    let recovered = rollback(root, &dir)?;
    if recovered {
        let _ = record(&dir, json!({"at":epoch(),"result":"rollback"}));
    }
    Ok(json!({"status":if recovered {"rolled_back"}else{"up_to_date"}}))
}

fn backup_database(root: &Path, dir: &Path, manifest: &release::Manifest) -> Result<()> {
    let path = paths::data(root)?;
    let probe = dir.join("probe.sqlite3");
    for name in [
        "probe.sqlite3",
        "probe.sqlite3-wal",
        "probe.sqlite3-shm",
        "probe.ready",
    ] {
        remove(&dir.join(name))?;
    }
    if !paths::safe(&path, false)? {
        return Ok(());
    }
    let sqlite =
        |e: rusqlite::Error| Failure::new("error", format!("SQLite не удалось подготовить. {e}"));
    let original =
        rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(sqlite)?;
    let version: u32 = original
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(sqlite)?;
    if version > manifest.max_input_schema {
        return Err(Failure::new(
            "incompatible",
            "Версия SQLite новее поддерживаемой схемы.",
        ));
    }
    let mut target = rusqlite::Connection::open(probe).map_err(sqlite)?;
    rusqlite::backup::Backup::new(&original, &mut target)
        .map_err(sqlite)?
        .run_to_completion(128, Duration::from_millis(15), None)
        .map_err(sqlite)?;
    target.close().map_err(|(_, error)| sqlite(error))?;
    let snapshot = dir.join(format!("database-{}", Uuid::new_v4()));
    copy(&dir.join("probe.sqlite3"), &snapshot)?;
    replace(&snapshot, &dir.join("ledger-before-update.sqlite3"))?;
    Ok(())
}

fn probe(root: &Path, dir: &Path) -> Result<()> {
    let mut child = paths::command(&root.join(paths::APP))
        .arg("--update-probe")
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(45);
    while Instant::now() < deadline {
        if child.try_wait()?.is_some() {
            if paths::safe(&dir.join("probe.ready"), false)? {
                return Ok(());
            }
            return Err(Failure::new(
                "error",
                "Новая версия завершилась до проверки интерфейса и SQLite.",
            ));
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    let _ = child.kill();
    let _ = child.wait();
    Err(Failure::new(
        "error",
        "Новая версия не подтвердила запуск за отведённое время.",
    ))
}

pub fn run(o: &Options, repair: bool, job: &Job, progress: impl Fn(Value)) -> Result<Value> {
    let root = &o.root;
    let dir = control(root)?;
    let _guard = lock(&dir.join("updater.lock"))?;
    if paths::safe(&dir.join(JOURNAL), false)? {
        let _app = lock(&dir.join("app.lock"))?;
        rollback(root, &dir)?;
    }
    let stage = |name| {
        log(&dir, name);
        progress(json!({"stage":name}));
    };
    stage("checking");
    let Some(offer) = release::offer(o, repair, &dir)? else {
        return Ok(json!({"status":"up_to_date"}));
    };
    let signed = &offer.manifest;
    let downloads = dir.join("downloads");
    paths::directory(&downloads)?;
    let mut files = Vec::new();
    for entry in &signed.files {
        if !release::matches(&root.join(&entry.path), entry)? {
            files.push(entry);
        }
    }
    if files.is_empty() {
        return Ok(json!({"status":"up_to_date","message":"Управляемые файлы в порядке."}));
    }
    let old_size = files
        .iter()
        .filter_map(|f| fs::metadata(root.join(&f.path)).ok().map(|m| m.len()))
        .sum::<u64>();
    let db_size = fs::metadata(paths::data(root)?)
        .map(|m| m.len())
        .unwrap_or(0);
    let wal_size = fs::metadata(paths::data(root)?.with_extension("sqlite3-wal"))
        .map(|m| m.len())
        .unwrap_or(0);
    let needed = old_size
        .saturating_add(files.iter().map(|x| x.size * 2).sum::<u64>())
        .saturating_add(db_size.saturating_add(wal_size).saturating_mul(2));
    if fs2::available_space(&dir)? < needed {
        return Err(Failure::new(
            "error",
            "Недостаточно свободного места для обновления и резервной копии.",
        ));
    }
    let mut ready = Vec::new();
    for file in files {
        let source = release::download(o, &offer, file, &downloads, job, &progress)?;
        ready.push((file, source));
    }
    stage("waiting");
    let deadline = Instant::now() + Duration::from_secs(20);
    let app_lock = loop {
        job.check_cancel()?;
        match lock(&dir.join("app.lock")) {
            Ok(lock) => break lock,
            Err(e) if e.status == "busy" && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(130))
            }
            Err(e) => return Err(e),
        }
    };
    stage("backup");
    backup_database(root, &dir, signed)?;
    let mut journal = Journal {
        old_app: false,
        old_updater: false,
        change_app: false,
        change_updater: false,
    };
    for (file, _) in &ready {
        let path = root.join(&file.path);
        let exists = paths::safe(&path, false)?;
        if file.path == paths::APP {
            journal.change_app = true;
            journal.old_app = exists;
        } else {
            journal.change_updater = true;
            journal.old_updater = exists;
        }
        if exists {
            let backup = dir.join(format!("{}.backup", file.path));
            let temp = dir.join(format!("backup-{}", Uuid::new_v4()));
            copy(&path, &temp)?;
            replace(&temp, &backup)?;
        }
    }
    job.critical()?;
    atomic_write(
        &dir.join(JOURNAL),
        &serde_json::to_vec(&journal).expect("serialize journal"),
    )?;
    stage("installing");
    let result = (|| -> Result<()> {
        for (file, source) in &ready {
            let temp = dir.join(format!("install-{}", Uuid::new_v4()));
            copy(source, &temp)?;
            if !release::matches(&temp, file)? {
                return Err(Failure::new(
                    "invalid_signature",
                    "Файл изменился после загрузки.",
                ));
            }
            replace(&temp, &root.join(&file.path))?;
        }
        for file in &signed.files {
            if !release::matches(&root.join(&file.path), file)? {
                return Err(Failure::new(
                    "invalid_signature",
                    "Установленный файл не прошёл проверку.",
                ));
            }
        }
        if version_of(&root.join(paths::APP)).is_none_or(|v| {
            (v.major, v.minor, v.patch)
                != (
                    signed.version.major,
                    signed.version.minor,
                    signed.version.patch,
                )
        }) {
            return Err(Failure::new(
                "incompatible",
                "Версия исполняемого файла отличается от манифеста.",
            ));
        }
        stage("validating");
        probe(root, &dir)?;
        remove(&dir.join(JOURNAL))?;
        Ok(())
    })();
    if let Err(error) = result {
        match rollback(root, &dir) {
            Ok(true) => {
                let _ = record(
                    &dir,
                    json!({"at":epoch(),"result":"rollback","from":o.current,"to":signed.version}),
                );
                return Err(Failure::new(
                    "rolled_back",
                    format!("{error} Предыдущая версия восстановлена."),
                ));
            }
            _ => {
                return Err(Failure::new(
                    "error",
                    format!("{error} Требуется восстановление через update-recovery.exe."),
                ))
            }
        }
    }
    let _ = atomic_write(&dir.join(VERSION), &offer.raw);
    let _ = atomic_write(&dir.join("installed-manifest.sig"), &offer.signature);
    let _ = record(
        &dir,
        json!({"at":epoch(),"result":if repair {"repaired"}else{"updated"},"from":o.current,"to":signed.version,"notes":offer.notes}),
    );
    let _ = atomic_write(
        &dir.join("success.json"),
        json!({"version":signed.version,"notes":offer.notes})
            .to_string()
            .as_bytes(),
    );
    for name in [
        "probe.sqlite3",
        "probe.sqlite3-wal",
        "probe.sqlite3-shm",
        "probe.ready",
    ] {
        let _ = remove(&dir.join(name));
    }
    for (_, path) in ready {
        let _ = remove(&path);
    }
    drop(app_lock);
    let mut value = json!({"status":"success","latest_version":signed.version});
    if o.launch && paths::command(&root.join(paths::APP)).spawn().is_err() {
        value["message"] = json!("Файлы обновлены. Откройте NEXORA вручную.");
    }
    Ok(value)
}
