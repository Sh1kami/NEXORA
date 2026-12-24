use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("База не прошла проверку целостности SQLite")]
    Integrity,
    #[error("Файл изображения повреждён, слишком велик или имеет неподдерживаемый формат")]
    InvalidImage,
    #[error("Недопустимая запись журнала")]
    InvalidEntry,
    #[error("Счёт недоступен на этом сервере")]
    AccountUnavailable,
    #[error("Перед архивированием обнулите счёт и завершите связанные активные сессии")]
    AccountInUse,
    #[error("Идентификатор операции уже использован")]
    DuplicateId,
    #[error("Запись была изменена. Обновите историю и повторите действие")]
    StaleEntry,
    #[error("Эта операция связана со сделкой или целью")]
    LinkedEntry,
    #[error("Переполнение денежной суммы")]
    Overflow,
    #[error("Сверка требует подтверждения причины")]
    ReconciliationRequired,
    #[error("Дата операции должна быть позже предыдущей операции с товаром")]
    InventoryOrder,
}

pub type Result<T> = std::result::Result<T, Error>;

#[repr(i64)]
#[derive(Clone, Copy)]
pub enum Kind {
    Opening = 1,
    Income,
    Expense,
    InventoryPurchase,
    InventorySale,
    Transfer,
    DepositIn,
    DepositOut,
    Interest,
    Adjustment,
    GoalPurchase,
}

pub struct Entry<'a> {
    pub id: Uuid,
    pub server: &'a str,
    pub kind: Kind,
    pub amount: i64,
    pub debit: Option<&'a str>,
    pub credit: Option<&'a str>,
    pub date: i64,
    pub category: &'a str,
    pub comment: &'a str,
}

mod achievements;
pub use achievements::Achievement;
mod analytics;
mod backups;
pub use backups::{recover_database, recovery_backups, recovery_pending};
pub mod cloud;
mod cloud_profile;
mod cloud_sync;
pub mod cloud_static;
pub use cloud_profile::CloudProfile;
pub use cloud_sync::{CloudConflict, SyncStatus};
mod deposits;
mod domain_sync;
mod export;
pub use analytics::Day;
pub use deposits::{Deposit, DepositTerms};
mod farm;
mod finance;
pub mod photos;
mod reconcile;
mod recovery;
mod rentals;
pub use reconcile::{suggested_transfers, Allocation, ReportedBalance};
pub use rentals::{Rental, RentalAsset, RentalPayment, RentalTerms};
mod revisions;
pub use revisions::EntryRouting;
pub mod vault;
pub use farm::{FarmSession, FarmState, FarmTrip, TripReport, ObservedBalance};
mod goals;
mod inventory;
pub use inventory::{
    describe_stock_operation, fifo_quote, SaleQuote, StockLot, StockOperation, StockProduct,
};
mod trade_edit;
mod trade_projection;
pub use trade_edit::{BalanceImpact, TradeEdit};
pub use trade_projection::TradeProjection;
mod trades;
pub use goals::{goal_forecast, Goal, GoalDetails};
pub use trades::{Trade, TradeDetails};

pub use finance::{farm_hourly, trade_profit};

#[derive(Debug, serde::Serialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub balance: i64,
    pub available: bool,
}

#[derive(Debug, serde::Serialize)]
pub struct HistoryRow {
    pub id: Uuid,
    pub version: i64,
    pub date: i64,
    pub kind: i64,
    pub amount: i64,
    pub debit_id: Option<String>,
    pub credit_id: Option<String>,
    pub category: String,
    pub debit: Option<String>,
    pub credit: Option<String>,
    pub comment: String,
}

#[derive(Clone, Copy)]
pub enum HistoryOrder {
    Newest,
    Oldest,
    Amount,
}

pub struct Ledger {
    db: Connection,
    root: Option<std::path::PathBuf>,
}

