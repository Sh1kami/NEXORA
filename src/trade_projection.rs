use crate::{Ledger, Result};

pub(crate) struct Realization {
    pub date: i64,
    pub revenue: i128,
    pub commission: i128,
    pub cost: i128,
}

impl Realization {
    pub(crate) fn profit(&self) -> i128 {
        self.revenue - self.commission - self.cost
    }
}

#[derive(Default, serde::Serialize)]
pub struct TradeProjection {
    pub in_stock: i128,
    pub revenue: i128,
    pub commission: i128,
    pub profit: i128,
    pub losses: i128,
    pub sales: u64,
    pub profitable: u64,
}

impl Ledger {
    pub(crate) fn trade_realizations(
        &self,
        server: &str,
        from: i64,
        to: i64,
    ) -> Result<Vec<Realization>> {
        let mut query = self.db.prepare(
            "SELECT s.date,s.amount,s.category,s.comment,t.id,p.amount
             FROM entries s LEFT JOIN trades t ON t.sale=s.id AND t.removed=0
             LEFT JOIN entries p ON p.id=t.purchase
             WHERE s.server=?1 AND s.kind=5 AND s.voided=0 AND s.date>=?2 AND s.date<?3
               AND (t.id IS NOT NULL OR s.category=?4) ORDER BY s.date,s.id",
        )?;
        let mut expenses = self.db.prepare(
            "SELECT e.amount FROM trade_costs c JOIN entries e ON e.id=c.entry
             WHERE c.trade=?1 AND e.voided=0",
        )?;
        let mut rows = query.query((server, from, to, crate::inventory::LOT_SALE))?;
        let mut output = Vec::new();
        while let Some(row) = rows.next()? {
            let (revenue, commission, cost) = if let Some(id) = row.get::<_, Option<String>>(4)? {
                let mut cost = i128::from(row.get::<_, i64>(5)?);
                let mut linked = expenses.query([id])?;
                while let Some(item) = linked.next()? {
                    cost += i128::from(item.get::<_, i64>(0)?);
                }
                (i128::from(row.get::<_, i64>(1)?), 0, cost)
            } else {
                crate::inventory::stock_sale_costs(&row.get::<_, String>(3)?)?
            };
            output.push(Realization {
                date: row.get(0)?,
                revenue,
                commission,
                cost,
            });
        }
        Ok(output)
    }

    pub fn trade_projection(&self, server: &str) -> Result<TradeProjection> {
        let mut projection = TradeProjection::default();
        for sale in self.trade_realizations(server, i64::MIN, i64::MAX)? {
            projection.revenue += sale.revenue;
            projection.commission += sale.commission;
            projection.sales += 1;
            let profit = sale.profit();
            projection.profitable += u64::from(profit > 0);
            projection.profit += profit;
            projection.losses -= profit.min(0);
        }
        for trade in self
            .trades(server)?
            .into_iter()
            .filter(|trade| !trade.removed && trade.sale.is_none())
        {
            projection.in_stock += i128::from(trade.purchase) + i128::from(trade.expenses);
        }
        for product in self.stock_products(server)? {
            projection.in_stock += i128::from(product.cost);
        }
        Ok(projection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, Kind, StockOperation};
    use uuid::Uuid;

    #[test]
    fn combines_legacy_and_partial_fifo_sales_once() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let account = ledger.create_account("QA", "Банк", true)?;
        let trade = Uuid::new_v4();
        ledger.purchase_item(Entry {
            id: trade,
            server: "QA",
            kind: Kind::InventoryPurchase,
            amount: 700,
            debit: Some(&account),
            credit: None,
            date: 10,
            category: "",
            comment: "Предмет",
        })?;
        let mut stock = StockOperation {
            id: Uuid::new_v4(),
            server: "QA",
            product: Uuid::new_v4(),
            account: &account,
            units: 4,
            date: 20,
        };
        ledger.purchase_stock(&stock, "Диски", 400_000)?;
        assert_eq!(ledger.trade_projection("QA")?.in_stock, 400_700);
        ledger.sell_item(
            &trade.to_string(),
            Entry {
                id: Uuid::new_v4(),
                server: "QA",
                kind: Kind::InventorySale,
                amount: 300,
                debit: None,
                credit: Some(&account),
                date: 30,
                category: "",
                comment: "",
            },
        )?;
        stock.id = Uuid::new_v4();
        stock.units = 2;
        stock.date = 40;
        ledger.sell_stock(&stock, 110_000, 250, 200_000, "")?;
        let report = ledger.trade_projection("QA")?;
        assert_eq!(
            (report.in_stock, report.revenue, report.commission),
            (200_000, 220_300, 5_500)
        );
        assert_eq!(
            (
                report.profit,
                report.losses,
                report.sales,
                report.profitable
            ),
            (14_100, 400, 2, 1)
        );
        Ok(())
    }
}
