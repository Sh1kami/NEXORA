use rusqlite::{params, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::{Entry, Error, Kind, Ledger, Result};

#[derive(serde::Serialize)]
pub struct Goal {
    pub id: String,
    pub name: String,
    pub price: i64,
    pub completed: bool,
    pub description: String,
    pub category: String,
    pub priority: u8,
    pub main: bool,
    pub desired_date: Option<String>,
    pub archived: bool,
    pub completed_at: Option<i64>,
    pub is_public: bool,
    pub public_photo: bool,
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
            "SELECT id,name,price,purchase_entry IS NOT NULL,description,category,priority,
                primary_goal,desired_date,archived,completed_at,is_public,public_photo FROM goals
             WHERE server=?1 ORDER BY archived,purchase_entry IS NOT NULL,primary_goal DESC,priority DESC,created,id",
        )?;
        let rows = query.query_map([server], |row| {
            Ok(Goal {
                id: row.get(0)?,
                name: row.get(1)?,
                price: row.get(2)?,
                completed: row.get(3)?,
                description: row.get(4)?,
                category: row.get(5)?,
                priority: row.get(6)?,
                main: row.get(7)?,
                desired_date: row.get(8)?,
                archived: row.get(9)?,
                completed_at: row.get(10)?,
                is_public: row.get(11)?,
                public_photo: row.get(12)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_goal_visibility(
        &self,
        server: &str,
        id: &str,
        public: bool,
        photo: bool,
    ) -> Result<()> {
        let affected = self.db.execute(
            "UPDATE goals SET is_public=?1,public_photo=?2 WHERE server=?3 AND id=?4 AND
             (?2=0 OR EXISTS(SELECT 1 FROM local_images WHERE server=?3 AND card=?4 AND entity='goal'))",
            params![public, public && photo, server, id],
        )?;
        if affected != 1 {
            return Err(Error::InvalidEntry);
        }
        Ok(())
    }

    pub fn create_goal_with_details(
        &mut self,
        server: &str,
        details: &GoalDetails<'_>,
    ) -> Result<String> {
        details.validate()?;
        if server.is_empty() {
            return Err(Error::InvalidEntry);
        }
        let id = Uuid::new_v4().to_string();
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO goals(id,server,name,price) VALUES (?1,?2,?3,?4)",
            params![id, server, details.name.trim(), details.price],
        )?;
        write_details(&tx, server, &id, details)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn update_goal(&mut self, server: &str, id: &str, details: &GoalDetails<'_>) -> Result<()> {
        details.validate()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        write_details(&tx, server, id, details)?;
        tx.commit()?;
        Ok(())
    }

    pub fn archive_goal(&self, server: &str, goal: &str, archived: bool) -> Result<()> {
        let count = self.db.execute(
            "UPDATE goals SET archived=?1,primary_goal=0 WHERE server=?2 AND id=?3",
            params![archived, server, goal],
        )?;
        if count != 1 {
            return Err(Error::InvalidEntry);
        }
        Ok(())
    }

    pub fn link_goal_expense(&mut self, server: &str, goal: &str, entry: Uuid) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let entry = entry.to_string();
        let date: i64 = tx
            .query_row(
                "SELECT e.date FROM entries e WHERE e.id=?1 AND e.server=?2 AND e.kind=3
             AND e.voided=0 AND NOT EXISTS(SELECT 1 FROM trade_costs WHERE entry=e.id)
             AND NOT EXISTS(SELECT 1 FROM goals WHERE purchase_entry=e.id)",
                params![entry, server],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::InvalidEntry)?;
        let count = tx.execute(
            "UPDATE goals SET purchase_entry=?1,completed_at=?2,primary_goal=0
             WHERE server=?3 AND id=?4 AND purchase_entry IS NULL AND archived=0",
            params![entry, date, server, goal],
        )?;
        if count != 1 {
            return Err(Error::InvalidEntry);
        }
        tx.commit()?;
        Ok(())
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
                "SELECT name FROM goals WHERE id=?1 AND server=?2 AND purchase_entry IS NULL AND archived=0",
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
            "UPDATE goals SET purchase_entry=?1,completed_at=?3,primary_goal=0 WHERE id=?2",
            params![id.to_string(), goal, date],
        )?;
        tx.commit()?;
        Ok(())
    }
}

pub struct GoalDetails<'a> {
    pub name: &'a str,
    pub price: i64,
    pub description: &'a str,
    pub category: &'a str,
    pub priority: u8,
    pub main: bool,
    pub desired_date: Option<&'a str>,
}

impl GoalDetails<'_> {
    fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty()
            || self.price <= 0
            || self.priority > 2
            || self.desired_date.is_some_and(|date| !valid_date(date))
        {
            return Err(Error::InvalidEntry);
        }
        Ok(())
    }
}

fn write_details(
    tx: &rusqlite::Transaction<'_>,
    server: &str,
    id: &str,
    details: &GoalDetails<'_>,
) -> Result<()> {
    if details.main {
        tx.execute(
            "UPDATE goals SET primary_goal=0 WHERE server=?1 AND id<>?2 AND primary_goal=1",
            params![server, id],
        )?;
    }
    let affected = tx.execute(
        "UPDATE goals SET name=?1,price=?2,description=?3,category=?4,priority=?5,
             primary_goal=CASE WHEN purchase_entry IS NULL AND archived=0 THEN ?6 ELSE 0 END,
             desired_date=?7 WHERE server=?8 AND id=?9",
        params![
            details.name.trim(),
            details.price,
            details.description,
            details.category,
            details.priority,
            details.main,
            details.desired_date,
            server,
            id
        ],
    )?;
    if affected != 1 {
        return Err(Error::InvalidEntry);
    }
    Ok(())
}

fn valid_date(value: &str) -> bool {
    if value.len() != 10 || !value.is_ascii() || &value[4..5] != "-" || &value[7..8] != "-" {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        value[..4].parse::<u16>(),
        value[5..7].parse::<u8>(),
        value[8..].parse::<u8>(),
    ) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return false,
    };
    year > 0 && (1..=days).contains(&day)
}

pub fn goal_forecast(price: i64, available: i128, days: &[crate::Day]) -> Option<u128> {
    let gap = i128::from(price).saturating_sub(available);
    if gap <= 0 {
        return Some(0);
    }
    if days.len() < 7 || days.iter().filter(|day| day.net() != 0).count() < 3 {
        return None;
    }
    let gained: i128 = days.iter().map(|day| day.net()).sum();
    if gained <= 0 {
        return None;
    }
    let numerator = gap.unsigned_abs().checked_mul(days.len() as u128)?;
    Some(numerator.div_ceil(gained as u128))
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
