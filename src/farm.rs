use rusqlite::{params, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::{farm_hourly, Entry, Error, Kind, Ledger, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum FarmState {
    Running = 0,
    Paused = 1,
    Finished = 2,
    Cancelled = 3,
}

impl TryFrom<i64> for FarmState {
    type Error = Error;

    fn try_from(state: i64) -> Result<Self> {
        match state {
            0 => Ok(Self::Running),
            1 => Ok(Self::Paused),
            2 => Ok(Self::Finished),
            3 => Ok(Self::Cancelled),
            _ => Err(Error::InvalidEntry),
        }
    }
}

#[derive(serde::Serialize)]
pub struct FarmSession {
    pub id: String,
    pub title: String,
    pub started: i64,
    pub transition_at: i64,
    pub ended: Option<i64>,
    pub opening_balance: i64,
    pub closing_balance: Option<i64>,
    pub account: String,
    pub comment: String,
    pub state: FarmState,
    pub active_seconds: u64,
    pub income: i64,
    pub expense: i64,
    pub net: i64,
    pub hourly: Option<i64>,
}

impl Ledger {
    pub fn start_farm(
        &mut self,
        server: &str,
        account: &str,
        title: &str,
        now: i64,
    ) -> Result<String> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 128 || now < 0 {
            return Err(Error::InvalidEntry);
        }
        let id = Uuid::new_v4().to_string();
        let inserted = self.db.execute(
            "INSERT INTO farm_sessions(id,server,title,account,started,transition_at,initial_balance)
             SELECT ?1,server,?2,id,?3,?3,balance FROM accounts
             WHERE server=?4 AND id=?5 AND archived=0",
            params![id, title, now, server, account],
        )?;
        if inserted == 0 {
            return Err(Error::AccountUnavailable);
        }
        Ok(id)
    }

    pub fn change_farm_state(
        &mut self,
        server: &str,
        session: &str,
        next: FarmState,
        now: i64,
        actual_balance: Option<i64>,
    ) -> Result<()> {
        self.transition_farm(server, session, next, now, actual_balance, None)
    }

    /// Assign only the unrecorded difference to this session after user confirmation.
    pub fn settle_farm(
        &mut self,
        server: &str,
        session: &str,
        now: i64,
        actual_balance: i64,
        expected_balance: i64,
    ) -> Result<()> {
        self.transition_farm(
            server,
            session,
            FarmState::Finished,
            now,
            Some(actual_balance),
            Some(expected_balance),
        )
    }

    fn transition_farm(
        &mut self,
        server: &str,
        session: &str,
        next: FarmState,
        now: i64,
        actual_balance: Option<i64>,
        expected_balance: Option<i64>,
    ) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (state, then, active, account): (i64, i64, i64, String) = tx.query_row(
            "SELECT state,transition_at,active_seconds,account FROM farm_sessions WHERE id=?1 AND server=?2",
            params![session, server], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        ).optional()?.ok_or(Error::InvalidEntry)?;
        let state = FarmState::try_from(state)?;
        let valid_transition = matches!(
            (state, next),
            (
                FarmState::Running,
                FarmState::Paused | FarmState::Finished | FarmState::Cancelled
            ) | (
                FarmState::Paused,
                FarmState::Running | FarmState::Finished | FarmState::Cancelled
            )
        );
        if !valid_transition
            || now < then
            || (next == FarmState::Finished) != actual_balance.is_some()
        {
            return Err(Error::InvalidEntry);
        }
        let active = active_time(active, state, then, now)?;
        let ended = matches!(next, FarmState::Finished | FarmState::Cancelled).then_some(now);
        if let (Some(actual), Some(expected)) = (actual_balance, expected_balance) {
            let current: i64 = tx
                .query_row(
                    "SELECT balance FROM accounts WHERE id=?1 AND server=?2 AND archived=0",
                    params![account, server],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or(Error::AccountUnavailable)?;
            if current != expected {
                return Err(Error::StaleEntry);
            }
            let difference = actual.checked_sub(current).ok_or(Error::Overflow)?;
            if difference != 0 {
                let entry = Entry {
                    id: Uuid::new_v4(),
                    server,
                    kind: if difference > 0 {
                        Kind::Income
                    } else {
                        Kind::Expense
                    },
                    amount: difference.checked_abs().ok_or(Error::Overflow)?,
                    debit: (difference < 0).then_some(account.as_str()),
                    credit: (difference > 0).then_some(account.as_str()),
                    date: now,
                    category: "Фарм",
                    comment: "Разница при завершении сессии",
                };
                Self::post_in_transaction(&tx, &entry)?;
                tx.execute(
                    "INSERT INTO farm_entries(session,entry) VALUES (?1,?2)",
                    params![session, entry.id.to_string()],
                )?;
            }
        }
        tx.execute(
            "UPDATE farm_sessions SET state=?1,transition_at=?2,active_seconds=?3,ended=?4,
             final_balance=?5 WHERE id=?6",
            params![next as i64, now, active, ended, actual_balance, session],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn post_farm_entry(&mut self, session: &str, entry: &Entry<'_>) -> Result<bool> {
        if !matches!(entry.kind, Kind::Income | Kind::Expense) {
            return Err(Error::InvalidEntry);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let valid: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM farm_sessions WHERE server=?1 AND id=?2
             AND state<>3 AND ?3>=started AND (ended IS NULL OR ?3<=ended))",
            params![entry.server, session, entry.date],
            |row| row.get(0),
        )?;
        if !valid {
            return Err(Error::InvalidEntry);
        }
        let posted = Self::post_in_transaction(&tx, entry)?;
        tx.execute(
            "INSERT INTO farm_entries(session,entry) VALUES (?1,?2)
             ON CONFLICT(session,entry) DO NOTHING",
            params![session, entry.id.to_string()],
        )?;
        tx.commit()?;
        Ok(posted)
    }

    pub fn link_farm_entry(&self, server: &str, session: &str, entry: Uuid) -> Result<bool> {
        let id = entry.to_string();
        let changed = self.db.execute(
            "INSERT INTO farm_entries(session,entry)
             SELECT s.id,e.id FROM farm_sessions s JOIN entries e ON e.server=s.server
             WHERE s.server=?1 AND s.id=?2 AND e.id=?3 AND s.state<>3 AND e.kind IN (2,3)
             AND e.date>=s.started AND (s.ended IS NULL OR e.date<=s.ended)
             ON CONFLICT(session,entry) DO NOTHING",
            params![server, session, id],
        )?;
        Ok(changed == 1)
    }

    pub fn edit_farm(
        &self,
        server: &str,
        session: &str,
        title: &str,
        comment: &str,
        active: Option<i64>,
    ) -> Result<()> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 128 || comment.chars().count() > 2048 {
            return Err(Error::InvalidEntry);
        }
        let changed = self.db.execute(
            "UPDATE farm_sessions SET title=?1,comment=?2,active_seconds=COALESCE(?3,active_seconds)
             WHERE server=?4 AND id=?5 AND
               (?3 IS NULL OR (state=2 AND ?3 BETWEEN 0 AND ended-started))",
            params![title, comment.trim(), active, server, session],
        )?;
        if changed != 1 {
            return Err(Error::InvalidEntry);
        }
        Ok(())
    }

    pub fn farm_sessions(&self, server: &str, now: i64) -> Result<Vec<FarmSession>> {
        let mut query = self.db.prepare(
            "SELECT id,title,started,ended,initial_balance,final_balance,state,transition_at,active_seconds,account,comment
             FROM farm_sessions WHERE server=?1 ORDER BY started DESC,id",
        )?;
        let mut rows = query.query([server])?;
        let mut result = Vec::new();
        let mut financial = self.db.prepare(
            "SELECT e.kind,e.amount FROM farm_entries f JOIN entries e ON e.id=f.entry
             WHERE f.session=?1 AND e.voided=0",
        )?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let state = FarmState::try_from(row.get::<_, i64>(6)?)?;
            let active = u64::try_from(active_time(row.get(8)?, state, row.get(7)?, now)?)
                .map_err(|_| Error::Overflow)?;
            let mut income = 0_i64;
            let mut expense = 0_i64;
            if state != FarmState::Cancelled {
                let mut entries = financial.query([&id])?;
                while let Some(entry) = entries.next()? {
                    let total = if entry.get::<_, i64>(0)? == 2 {
                        &mut income
                    } else {
                        &mut expense
                    };
                    *total = total.checked_add(entry.get(1)?).ok_or(Error::Overflow)?;
                }
            }
            let net = income.checked_sub(expense).ok_or(Error::Overflow)?;
            result.push(FarmSession {
                id,
                title: row.get(1)?,
                started: row.get(2)?,
                transition_at: row.get(7)?,
                ended: row.get(3)?,
                opening_balance: row.get(4)?,
                closing_balance: row.get(5)?,
                account: row.get(9)?,
                comment: row.get(10)?,
                state,
                active_seconds: active,
                income,
                expense,
                net,
                hourly: farm_hourly(net, active)?,
            });
        }
        Ok(result)
    }
}