impl Ledger {
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self> {
        const SCHEMA_VERSION: i64 = 21;
        let path = path.as_ref();
        let mut db = Connection::open(path)?;
        db.create_scalar_function(
            "nexora_contains",
            2,
            rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC,
            |context| {
                let text = context.get::<String>(0)?;
                let query = context.get::<String>(1)?;
                Ok(text.to_lowercase().contains(&query))
            },
        )?;
        db.pragma_update(None, "foreign_keys", true)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        if path.is_file() {
            let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
            if (1..SCHEMA_VERSION).contains(&version) {
                backups::before_migration(&db, path, version)?;
            }
        }
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if !(0..=SCHEMA_VERSION).contains(&version) {
            return Err(rusqlite::Error::InvalidQuery.into());
        }
        if version == 0 {
            tx.execute_batch(include_str!("schema.sql"))?;
        }
        if version < 2 {
            tx.execute_batch(include_str!("schema_v2.sql"))?;
        }
        if version < 3 {
            tx.execute_batch(include_str!("schema_v3.sql"))?;
        }
        if version < 4 {
            tx.execute_batch(include_str!("schema_v4.sql"))?;
        }
        if version < 5 {
            tx.execute_batch(include_str!("schema_v5.sql"))?;
        }
        if version < 6 {
            tx.execute_batch(include_str!("schema_v6.sql"))?;
        }
        if version < 7 {
            tx.execute_batch(include_str!("schema_v7.sql"))?;
        }
        if version < 8 {
            tx.execute_batch(include_str!("schema_v8.sql"))?;
        }
        if version < 9 {
            tx.execute_batch(include_str!("schema_v9.sql"))?;
        }
        if version < 10 {
            tx.execute_batch(include_str!("schema_v10.sql"))?;
        }
        if version < 11 {
            tx.execute_batch(include_str!("schema_v11.sql"))?;
        }
        if version < 12 {
            tx.execute_batch(include_str!("schema_v12.sql"))?;
        }
        if version < 13 {
            tx.execute_batch(include_str!("schema_v13.sql"))?;
        }
        if version < 14 {
            tx.execute_batch(include_str!("schema_v14.sql"))?;
        }
        if version < 15 {
            tx.execute_batch(include_str!("schema_v15.sql"))?;
        }
        if version < 16 {
            tx.execute_batch(include_str!("schema_v16.sql"))?;
        }
        if version < 17 {
            tx.execute_batch(include_str!("schema_v17.sql"))?;
        }
        if version < 18 {
            tx.execute_batch(include_str!("schema_v18.sql"))?;
        }
        if version < 19 {
            tx.execute_batch(include_str!("schema_v19.sql"))?;
        }
        if version < 20 {
            tx.execute_batch(include_str!("schema_v20.sql"))?;
        }
        if version < 21 {
            tx.execute_batch(include_str!("schema_v21.sql"))?;
        }
        tx.commit()?;
        let root = path.is_file().then(|| {
            path.parent()
                .unwrap_or(std::path::Path::new("."))
                .to_path_buf()
        });
        Ok(Self { db, root })
    }

