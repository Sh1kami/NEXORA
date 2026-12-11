use rusqlite::{params, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::{Entry, Error, Kind, Ledger, Result};

pub struct Goal {
    pub id: String,
    pub name: String,
    pub price: i64,
    pub completed: bool,
}

impl Ledger {
    pub fn create_goal(&self, server: &str, name: &str, price: i64) -> Result<String> {
        if server.trim().is_empty() || name.trim().is_empty() || price <= 0 {
            return Err(Error::InvalidEntry);
        }
        let id = Uuid::new_v4().to_string();
        self.db.execute(
            "INSERT INTO goals(id,server,name,price) VALUES (?1,?2,?3,?4)",
            params![id, server, name, price],
        )?;
        Ok(id)
    }

    pub fn goals(&self, server: &str) -> Result<Vec<Goal>> {
        let mut query = self.db.prepare(
            "SELECT id,name,price,purchase_entry IS NOT NULL FROM goals
             WHERE server=?1 ORDER BY purchase_entry IS NOT NULL,created,id",
        )?;
        let rows = query.query_map([server], |row| {
            Ok(Goal {
                id: row.get(0)?,
                name: row.get(1)?,
                price: row.get(2)?,
                completed: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn purchase_goal(
        &mut self,
        server: &str,
        goal: &str,
        account: &str,
        actual_price: i64,
        date: i64,
    ) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let name: String = tx
            .query_row(
                "SELECT name FROM goals WHERE id=?1 AND server=?2 AND purchase_entry IS NULL",
                params![goal, server],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::InvalidEntry)?;
        let id = Uuid::new_v4();
        Self::post_in_transaction(
            &tx,
            &Entry {
                id,
                server,
                kind: Kind::GoalPurchase,
                amount: actual_price,
                debit: Some(account),
                credit: None,
                date,
                category: "",
                comment: &name,
            },
        )?;
        tx.execute(
            "UPDATE goals SET purchase_entry=?1 WHERE id=?2",
            params![id.to_string(), goal],
        )?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purchase_goal_once() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let cash = ledger.create_account("A", "Наличные", true)?;
        ledger.post(&Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Opening,
            amount: 10_000_000,
            debit: None,
            credit: Some(&cash),
            date: 0,
            category: "",
            comment: "",
        })?;
        let goal = ledger.create_goal("A", "Автомобиль", 6_000_000)?;
        ledger.purchase_goal("A", &goal, &cash, 6_000_000, 1)?;
        assert!(ledger
            .purchase_goal("A", &goal, &cash, 6_000_000, 1)
            .is_err());
        assert_eq!(ledger.balance("A", &cash)?, 4_000_000);
        assert!(ledger.goals("A")?[0].completed);
        Ok(())
    }
}
