use std::{fs, path::Path};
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
