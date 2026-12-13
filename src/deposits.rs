use rusqlite::{params, TransactionBehavior};
use uuid::Uuid;

use crate::{Entry, Error, Kind, Ledger, Result};

#[derive(Clone, Copy, serde::Serialize)]
pub struct DepositTerms {
    pub rate_bps: u32,
    pub period_days: u32,
    pub compound: bool,
}

#[derive(serde::Serialize)]
pub struct Deposit {
    pub account: String,
    pub name: String,
    pub balance: i64,
    pub opened: i64,
    pub terms: DepositTerms,
}

impl Deposit {
    pub fn estimate(&self, horizon_days: u32) -> Result<i64> {
        if !self.terms.valid() || horizon_days > 36_600 {
            return Err(Error::InvalidEntry);
        }
        let principal = i128::from(self.balance.max(0));
        let mut accumulated = 0_i128;
        for _ in 0..horizon_days / self.terms.period_days {
            let base = principal + if self.terms.compound { accumulated } else { 0 };
            accumulated += base * i128::from(self.terms.rate_bps) / 10_000;
            if principal + accumulated > i128::from(i64::MAX) {
                return Err(Error::Overflow);
            }
        }
        Ok(accumulated as i64)
    }
}

impl DepositTerms {
    fn valid(self) -> bool {
        (1..=3650).contains(&self.period_days) && self.rate_bps <= 1_000_000
    }
}

impl Ledger {
    pub fn open_deposit(
        &mut self,
        server: &str,
        name: &str,
        available: bool,
        terms: DepositTerms,
        opened: i64,
    ) -> Result<String> {
        if server.trim().is_empty() || name.trim().is_empty() || !terms.valid() || opened < 0 {
            return Err(Error::InvalidEntry);
        }
        let id = Uuid::new_v4().to_string();
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO accounts(id,server,name,available) VALUES (?1,?2,?3,?4)",
            params![id, server, name, available],
        )?;
        tx.execute(
            "INSERT INTO deposit_terms(account,rate_bps,period_days,compound,opened)
             VALUES (?1,?2,?3,?4,?5)",
            params![
                id,
                terms.rate_bps,
                terms.period_days,
                terms.compound,
                opened
            ],
        )?;
        tx.commit()?;
        Ok(id)
    }

    pub fn deposits(&self, server: &str) -> Result<Vec<Deposit>> {
        let mut query = self.db.prepare(
            "SELECT a.id,a.name,a.balance,d.opened,d.rate_bps,d.period_days,d.compound
             FROM deposit_terms d JOIN accounts a ON a.id=d.account
             WHERE a.server=?1 AND a.archived=0 ORDER BY d.opened,a.id",
        )?;
        let rows = query.query_map([server], |row| {
            Ok(Deposit {
                account: row.get(0)?,
                name: row.get(1)?,
                balance: row.get(2)?,
                opened: row.get(3)?,
                terms: DepositTerms {
                    rate_bps: row.get(4)?,
                    period_days: row.get(5)?,
                    compound: row.get(6)?,
                },
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn post_deposit_entry(&mut self, deposit: &str, entry: &Entry<'_>) -> Result<bool> {
        if !match entry.kind {
            Kind::DepositIn | Kind::Interest => entry.credit == Some(deposit),
            Kind::DepositOut => entry.debit == Some(deposit),
            _ => false,
        } {
            return Err(Error::InvalidEntry);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let valid: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM deposit_terms d JOIN accounts a ON a.id=d.account
             WHERE a.server=?1 AND a.id=?2 AND a.archived=0)",
            params![entry.server, deposit],
            |row| row.get(0),
        )?;
        if !valid {
            return Err(Error::AccountUnavailable);
        }
        let posted = Self::post_in_transaction(&tx, entry)?;
        tx.commit()?;
        Ok(posted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forecast_does_not_post_interest() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let bank = ledger.create_account("A", "Банк", true)?;
        let deposit = ledger.open_deposit(
            "A",
            "Вклад",
            false,
            DepositTerms {
                rate_bps: 100,
                period_days: 30,
                compound: true,
            },
            1,
        )?;
        let opening = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Opening,
            amount: 1_000_000,
            debit: None,
            credit: Some(&bank),
            date: 1,
            category: "",
            comment: "",
        };
        ledger.post(&opening)?;
        ledger.post_deposit_entry(
            &deposit,
            &Entry {
                id: Uuid::new_v4(),
                kind: Kind::DepositIn,
                debit: Some(&bank),
                credit: Some(&deposit),
                ..opening
            },
        )?;
        assert_eq!(ledger.deposits("A")?[0].estimate(60)?, 20_100);
        assert_eq!(ledger.balance("A", &deposit)?, 1_000_000);
        let interest = Entry {
            id: Uuid::new_v4(),
            kind: Kind::Interest,
            amount: 10_000,
            credit: Some(&deposit),
            ..opening
        };
        assert!(ledger.post_deposit_entry(&deposit, &interest)?);
        assert!(!ledger.post_deposit_entry(&deposit, &interest)?);
        assert_eq!(ledger.balance("A", &deposit)?, 1_010_000);
        Ok(())
    }
}
