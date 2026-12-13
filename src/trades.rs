use rusqlite::{params, OptionalExtension, TransactionBehavior};

use crate::{trade_profit, Entry, Error, Kind, Ledger, Result};

#[derive(serde::Serialize)]
pub struct Trade {
    pub id: String,
    pub title: String,
    pub purchase: i64,
    pub expenses: i64,
    pub sale: Option<i64>,
    pub profit: Option<i64>,
    pub removed: bool,
    pub version: i64,
    pub bought_at: i64,
    pub sold_at: Option<i64>,
    pub purchase_account: Option<String>,
    pub sale_account: Option<String>,
    pub details: TradeDetails,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TradeDetails {
    pub category: String,
    pub note: String,
    pub seller: String,
    pub seller_static: String,
    pub buyer: String,
    pub buyer_static: String,
}

impl TradeDetails {
    pub(crate) fn encoded(&self) -> Result<String> {
        if [
            &self.category,
            &self.seller,
            &self.buyer,
            &self.seller_static,
            &self.buyer_static,
        ]
        .iter()
        .any(|value| value.chars().count() > 128)
            || self.note.chars().count() > 2048
        {
            return Err(Error::InvalidEntry);
        }
        serde_json::to_string(self).map_err(|_| Error::InvalidEntry)
    }
}

impl Ledger {
    pub fn purchase_item(&mut self, entry: Entry<'_>) -> Result<()> {
        self.purchase_item_with_details(entry, &TradeDetails::default())
    }

    pub fn purchase_item_with_details(
        &mut self,
        mut entry: Entry<'_>,
        details: &TradeDetails,
    ) -> Result<()> {
        if entry.comment.trim().is_empty() {
            return Err(Error::InvalidEntry);
        }
        entry.kind = Kind::InventoryPurchase;
        let details = details.encoded()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if Self::post_in_transaction(&tx, &entry)? {
            let id = entry.id.to_string();
            tx.execute(
                "INSERT INTO trades(id,server,title,purchase,details) VALUES (?1,?2,?3,?1,?4)",
                params![id, entry.server, entry.comment, details],
            )?;
        } else {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM trades WHERE id=?1)",
                [entry.id.to_string()],
                |row| row.get(0),
            )?;
            if !exists {
                return Err(Error::DuplicateId);
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn sell_item(&mut self, trade: &str, mut entry: Entry<'_>) -> Result<()> {
        entry.kind = Kind::InventorySale;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let sale: Option<String> = tx
            .query_row(
                "SELECT t.sale FROM trades t JOIN entries p ON p.id=t.purchase
                 WHERE t.id=?1 AND t.server=?2 AND t.removed=0 AND p.date<=?3",
                params![trade, entry.server, entry.date],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::InvalidEntry)?;
        let id = entry.id.to_string();
        if sale.as_ref().is_some_and(|sale| sale != &id) {
            return Err(Error::InvalidEntry);
        }
        if Self::post_in_transaction(&tx, &entry)? {
            tx.execute(
                "UPDATE trades SET sale=?1,version=version+1 WHERE id=?2",
                params![id, trade],
            )?;
        } else if sale.as_ref() != Some(&id) {
            return Err(Error::DuplicateId);
        }
        tx.commit()?;
        Ok(())
    }

    pub fn add_trade_expense(&mut self, trade: &str, mut entry: Entry<'_>) -> Result<()> {
        entry.kind = Kind::Expense;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let purchase: i64 = tx
            .query_row(
                "SELECT e.amount FROM trades t JOIN entries e ON e.id=t.purchase
             WHERE t.id=?1 AND t.server=?2 AND t.removed=0",
                params![trade, entry.server],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::InvalidEntry)?;
        let id = entry.id.to_string();
        let linked: Option<String> = tx
            .query_row(
                "SELECT trade FROM trade_costs WHERE entry=?1",
                [&id],
                |row| row.get(0),
            )
            .optional()?;
        if linked.as_deref().is_some_and(|linked| linked != trade) {
            return Err(Error::DuplicateId);
        }
        Self::post_in_transaction(&tx, &entry)?;
        if linked.is_none() {
            let costs: i64 = tx.query_row(
                "SELECT COALESCE(SUM(e.amount),0) FROM trade_costs c
                 JOIN entries e ON e.id=c.entry WHERE c.trade=?1",
                [trade],
                |row| row.get(0),
            )?;
            purchase
                .checked_add(costs)
                .and_then(|cost| cost.checked_add(entry.amount))
                .ok_or(Error::Overflow)?;
            tx.execute(
                "INSERT INTO trade_costs(trade,entry) VALUES (?1,?2)",
                params![trade, id],
            )?;
        }
        if linked.is_none() {
            tx.execute("UPDATE trades SET version=version+1 WHERE id=?1", [trade])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn trades(&self, server: &str) -> Result<Vec<Trade>> {
        let mut query = self.db.prepare(
            "SELECT t.id,t.title,p.amount,s.amount,
             (SELECT COALESCE(SUM(e.amount),0) FROM trade_costs c
              JOIN entries e ON e.id=c.entry WHERE c.trade=t.id)
               ,t.removed,t.version,p.date,s.date,d.name,c.name,t.details
             FROM trades t JOIN entries p ON p.id=t.purchase
             LEFT JOIN entries s ON s.id=t.sale
             LEFT JOIN accounts d ON d.id=p.debit
             LEFT JOIN accounts c ON c.id=s.credit
             WHERE t.server=?1 ORDER BY p.date DESC,p.rowid DESC",
        )?;
        let rows = query.query_map([server], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, Option<i64>>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, bool>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, Option<i64>>(8)?,
                row.get::<_, Option<String>>(9)?,
                row.get::<_, Option<String>>(10)?,
                row.get::<_, String>(11)?,
            ))
        })?;
        rows.map(|row| {
            let (
                id,
                title,
                purchase,
                sale,
                expenses,
                removed,
                version,
                bought_at,
                sold_at,
                purchase_account,
                sale_account,
                details,
            ) = row?;
            let profit = sale
                .map(|price| trade_profit(purchase, price, expenses))
                .transpose()?;
            Ok(Trade {
                id,
                title,
                purchase,
                expenses,
                sale,
                profit,
                removed,
                version,
                bought_at,
                sold_at,
                purchase_account,
                sale_account,
                details: serde_json::from_str(&details).map_err(|_| Error::InvalidEntry)?,
            })
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn trade_journal_and_realized_profit() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let cash = ledger.create_account("A", "Наличные", true)?;
        let opening = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Opening,
            amount: 5_000_000,
            debit: None,
            credit: Some(&cash),
            date: 0,
            category: "",
            comment: "",
        };
        ledger.post(&opening)?;
        let trade = Uuid::new_v4();
        ledger.purchase_item(Entry {
            id: trade,
            amount: 1_500_000,
            debit: Some(&cash),
            credit: None,
            date: 1,
            comment: "Товар",
            ..opening
        })?;
        let expense = Uuid::new_v4();
        ledger.add_trade_expense(
            &trade.to_string(),
            Entry {
                id: expense,
                amount: 25_000,
                debit: Some(&cash),
                credit: None,
                date: 2,
                ..opening
            },
        )?;
        let sale = Uuid::new_v4();
        for _ in 0..2 {
            ledger.sell_item(
                &trade.to_string(),
                Entry {
                    id: sale,
                    amount: 1_850_000,
                    date: 3,
                    ..opening
                },
            )?;
        }
        assert_eq!(ledger.balance("A", &cash)?, 5_325_000);
        assert_eq!(ledger.trades("A")?[0].profit, Some(325_000));
        Ok(())
    }
}