fn active_time(active: i64, state: FarmState, then: i64, now: i64) -> Result<i64> {
    if state != FarmState::Running || now <= then {
        return Ok(active);
    }
    let elapsed = now.checked_sub(then).ok_or(Error::Overflow)?;
    active.checked_add(elapsed).ok_or(Error::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_balance_allocates_only_the_unrecorded_difference() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let bank = ledger.create_account("A", "Банк", true)?;
        let opening = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Opening,
            amount: 1_000_000,
            debit: None,
            credit: Some(&bank),
            date: 0,
            category: "",
            comment: "",
        };
        ledger.post(&opening)?;
        let first = ledger.start_farm("A", &bank, "Дальнобой", 0)?;
        let second = ledger.start_farm("A", &bank, "Курьер", 10)?;
        ledger.post(&Entry {
            id: Uuid::new_v4(),
            kind: Kind::Income,
            amount: 50_000,
            date: 100,
            ..opening
        })?;
        assert!(matches!(
            ledger.settle_farm("A", &first, 9000, 1_430_000, 1_000_000),
            Err(Error::StaleEntry)
        ));
        ledger.settle_farm("A", &first, 9000, 1_430_000, 1_050_000)?;
        ledger.settle_farm("A", &second, 9010, 1_430_000, 1_430_000)?;
        let rows = ledger.farm_sessions("A", 12_000)?;
        assert_eq!(rows[0].net, 0);
        assert_eq!(rows[1].net, 380_000);
        assert_eq!(rows[1].hourly, Some(152_000));
        assert_eq!(ledger.balance("A", &bank)?, 1_430_000);
        assert!(ledger
            .settle_farm("A", &first, 12_000, 1_430_000, 1_430_000)
            .is_err());
        Ok(())
    }

    #[test]
    fn independent_timers_and_unique_income_attribution() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let bank = ledger.create_account("A", "Банк", true)?;
        let first = ledger.start_farm("A", &bank, "Такси", 0)?;
        let second = ledger.start_farm("A", &bank, "Курьер", 100)?;
        ledger.change_farm_state("A", &first, FarmState::Paused, 2500, None)?;
        ledger.change_farm_state("A", &first, FarmState::Running, 2600, None)?;
        let entry = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Income,
            amount: 380_000,
            debit: None,
            credit: Some(&bank),
            date: 4000,
            category: "",
            comment: "",
        };
        ledger.post(&entry)?;
        assert!(ledger.link_farm_entry("A", &first, entry.id)?);
        assert!(!ledger.link_farm_entry("A", &first, entry.id)?);
        assert!(ledger.link_farm_entry("A", &second, entry.id).is_err());
        ledger.post(&Entry {
            id: Uuid::new_v4(),
            amount: 50_000,
            ..entry
        })?;
        ledger.change_farm_state("A", &first, FarmState::Finished, 9100, Some(430_000))?;
        let rows = ledger.farm_sessions("A", 12_000)?;
        assert_eq!(rows[0].net, 0);
        assert_eq!(rows[1].active_seconds, 9000);
        assert_eq!(rows[1].hourly, Some(152_000));
        assert_eq!(ledger.balance("A", &bank)?, 430_000);
        Ok(())
    }
}
