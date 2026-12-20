use crate::{Entry, Error, Kind, Ledger, Result};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

const DAY_SECONDS: i64 = 86_400;

#[derive(serde::Serialize)]
pub struct RentalAsset {
    pub id: String,
    pub title: String,
    pub category: String,
    pub value: i64,
}

#[derive(serde::Serialize)]
pub struct Rental {
    pub id: String,
    pub renter: String,
    pub static_id: String,
    pub rate: i64,
    pub period_days: i64,
    pub started: i64,
    pub due: i64,
    pub ended: Option<i64>,
    pub paid: i128,
    pub costs: i128,
}

impl Rental {
    pub fn expected(&self) -> i128 {
        let duration = i128::from(self.ended.map_or(self.due, |ended| self.due.min(ended)))
            - i128::from(self.started);
        let period = i128::from(self.period_days) * i128::from(DAY_SECONDS);
        ((duration + period - 1) / period).max(1) * i128::from(self.rate)
    }
}

#[derive(serde::Serialize)]
pub struct RentalPayment {
    pub date: i64,
    pub amount: i64,
    pub expense: bool,
    pub account: String,
    pub note: String,
}

pub struct RentalTerms<'a> {
    pub renter: &'a str,
    pub static_id: &'a str,
    pub rate: i64,
    pub period_days: i64,
    pub started: i64,
    pub duration_days: i64,
}

impl Ledger {
    pub fn add_rental_asset(
        &self,
        server: &str,
        title: &str,
        category: &str,
        value: i64,
    ) -> Result<String> {
        let title = title.trim();
        let category = category.trim();
        if server.trim().is_empty()
            || title.is_empty()
            || title.chars().count() > 128
            || category.chars().count() > 80
            || value < 0
        {
            return Err(Error::InvalidEntry);
        }
        let id = Uuid::new_v4().to_string();
        self.db.execute(
            "INSERT INTO rental_assets(id,server,title,category,value) VALUES(?1,?2,?3,?4,?5)",
            params![id, server, title, category, value],
        )?;
        Ok(id)
    }

