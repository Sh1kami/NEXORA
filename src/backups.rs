use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

use crate::{Error, Ledger, Result};

impl Ledger {
    pub fn check_integrity(&self) -> Result<()> {
        verify(&self.db)
    }

    pub fn backup_to(&self, filename: &Path) -> Result<()> {
        verify(&self.db)?;
        copy_database(&self.db, filename)
    }
}

pub fn recovery_pending(database: &Path) -> bool {
    database.with_extension("recovery-pending").is_file()
}

pub fn recovery_backups(database: &Path) -> Vec<PathBuf> {
    let Some(root) = database.parent() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(root.join("backups")) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext == "sqlite3" || ext == "db")
        })
        .collect();
    files.sort_by_cached_key(|path| {
        std::cmp::Reverse(fs::metadata(path).and_then(|meta| meta.modified()).ok())
    });
    files
}

pub fn recover_database(database: &Path, backup: Option<&Path>) -> Result<PathBuf> {
    let root = database.parent().ok_or(Error::InvalidEntry)?;
    let mut options = fs::OpenOptions::new();
    options.create(true).write(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    let _recovery_lock = options.open(database.with_extension("recovery-lock"))?;
    let id = Uuid::new_v4();
    let staging = root.join(format!("recover-{id}.sqlite3"));
    if let Some(backup) = backup {
        if database == backup || !backup.is_file() {
            return Err(Error::InvalidEntry);
        }
        let source = rusqlite::Connection::open_with_flags(
            backup,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        verify(&source)?;
        let is_ledger: bool = source.query_row(
            "SELECT COUNT(*)=2 FROM sqlite_schema WHERE type='table' AND name IN ('accounts','entries')",
            [], |row| row.get(0),
        )?;
        if !is_ledger {
            return Err(Error::InvalidEntry);
        }
        copy_database(&source, &staging)?;
    }
    let validate = (|| -> Result<()> {
        let candidate = Ledger::open(&staging)?;
        candidate.check_integrity()
    })();
    if let Err(error) = validate {
        let _ = fs::remove_file(&staging);
        return Err(error);
    }
    let marker = database.with_extension("recovery-pending");
    fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&marker)?
        .sync_all()?;
    let preserved = root.join("recovery").join(id.to_string());
    fs::create_dir_all(&preserved)?;
    let filename = database.file_name().ok_or(Error::InvalidEntry)?;
    if database.exists() {
        fs::copy(database, preserved.join(filename))?;
    }
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut name = filename.to_owned();
        name.push(suffix);
        let sidecar = root.join(&name);
        if sidecar.exists() {
            fs::rename(&sidecar, preserved.join(&name))?;
        }
    }
    fs::rename(&staging, database)?;
    fs::remove_file(marker)?;
    Ok(preserved)
}

pub fn before_migration(db: &rusqlite::Connection, filename: &Path, version: i64) -> Result<()> {
    verify(db)?;
    let data_root = filename.parent().ok_or(Error::InvalidEntry)?;
    let folder = data_root.join("backups");
    fs::create_dir_all(&folder)?;
    let backup = folder.join(format!("before-v{version}-{}.sqlite3", Uuid::new_v4()));
    copy_database(db, &backup)
}

fn verify(db: &rusqlite::Connection) -> Result<()> {
    let result: String = db.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if result == "ok" {
        Ok(())
    } else {
        Err(Error::Integrity)
    }
}

fn copy_database(db: &rusqlite::Connection, output: &Path) -> Result<()> {
    let path = output.to_str().ok_or(Error::InvalidEntry)?;
    let file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(output)?;
    drop(file);
    if let Err(error) = db.execute("VACUUM INTO ?1", [path]) {
        let _ = fs::remove_file(output);
        return Err(error.into());
    }
    let copy =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    verify(&copy)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_database_recovery_keeps_the_original_and_restores_the_balance() -> Result<()> {
        let root = std::env::temp_dir().join(format!("nexora-recovery-{}", Uuid::new_v4()));
        fs::create_dir(&root)?;
        let database = root.join("nexora.sqlite3");
        let backup = root.join("backup.sqlite3");
        let mut ledger = Ledger::open(":memory:")?;
        let account = ledger.create_account("QA", "Резерв", true)?;
        ledger.post(&crate::Entry {
            id: Uuid::new_v4(),
            server: "QA",
            kind: crate::Kind::Income,
            amount: 2500,
            debit: None,
            credit: Some(&account),
            date: 100,
            category: "",
            comment: "",
        })?;
        ledger.backup_to(&backup)?;
        let original = b"broken SQLite contents";
        fs::write(&database, original)?;
        assert!(Ledger::open(&database).is_err());
        assert!(recover_database(&database, Some(&root.join("unknown.sqlite3"))).is_err());
        assert_eq!(fs::read(&database)?, original);
        let archived = recover_database(&database, Some(&backup))?;
        assert_eq!(fs::read(archived.join("nexora.sqlite3"))?, original);
        assert!(!recovery_pending(&database));
        {
            let recovered = Ledger::open(&database)?;
            assert_eq!(recovered.balance("QA", &account)?, 2500);
            recovered.check_integrity()?;
        }
        let archived_valid = recover_database(&database, None)?;
        assert!(archived_valid.join("nexora.sqlite3").is_file());
        Ledger::open(&database)?.check_integrity()?;
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn consistent_backup_does_not_overwrite_existing_file() -> Result<()> {
        let root = std::env::temp_dir().join(format!("nexora-backup-{}", Uuid::new_v4()));
        fs::create_dir(&root)?;
        let output = root.join("copy.sqlite3");
        let ledger = Ledger::open(":memory:")?;
        let account = ledger.create_account("QA", "Наличные", true)?;
        ledger.backup_to(&output)?;
        assert!(ledger.backup_to(&output).is_err());
        let restored = Ledger::open(&output)?;
        assert_eq!(restored.balance("QA", &account)?, 0);
        drop(restored);
        fs::remove_file(output)?;
        fs::remove_dir(root)?;
        Ok(())
    }
}
