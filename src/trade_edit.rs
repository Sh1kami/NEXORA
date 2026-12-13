use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::{Error, Ledger, Result};

pub struct TradeEdit<'a> {
    pub title: &'a str,
    pub purchase: i64,
    pub sale: Option<i64>,
    pub removed: bool,
    pub version: i64,
}

#[derive(serde::Serialize)]
pub struct BalanceImpact {
    pub name: String,
    pub before: i64,
    pub after: i64,
    account: String,
}

struct Part {
    id: String,
    before: i64,
    after: i64,
    debit: Option<String>,
    credit: Option<String>,
    voided: bool,
    will_void: bool,
}

impl Ledger {
    pub fn trade_impact(
        &self,
        server: &str,
        id: &str,
        edit: &TradeEdit<'_>,
    ) -> Result<Vec<BalanceImpact>> {
        let (_, balances) = prepare(&self.db, server, id, edit)?;
        Ok(balances)
    }

    pub fn edit_trade(&mut self, server: &str, id: &str, edit: &TradeEdit<'_>) -> Result<()> {
        self.edit_trade_with_details(server, id, edit, None)
    }

    pub fn edit_trade_with_details(
        &mut self,
        server: &str,
        id: &str,
        edit: &TradeEdit<'_>,
        details: Option<&crate::TradeDetails>,
    ) -> Result<()> {
        let details = details.map(crate::TradeDetails::encoded).transpose()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (parts, balances) = prepare(&tx, server, id, edit)?;
        for balance in balances {
            tx.execute(
                "UPDATE accounts SET balance=?1 WHERE id=?2",
                params![balance.after, balance.account],
            )?;
        }
        for part in parts {
            if part.before == part.after && part.voided == part.will_void {
                continue;
            }
            tx.execute(
                "INSERT INTO entry_revisions(entry,version,amount,debit,credit,date,category,comment,voided)
                 SELECT id,version,amount,debit,credit,date,category,comment,voided FROM entries WHERE id=?1",
                [&part.id],
            )?;
            tx.execute(
                "UPDATE entries SET amount=?1,voided=?2,version=version+1,modified=unixepoch() WHERE id=?3",
                params![part.after,part.will_void,part.id],
            )?;
            tx.execute(
                "INSERT INTO outbox(entry_id) VALUES (?1) ON CONFLICT DO NOTHING",
                [&part.id],
            )?;
        }
        tx.execute(
            "UPDATE trades SET title=?1,removed=?2,version=version+1,details=COALESCE(?3,details) WHERE id=?4",
            params![edit.title.trim(), edit.removed, details, id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn link_trade_expense(&mut self, server: &str, trade: &str, entry: Uuid) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let entry = entry.to_string();
        let (expense, purchase): (i64, i64) = tx
            .query_row(
                "SELECT e.amount,p.amount FROM trades t JOIN entries p ON p.id=t.purchase
             JOIN entries e ON e.id=?1 AND e.server=t.server AND e.kind=3 AND e.voided=0
             WHERE t.id=?2 AND t.server=?3 AND t.removed=0
             AND NOT EXISTS(SELECT 1 FROM goals WHERE purchase_entry=e.id)",
                params![entry, trade, server],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(Error::InvalidEntry)?;
        let already: i64 = tx.query_row(
            "SELECT COALESCE(SUM(e.amount),0) FROM trade_costs c JOIN entries e ON e.id=c.entry WHERE c.trade=?1",
            [trade], |row| row.get(0),
        )?;
        purchase
            .checked_add(already)
            .and_then(|value| value.checked_add(expense))
            .ok_or(Error::Overflow)?;
        tx.execute(
            "INSERT INTO trade_costs(trade,entry,imported) VALUES (?1,?2,1)",
            params![trade, entry],
        )?;
        tx.execute("UPDATE trades SET version=version+1 WHERE id=?1", [trade])?;
        tx.commit()?;
        Ok(())
    }
}

fn prepare(
    db: &Connection,
    server: &str,
    id: &str,
    edit: &TradeEdit<'_>,
) -> Result<(Vec<Part>, Vec<BalanceImpact>)> {
    if edit.title.trim().is_empty()
        || edit.purchase <= 0
        || edit.sale.is_some_and(|value| value <= 0)
    {
        return Err(Error::InvalidEntry);
    }
    let (purchase, sale, version): (String, Option<String>, i64) = db
        .query_row(
            "SELECT purchase,sale,version FROM trades WHERE id=?1 AND server=?2",
            params![id, server],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or(Error::InvalidEntry)?;
    if version != edit.version {
        return Err(Error::StaleEntry);
    }
    if sale.is_some() != edit.sale.is_some() {
        return Err(Error::InvalidEntry);
    }
    let mut parts = vec![part(db, purchase, Some(edit.purchase), edit.removed)?];
    if let (Some(sale), Some(new)) = (sale, edit.sale) {
        parts.push(part(db, sale, Some(new), edit.removed)?);
    }
    let mut statement = db.prepare("SELECT entry,imported FROM trade_costs WHERE trade=?1")?;
    let costs = statement.query_map([id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
    })?;
    let mut total = edit.purchase;
    for cost in costs {
        let (entry, imported) = cost?;
        let expense = part(db, entry, None, edit.removed && !imported)?;
        total = total.checked_add(expense.after).ok_or(Error::Overflow)?;
        parts.push(expense);
    }
    let mut moves = BTreeMap::<&str, i128>::new();
    for part in &parts {
        let old = if part.voided {
            0
        } else {
            i128::from(part.before)
        };
        let new = if part.will_void {
            0
        } else {
            i128::from(part.after)
        };
        let delta = new - old;
        for (account, amount) in [
            (part.debit.as_deref(), -delta),
            (part.credit.as_deref(), delta),
        ] {
            if let Some(account) = account {
                *moves.entry(account).or_default() += amount;
            }
        }
    }
    let mut balances = Vec::new();
    for (account, delta) in moves {
        let (name, before): (String, i64) = db
            .query_row(
                "SELECT name,balance FROM accounts WHERE server=?1 AND id=?2",
                params![server, account],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(Error::AccountUnavailable)?;
        let after = i64::try_from(i128::from(before) + delta).map_err(|_| Error::Overflow)?;
        balances.push(BalanceImpact {
            name,
            before,
            after,
            account: account.into(),
        });
    }
    Ok((parts, balances))
}

fn part(db: &Connection, id: String, update: Option<i64>, will_void: bool) -> Result<Part> {
    Ok(db.query_row(
        "SELECT amount,debit,credit,voided FROM entries WHERE id=?1",
        [&id],
        |row| {
            let before = row.get(0)?;
            Ok(Part {
                id: id.clone(),
                before,
                after: update.unwrap_or(before),
                debit: row.get(1)?,
                credit: row.get(2)?,
                voided: row.get(3)?,
                will_void,
            })
        },
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, Kind};

    #[test]
    fn edit_remove_restore_trade_recalculates_the_two_legs() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let bank = ledger.create_account("QA", "Банк", true)?;
        let opening = Entry {
            id: Uuid::new_v4(),
            server: "QA",
            kind: Kind::Opening,
            amount: 500,
            debit: None,
            credit: Some(&bank),
            date: 0,
            category: "",
            comment: "",
        };
        ledger.post(&opening)?;
        let purchase = Uuid::new_v4();
        ledger.purchase_item(Entry {
            id: purchase,
            amount: 100,
            debit: Some(&bank),
            credit: None,
            comment: "Товар",
            ..opening
        })?;
        let trade = purchase.to_string();
        ledger.sell_item(
            &trade,
            Entry {
                id: Uuid::new_v4(),
                amount: 150,
                ..opening
            },
        )?;
        let version = ledger.trades("QA")?[0].version;
        let edit = TradeEdit {
            title: "Товар",
            purchase: 120,
            sale: Some(200),
            removed: false,
            version,
        };
        assert_eq!(ledger.trade_impact("QA", &trade, &edit)?[0].after, 580);
        ledger.edit_trade("QA", &trade, &edit)?;
        assert_eq!(ledger.trades("QA")?[0].profit, Some(80));
        ledger.edit_trade(
            "QA",
            &trade,
            &TradeEdit {
                removed: true,
                version: version + 1,
                ..edit
            },
        )?;
        assert_eq!(ledger.balance("QA", &bank)?, 500);
        ledger.edit_trade(
            "QA",
            &trade,
            &TradeEdit {
                removed: false,
                version: version + 2,
                ..edit
            },
        )?;
        assert_eq!(ledger.balance("QA", &bank)?, 580);
        Ok(())
    }
}