    pub fn rental_assets(&self, server: &str) -> Result<Vec<RentalAsset>> {
        let mut query = self.db.prepare(
            "SELECT id,title,category,value FROM rental_assets WHERE server=?1 ORDER BY title,id",
        )?;
        let rows = query.query_map([server], |row| {
            Ok(RentalAsset {
                id: row.get(0)?,
                title: row.get(1)?,
                category: row.get(2)?,
                value: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn edit_rental_asset(&self,server:&str,id:&str,title:&str,category:&str,value:i64)->Result<()> {
        let title=title.trim();let category=category.trim();
        if title.is_empty()||title.chars().count()>128||category.chars().count()>80||value<0{return Err(Error::InvalidEntry);}
        if self.db.execute("UPDATE rental_assets SET title=?1,category=?2,value=?3 WHERE server=?4 AND id=?5",params![title,category,value,server,id])?!=1{return Err(Error::InvalidEntry);}
        Ok(())
    }

    pub fn start_rental(
        &self,
        server: &str,
        asset: &str,
        terms: &RentalTerms<'_>,
    ) -> Result<String> {
        let renter = terms.renter.trim();
        let static_id = terms.static_id.trim();
        if renter.is_empty()
            || renter.chars().count() > 128
            || static_id.chars().count() > 64
            || terms.rate <= 0
            || !(1..=3650).contains(&terms.period_days)
            || terms.started < 0
        {
            return Err(Error::InvalidEntry);
        }
        let due = rental_due(terms.started, terms.duration_days)?;
        let id = Uuid::new_v4().to_string();
        let added = self.db.execute(
            "INSERT INTO rentals(id,asset,renter,static_id,rate,period_days,started,due)
             SELECT ?1,a.id,?4,?5,?6,?7,?8,?9 FROM rental_assets a
             WHERE a.server=?2 AND a.id=?3 AND NOT EXISTS (
               SELECT 1 FROM rentals WHERE asset=a.id AND (ended IS NULL OR ended>?8))",
            params![
                id,
                server,
                asset,
                renter,
                static_id,
                terms.rate,
                terms.period_days,
                terms.started,
                due
            ],
        )?;
        if added != 1 {
            return Err(Error::InvalidEntry);
        }
        Ok(id)
    }

    pub fn extend_rental(
        &self,
        server: &str,
        id: &str,
        expected_due: i64,
        days: i64,
    ) -> Result<()> {
        let due = rental_due(expected_due, days)?;
        let changed = self.db.execute(
            "UPDATE rentals SET due=?4 WHERE id=?1 AND ended IS NULL AND due=?3
             AND asset IN (SELECT id FROM rental_assets WHERE server=?2)",
            params![id, server, expected_due, due],
        )?;
        if changed != 1 {
            return Err(Error::StaleEntry);
        }
        Ok(())
    }

    pub fn end_rental(&self, server: &str, id: &str, date: i64) -> Result<()> {
        let changed = self.db.execute(
            "UPDATE rentals SET ended=?3 WHERE id=?1 AND ended IS NULL AND started<=?3
             AND asset IN (SELECT id FROM rental_assets WHERE server=?2)",
            params![id, server, date],
        )?;
        if changed != 1 {
            return Err(Error::StaleEntry);
        }
        Ok(())
    }

    pub fn post_rental_entry(&mut self, rental: &str, entry: &Entry<'_>) -> Result<bool> {
        if !matches!(entry.kind, Kind::Income | Kind::Expense) {
            return Err(Error::InvalidEntry);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM rentals r JOIN rental_assets a ON a.id=r.asset
             WHERE r.id=?1 AND a.server=?2 AND r.started<=?3)",
            params![rental, entry.server, entry.date],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(Error::InvalidEntry);
        }
        let linked: Option<String> = tx
            .query_row(
                "SELECT rental FROM rental_entries WHERE entry=?1",
                [entry.id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        if linked.as_deref().is_some_and(|other| other != rental) {
            return Err(Error::DuplicateId);
        }
        let posted = Self::post_in_transaction(&tx, entry)?;
        if posted {
            tx.execute(
                "INSERT INTO rental_entries(entry,rental) VALUES(?1,?2)",
                params![entry.id.to_string(), rental],
            )?;
        } else if linked.is_none() {
            return Err(Error::DuplicateId);
        }
        tx.commit()?;
        Ok(posted)
    }

    pub fn rental_payments(&self, server: &str, rental: &str) -> Result<Vec<RentalPayment>> {
        let mut query = self.db.prepare(
            "SELECT e.date,e.amount,e.kind,COALESCE(a.name,''),e.comment
             FROM rental_entries x JOIN entries e ON e.id=x.entry
             LEFT JOIN accounts a ON a.id=COALESCE(e.debit,e.credit)
             WHERE x.rental=?1 AND e.server=?2 AND e.voided=0 ORDER BY e.date DESC,e.id",
        )?;
        let rows = query.query_map((rental, server), |row| {
            Ok(RentalPayment {
                date: row.get(0)?,
                amount: row.get(1)?,
                expense: row.get::<_, i64>(2)? == Kind::Expense as i64,
                account: row.get(3)?,
                note: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn rentals(&self, server: &str, asset: &str) -> Result<Vec<Rental>> {
        let mut query = self.db.prepare(
            "SELECT r.id,r.renter,r.static_id,r.rate,r.period_days,r.started,r.due,r.ended
             FROM rentals r JOIN rental_assets a ON a.id=r.asset
             WHERE a.server=?1 AND a.id=?2 ORDER BY r.started DESC,r.id",
        )?;
        let mut rows = query.query((server, asset))?;
        let mut totals = self.db.prepare(
            "SELECT e.kind,e.amount FROM rental_entries x JOIN entries e ON e.id=x.entry
             WHERE x.rental=?1 AND e.voided=0",
        )?;
        let mut rentals = Vec::new();
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let mut paid = 0_i128;
            let mut costs = 0_i128;
            let mut entries = totals.query([&id])?;
            while let Some(entry) = entries.next()? {
                let amount = i128::from(entry.get::<_, i64>(1)?);
                if entry.get::<_, i64>(0)? == Kind::Income as i64 {
                    paid += amount;
                } else {
                    costs += amount;
                }
            }
            rentals.push(Rental {
                id,
                renter: row.get(1)?,
                static_id: row.get(2)?,
                rate: row.get(3)?,
                period_days: row.get(4)?,
                started: row.get(5)?,
                due: row.get(6)?,
                ended: row.get(7)?,
                paid,
                costs,
            });
        }
        Ok(rentals)
    }
}

fn rental_due(start: i64, days: i64) -> Result<i64> {
    if !(1..=3650).contains(&days) {
        return Err(Error::InvalidEntry);
    }
    start.checked_add(days * DAY_SECONDS).ok_or(Error::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rent_expected_only_until_payment_and_retries_are_idempotent() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let account = ledger.create_account("A", "Cash", true)?;
        let asset = ledger.add_rental_asset("A", "Vehicle", "Test", 45000)?;
        let terms = RentalTerms {
            renter: "Test user",
            static_id: "001",
            rate: 350,
            period_days: 2,
            started: 100,
            duration_days: 3,
        };
        let id = ledger.start_rental("A", &asset, &terms)?;
        assert!(ledger.start_rental("B", &asset, &terms).is_err());
        assert!(ledger.start_rental("A", &asset, &terms).is_err());
        assert_eq!(ledger.rentals("A", &asset)?[0].expected(), 700);
        assert_eq!(ledger.balance("A", &account)?, 0);
        let payment = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Income,
            amount: 350,
            debit: None,
            credit: Some(&account),
            date: 200,
            category: "Аренда",
            comment: "Test",
        };
        assert!(ledger.post_rental_entry(&id, &payment)?);
        assert!(!ledger.post_rental_entry(&id, &payment)?);
        assert_eq!(ledger.rental_payments("A", &id)?.len(), 1);
        let old_due = ledger.rentals("A", &asset)?[0].due;
        ledger.extend_rental("A", &id, old_due, 2)?;
        assert!(ledger.extend_rental("A", &id, old_due, 2).is_err());
        assert_eq!(ledger.rentals("A", &asset)?[0].expected(), 1050);
        ledger.end_rental("A", &id, 300)?;
        let closed = &ledger.rentals("A", &asset)?[0];
        assert_eq!(
            (closed.paid, closed.expected(), closed.ended),
            (350, 350, Some(300))
        );
        assert!(ledger.rentals("B", &asset)?.is_empty());
        assert!(ledger.edit_rental_asset("B",&asset,"Other","House",1).is_err());
        ledger.edit_rental_asset("A",&asset,"Vehicle 2","ТС",55_000)?;
        let edited=&ledger.rental_assets("A")?[0];
        assert_eq!((edited.title.as_str(),edited.value),("Vehicle 2",55_000));
        assert_eq!(ledger.rentals("A",&asset)?.len(),1);
        assert_eq!(ledger.balance("A", &account)?, 350);
        Ok(())
    }
}
