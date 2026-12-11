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
}

impl Ledger {
    pub fn revise_entry(
        &mut self,
        server: &str,
        id: Uuid,
        expected_version: i64,
        replacement: Option<(i64, &str, &str)>,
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
             EXISTS(SELECT 1 FROM trade_costs WHERE entry=e.id)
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
        let applied = if replacement.is_some() {
            i128::from(amount)
        } else {
            0
        };
        let difference = applied - i128::from(current.amount);
        for (account, delta) in [(current.debit, -difference), (current.credit, difference)] {
            if let Some(account) = account {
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
                "UPDATE entries SET amount=?1,category=?2,comment=?3,version=?4,modified=unixepoch()
                 WHERE id=?5",
                params![amount, category, comment, version, id],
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
        ledger.revise_entry("A", operation.id, 2, None)?;
        assert_eq!(ledger.balance("A", &bank)?, 0);
        assert!(ledger.history("A", 5)?.is_empty());
        assert!(matches!(ledger.post(&operation), Err(Error::DuplicateId)));
        Ok(())
    }
}
