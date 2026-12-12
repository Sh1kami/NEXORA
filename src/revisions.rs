use rusqlite::{params, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::{Error, Ledger, Result};

struct Current {
    amount: i64,
    debit: Option<String>,
    credit: Option<String>,
    version: i64,
    voided: bool,
    linked: bool,
    kind: i64,
    date: i64,
}

pub struct EntryRouting<'a> {
    pub debit: Option<&'a str>,
    pub credit: Option<&'a str>,
    pub date: i64,
}

impl Ledger {
    pub fn revise_entry(
        &mut self,
        server: &str,
        id: Uuid,
        expected_version: i64,
        replacement: Option<(i64, &str, &str)>,
    ) -> Result<()> {
        self.revise_routed_entry(server, id, expected_version, replacement, None)
    }

    pub fn revise_routed_entry(
        &mut self,
        server: &str,
        id: Uuid,
        expected_version: i64,
        replacement: Option<(i64, &str, &str)>,
        routing: Option<EntryRouting<'_>>,
    ) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = id.to_string();
        let current = tx
            .query_row(
                "SELECT amount,debit,credit,version,voided,kind,
             EXISTS(SELECT 1 FROM goals WHERE purchase_entry=e.id) OR
             EXISTS(SELECT 1 FROM trades WHERE purchase=e.id OR sale=e.id) OR
             EXISTS(SELECT 1 FROM trade_costs WHERE entry=e.id) OR
             EXISTS(SELECT 1 FROM rental_entries WHERE entry=e.id),date
             FROM entries e WHERE server=?1 AND id=?2",
                params![server, id],
                |row| {
                    Ok(Current {
                        amount: row.get(0)?,
                        debit: row.get(1)?,
                        credit: row.get(2)?,
                        version: row.get(3)?,
                        voided: row.get(4)?,
                        kind: row.get(5)?,
                        linked: row.get(6)?,
                        date: row.get(7)?,
                    })
                },
            )
            .optional()?
            .ok_or(Error::InvalidEntry)?;
        if current.version != expected_version || current.voided {
            return Err(Error::StaleEntry);
        }
        if current.linked || !matches!(current.kind, 1 | 2 | 3 | 6 | 10) {
            return Err(Error::LinkedEntry);
        }
        let (amount, category, comment) = replacement.unwrap_or((current.amount, "", ""));
        if amount <= 0 {
            return Err(Error::InvalidEntry);
        }
        let route = routing.unwrap_or(EntryRouting {
            debit: current.debit.as_deref(),
            credit: current.credit.as_deref(),
            date: current.date,
        });
        if replacement.is_some() {
            if route.debit.is_some() != current.debit.is_some()
                || route.credit.is_some() != current.credit.is_some()
                || route.debit == route.credit
                || route.date < 0
            {
                return Err(Error::InvalidEntry);
            }
            for (old, new) in [
                (current.debit.as_deref(), route.debit),
                (current.credit.as_deref(), route.credit),
            ] {
                if let Some(new) = new.filter(|new| Some(*new) != old) {
                    let available: bool = tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND server=?2 AND archived=0)",
                        params![new, server], |row| row.get(0),
                    )?;
                    if !available {
                        return Err(Error::AccountUnavailable);
                    }
                }
            }
            if route.date != current.date {
                let outside: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM farm_entries f JOIN farm_sessions s ON s.id=f.session
                     WHERE f.entry=?1 AND (?2<s.started OR (s.ended IS NOT NULL AND ?2>s.ended)))",
                    params![id, route.date], |row| row.get(0),
                )?;
                if outside {
                    return Err(Error::LinkedEntry);
                }
            }
        }
        let applied = if replacement.is_some() {
            i128::from(amount)
        } else {
            0
        };
        let mut adjustments = std::collections::BTreeMap::new();
        for (account, delta) in [
            (current.debit.as_deref(), i128::from(current.amount)),
            (current.credit.as_deref(), -i128::from(current.amount)),
            (route.debit, -applied),
            (route.credit, applied),
        ] {
            if let Some(account) = account {
                *adjustments.entry(account).or_insert(0) += delta;
            }
        }
        for (account, delta) in adjustments {
            if delta != 0 {
                let balance: i64 = tx
                    .query_row(
                        "SELECT balance FROM accounts WHERE id=?1 AND server=?2",
                        params![account, server],
                        |row| row.get(0),
                    )
                    .optional()?
                    .ok_or(Error::AccountUnavailable)?;
                let next =
                    i64::try_from(i128::from(balance) + delta).map_err(|_| Error::Overflow)?;
                tx.execute(
                    "UPDATE accounts SET balance=?1 WHERE id=?2",
                    params![next, account],
                )?;
            }
        }
        tx.execute(
            "INSERT INTO entry_revisions(entry,version,amount,debit,credit,date,category,comment,voided)
             SELECT id,version,amount,debit,credit,date,category,comment,voided FROM entries WHERE id=?1",
            [&id],
        )?;
        let version = expected_version.checked_add(1).ok_or(Error::Overflow)?;
        if replacement.is_some() {
            tx.execute(
                "UPDATE entries SET amount=?1,category=?2,comment=?3,version=?4,
                 debit=?5,credit=?6,date=?7,modified=unixepoch() WHERE id=?8",
                params![
                    amount,
                    category,
                    comment,
                    version,
                    route.debit,
                    route.credit,
                    route.date,
                    id
                ],
            )?;
        } else {
            tx.execute(
                "UPDATE entries SET voided=1,version=?1,modified=unixepoch() WHERE id=?2",
                params![version, id],
            )?;
        }
        tx.execute(
            "INSERT INTO outbox(entry_id) VALUES (?1) ON CONFLICT DO NOTHING",
            [&id],
        )?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, Kind};

    #[test]
    fn revision_compare_and_swap_and_logical_deletion() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let bank = ledger.create_account("A", "Банк", true)?;
        let operation = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Income,
            amount: 56,
            debit: None,
            credit: Some(&bank),
            date: 0,
            category: "",
            comment: "",
        };
        ledger.post(&operation)?;
        ledger.revise_entry("A", operation.id, 1, Some((50, "Работа", "")))?;
        assert_eq!(ledger.balance("A", &bank)?, 50);
        assert!(matches!(
            ledger.revise_entry("A", operation.id, 1, None),
            Err(Error::StaleEntry)
        ));
        let cash = ledger.create_account("A", "Наличные", true)?;
        ledger.revise_routed_entry(
            "A",
            operation.id,
            2,
            Some((60, "Работа", "")),
            Some(EntryRouting {
                debit: None,
                credit: Some(&cash),
                date: 86_400,
            }),
        )?;
        assert_eq!(ledger.balance("A", &bank)?, 0);
        assert_eq!(ledger.balance("A", &cash)?, 60);
        assert_eq!(ledger.timeline("A", 0, 1)?[0].income, 0);
        assert_eq!(ledger.timeline("A", 0, 1)?[1].income, 60);
        ledger.revise_entry("A", operation.id, 3, None)?;
        assert_eq!(ledger.balance("A", &cash)?, 0);
        assert!(ledger.history("A", 5)?.is_empty());
        assert!(matches!(ledger.post(&operation), Err(Error::DuplicateId)));
        Ok(())
    }
}