    pub fn local_setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .db
            .query_row(
                "SELECT value FROM local_settings WHERE key=?1",
                [key],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn set_local_setting(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO local_settings(key,value) VALUES (?1,?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn set_local_settings(&mut self,settings:&[(&str,&str)])->Result<()> {
        let tx=self.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for (key,value) in settings {
            tx.execute("INSERT INTO local_settings(key,value) VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn ensure_local_profile_id(&self) -> Result<String> {
        self.db.execute(
            "INSERT INTO local_settings(key,value) VALUES ('local_profile_id',?1)
             ON CONFLICT(key) DO NOTHING",
            [uuid::Uuid::new_v4().to_string()],
        )?;
        Ok(self.db.query_row(
            "SELECT value FROM local_settings WHERE key='local_profile_id'",
            [],
            |row| row.get(0),
        )?)
    }

    pub fn active_server(&self) -> Result<Option<String>> {
        Ok(self
            .db
            .query_row(
                "SELECT value FROM local_settings WHERE key='active_server'",
                [],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn select_server(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        if name.chars().count() > 64
            || !name.starts_with(char::is_alphanumeric)
            || !name
                .chars()
                .all(|ch| ch.is_alphanumeric() || matches!(ch, ' ' | '_' | '-'))
        {
            return Err(Error::InvalidEntry);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let has_accounts: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM accounts WHERE server=?1)",
            [name],
            |row| row.get(0),
        )?;
        if !has_accounts {
            for account in ["Наличные", "Банк"] {
                tx.execute(
                    "INSERT INTO accounts(id,server,name,available) VALUES (?1,?2,?3,1)",
                    params![Uuid::new_v4().to_string(), name, account],
                )?;
            }
        }
        tx.execute(
            "INSERT INTO local_settings(key,value) VALUES ('active_server',?1)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [name],
        )?;
        tx.execute(
            "INSERT INTO local_settings(key,value)
             SELECT 'cloud_server_pending',?1 FROM cloud_identity WHERE singleton=1
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [name],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn create_account(&self, server: &str, name: &str, available: bool) -> Result<String> {
        let name = valid_account_name(name)?;
        let id = Uuid::new_v4().to_string();
        self.db.execute(
            "INSERT INTO accounts(id,server,name,available) VALUES (?1,?2,?3,?4)",
            params![id, server, name, available],
        )?;
        Ok(id)
    }

    pub fn update_account(
        &self,
        server: &str,
        account: &str,
        name: &str,
        available: bool,
    ) -> Result<()> {
        let name = valid_account_name(name)?;
        let changed = self.db.execute(
            "UPDATE accounts SET name=?1,available=?2 WHERE server=?3 AND id=?4 AND archived=0",
            params![name, available, server, account],
        )?;
        if changed != 1 {
            return Err(Error::AccountUnavailable);
        }
        Ok(())
    }

    pub fn archive_account(&self, server: &str, account: &str, archived: bool) -> Result<()> {
        let changed = self.db.execute(
            "UPDATE accounts SET archived=?1 WHERE server=?2 AND id=?3
             AND (?1=0 OR (balance=0 AND NOT EXISTS (
                 SELECT 1 FROM farm_sessions WHERE account=?3 AND state IN (0,1))))",
            params![archived, server, account],
        )?;
        if changed != 1 {
            return Err(Error::AccountInUse);
        }
        Ok(())
    }

    pub fn archived_accounts(&self, server: &str) -> Result<Vec<Account>> {
        self.accounts_by_archive(server, true)
    }

    pub fn balance(&self, server: &str, account: &str) -> Result<i64> {
        Ok(self
            .db
            .query_row(
                "SELECT balance FROM accounts WHERE id=?1 AND server=?2",
                params![account, server],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::AccountUnavailable)?)
    }

    pub fn accounts(&self, server: &str) -> Result<Vec<Account>> {
        self.accounts_by_archive(server, false)
    }

    fn accounts_by_archive(&self, server: &str, archived: bool) -> Result<Vec<Account>> {
        let mut statement = self.db.prepare(
            "SELECT id,name,balance,available FROM accounts
             WHERE server=?1 AND archived=?2 ORDER BY name,id",
        )?;
        let rows = statement.query_map(params![server, archived], |row| {
            Ok(Account {
                id: row.get(0)?,
                name: row.get(1)?,
                balance: row.get(2)?,
                available: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn history(&self, server: &str, limit: u32) -> Result<Vec<HistoryRow>> {
        self.history_page(server, 0, HistoryOrder::Newest, "", limit, 0)
    }

    pub fn history_page(
        &self,
        server: &str,
        kind: u8,
        order: HistoryOrder,
        search: &str,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<HistoryRow>> {
        let order = match order {
            HistoryOrder::Newest => "e.date DESC,e.rowid DESC",
            HistoryOrder::Oldest => "e.date,e.rowid",
            HistoryOrder::Amount => "e.amount DESC,e.date DESC,e.rowid DESC",
        };
        let mut statement = self.db.prepare(&format!(
            "SELECT e.date,e.kind,e.amount,d.name,c.name,e.comment,e.id,e.version,e.debit,e.credit,e.category
             FROM entries e LEFT JOIN accounts d ON d.id=e.debit
             LEFT JOIN accounts c ON c.id=e.credit
             WHERE e.server=?1 AND e.voided=0
               AND (?2=0 OR (?2=2 AND e.kind IN (2,9)) OR (?2=3 AND e.kind IN (3,11)))
               AND (?3='' OR nexora_contains(e.category || ' ' || e.comment || ' ' ||
                  COALESCE(d.name,'') || ' ' || COALESCE(c.name,''),?3))
             ORDER BY {order} LIMIT ?4 OFFSET ?5"
        ))?;
        let rows = statement.query_map(
            params![server, kind, search.trim().to_lowercase(), limit, offset],
            |row| {
                Ok(HistoryRow {
                    date: row.get(0)?,
                    kind: row.get(1)?,
                    amount: row.get(2)?,
                    debit: row.get(3)?,
                    credit: row.get(4)?,
                    comment: row.get(5)?,
                    id: Uuid::parse_str(&row.get::<_, String>(6)?).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            6,
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })?,
                    version: row.get(7)?,
                    debit_id: row.get(8)?,
                    credit_id: row.get(9)?,
                    category: row.get(10)?,
                })
            },
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn post(&mut self, entry: &Entry<'_>) -> Result<bool> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let posted = Self::post_in_transaction(&tx, entry)?;
        tx.commit()?;
        Ok(posted)
    }

    pub fn reconcile(
        &mut self,
        server: &str,
        account: &str,
        actual: i64,
        threshold: u64,
        date: i64,
    ) -> Result<i64> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let expected = tx
            .query_row(
                "SELECT balance FROM accounts WHERE id=?1 AND server=?2 AND archived=0",
                params![account, server],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::AccountUnavailable)?;
        let delta = reconciliation_delta(expected, actual, threshold)?;
        if delta != 0 {
            Self::post_in_transaction(
                &tx,
                &Entry {
                    id: Uuid::new_v4(),
                    server,
                    kind: Kind::Adjustment,
                    amount: delta.checked_abs().ok_or(Error::Overflow)?,
                    debit: (delta < 0).then_some(account),
                    credit: (delta > 0).then_some(account),
                    date,
                    category: "",
                    comment: "Сверка баланса",
                },
            )?;
        }
        tx.commit()?;
        Ok(delta)
    }

    fn post_in_transaction(tx: &Transaction<'_>, entry: &Entry<'_>) -> Result<bool> {
        let shape = (entry.debit.is_some(), entry.credit.is_some());
        let allowed = match entry.kind {
            Kind::Opening | Kind::Income | Kind::InventorySale | Kind::Interest => {
                shape == (false, true)
            }
            Kind::Expense | Kind::InventoryPurchase | Kind::GoalPurchase => shape == (true, false),
            Kind::Transfer | Kind::DepositIn | Kind::DepositOut => shape == (true, true),
            Kind::Adjustment => shape.0 ^ shape.1,
        };
        if !allowed || entry.amount <= 0 || entry.debit == entry.credit {
            return Err(Error::InvalidEntry);
        }
        let id = entry.id.to_string();
        let arguments = params![
            id,
            entry.server,
            entry.kind as i64,
            entry.amount,
            entry.debit,
            entry.credit,
            entry.date,
            entry.category,
            entry.comment
        ];
        let same: Option<bool> = tx.query_row(
            "SELECT voided=0 AND server=?2 AND kind=?3 AND amount=?4 AND debit IS ?5 AND credit IS ?6
             AND date=?7 AND category=?8 AND comment=?9 FROM entries WHERE id=?1",
            arguments, |row| row.get(0),
        ).optional()?;
        if let Some(same) = same {
            return if same {
                Ok(false)
            } else {
                Err(Error::DuplicateId)
            };
        }
        for (account, delta) in [(entry.debit, -entry.amount), (entry.credit, entry.amount)] {
            if let Some(account) = account {
                let balance: i64 = tx
                    .query_row(
                        "SELECT balance FROM accounts WHERE id=?1 AND server=?2 AND archived=0",
                        params![account, entry.server],
                        |row| row.get(0),
                    )
                    .optional()?
                    .ok_or(Error::AccountUnavailable)?;
                let next = balance.checked_add(delta).ok_or(Error::Overflow)?;
                tx.execute(
                    "UPDATE accounts SET balance=?1 WHERE id=?2",
                    params![next, account],
                )?;
            }
        }
        tx.execute(
            "INSERT INTO entries(id,server,kind,amount,debit,credit,date,category,comment)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            arguments,
        )?;
        tx.execute("INSERT INTO outbox(entry_id) VALUES (?1)", [&id])?;
        Ok(true)
    }
}

fn valid_account_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 128 || name.chars().any(char::is_control) {
        return Err(Error::InvalidEntry);
    }
    Ok(name)
}

pub fn reconciliation_delta(expected: i64, actual: i64, threshold: u64) -> Result<i64> {
    let delta = actual.checked_sub(expected).ok_or(Error::Overflow)?;
    if delta.unsigned_abs() > threshold {
        return Err(Error::ReconciliationRequired);
    }
    Ok(delta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_and_replay() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let cash = ledger.create_account("A", "Наличные", true)?;
        let bank = ledger.create_account("A", "Банк", true)?;
        let opening = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Opening,
            amount: 1_000_000,
            debit: None,
            credit: Some(&cash),
            date: 0,
            category: "",
            comment: "",
        };
        assert!(ledger.post(&opening)?);
        assert!(!ledger.post(&opening)?);
        let transfer = Entry {
            id: Uuid::new_v4(),
            kind: Kind::Transfer,
            amount: 500_000,
            debit: Some(&cash),
            credit: Some(&bank),
            ..opening
        };
        assert!(ledger.post(&transfer)?);
        assert_eq!(ledger.balance("A", &cash)?, 500_000);
        assert_eq!(ledger.balance("A", &bank)?, 500_000);
        Ok(())
    }

    #[test]
    fn overflow_rolls_back_both_accounts() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let cash = ledger.create_account("A", "Наличные", true)?;
        let bank = ledger.create_account("A", "Банк", true)?;
        let opening = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Opening,
            amount: i64::MAX,
            debit: None,
            credit: Some(&bank),
            date: 0,
            category: "",
            comment: "",
        };
        ledger.post(&opening)?;
        let transfer = Entry {
            id: Uuid::new_v4(),
            kind: Kind::Transfer,
            amount: 1,
            debit: Some(&cash),
            credit: Some(&bank),
            ..opening
        };
        assert!(matches!(ledger.post(&transfer), Err(Error::Overflow)));
        assert_eq!(ledger.balance("A", &cash)?, 0);
        assert_eq!(ledger.balance("A", &bank)?, i64::MAX);
        Ok(())
    }

    #[test]
    fn reconciliation_preserves_exact_difference() -> Result<()> {
        assert_eq!(reconciliation_delta(1_000_000, 999_800, 500)?, -200);
        assert!(matches!(
            reconciliation_delta(1_000_000, 999_499, 500),
            Err(Error::ReconciliationRequired)
        ));
        Ok(())
    }
}

/// Bundled OFL font for Russian text and financial notation.
pub const UI_FONT: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");
