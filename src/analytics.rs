use crate::{Error, Ledger, Result};

#[derive(Clone, Copy, Default)]
pub struct Day {
    pub unix_day: i64,
    pub capital: i128,
    pub available: i128,
    pub income: i128,
    pub expense: i128,
    pub interest: i128,
    pub realized_trade: i128,
}

impl Day {
    pub fn net(self) -> i128 {
        self.income - self.expense + self.interest + self.realized_trade
    }
}

impl Ledger {
    pub fn first_entry_day(&self, server: &str) -> Result<Option<i64>> {
        let first: Option<i64> = self.db.query_row(
            "SELECT MIN(date) FROM entries WHERE server=?1 AND voided=0",
            [server],
            |row| row.get(0),
        )?;
        Ok(first.map(|date| date.div_euclid(86_400)))
    }

    pub fn category_totals(
        &self,
        server: &str,
        from: i64,
        to: i64,
    ) -> Result<Vec<(String, i128, i128)>> {
        let mut query = self.db.prepare(
            "SELECT category,kind,amount FROM entries e
             WHERE server=?1 AND date>=?2 AND date<?3 AND voided=0 AND
               (kind=2 OR (kind=3 AND NOT EXISTS (
                 SELECT 1 FROM trade_costs c JOIN trades t ON t.id=c.trade
                 WHERE c.entry=e.id AND t.removed=0)))",
        )?;
        let mut rows = query.query((server, from, to))?;
        let mut categories = std::collections::BTreeMap::<String, (i128, i128)>::new();
        while let Some(row) = rows.next()? {
            let (income, expense) = categories.entry(row.get(0)?).or_default();
            let amount = i128::from(row.get::<_, i64>(2)?);
            if row.get::<_, i64>(1)? == 2 {
                *income += amount;
            } else {
                *expense += amount;
            }
        }
        Ok(categories
            .into_iter()
            .map(|(name, (income, expense))| (name, income, expense))
            .collect())
    }

    pub fn timeline(&self, server: &str, from: i64, to: i64) -> Result<Vec<Day>> {
        if from > to || to.saturating_sub(from) > 36_525 {
            return Err(Error::InvalidEntry);
        }
        let end = to
            .checked_add(1)
            .and_then(|day| day.checked_mul(86_400))
            .ok_or(Error::Overflow)?;
        let mut query = self.db.prepare(
            "SELECT e.date,e.kind,e.amount,e.debit IS NOT NULL,e.credit IS NOT NULL,
                    COALESCE(d.available AND NOT d.archived,0),COALESCE(c.available AND NOT c.archived,0),
                    EXISTS(SELECT 1 FROM trade_costs x JOIN trades t ON t.id=x.trade WHERE x.entry=e.id AND t.removed=0),
                    COALESCE(p.amount,0),t.id,e.category,e.comment
             FROM entries e
             LEFT JOIN accounts d ON d.id=e.debit
             LEFT JOIN accounts c ON c.id=e.credit
             LEFT JOIN trades t ON t.sale=e.id
             LEFT JOIN entries p ON p.id=t.purchase
             WHERE e.server=?1 AND e.voided=0 AND e.date<?2 ORDER BY e.date,e.rowid",
        )?;
        let mut rows = query.query((server, end))?;
        let mut costs = self.db.prepare(
            "SELECT x.amount FROM trade_costs tc JOIN entries x ON x.id=tc.entry
             WHERE tc.trade=?1 AND x.voided=0",
        )?;
        let mut days: Vec<Day> = (from..=to)
            .map(|unix_day| Day {
                unix_day,
                ..Day::default()
            })
            .collect();
        let mut opening_capital = 0_i128;
        let mut opening_available = 0_i128;
        while let Some(row) = rows.next()? {
            let unix_day = row.get::<_, i64>(0)?.div_euclid(86_400);
            let kind: i64 = row.get(1)?;
            let amount = i128::from(row.get::<_, i64>(2)?);
            let capital =
                amount * (row.get::<_, bool>(4)? as i128 - row.get::<_, bool>(3)? as i128);
            let available =
                amount * (row.get::<_, bool>(6)? as i128 - row.get::<_, bool>(5)? as i128);
            if let Some(point) = unix_day
                .checked_sub(from)
                .and_then(|offset| usize::try_from(offset).ok())
                .and_then(|index| days.get_mut(index))
            {
                point.capital += capital;
                point.available += available;
                match kind {
                    2 => point.income += amount,
                    3 if !row.get::<_, bool>(7)? => point.expense += amount,
                    11 => point.expense += amount,
                    9 => point.interest += amount,
                    5 => {
                        let mut cost = i128::from(row.get::<_, i64>(8)?);
                        if let Some(trade) = row.get::<_, Option<String>>(9)? {
                            let mut linked = costs.query([trade])?;
                            while let Some(entry) = linked.next()? {
                                cost += i128::from(entry.get::<_, i64>(0)?);
                            }
                        }
                        if row.get::<_, String>(10)? == crate::inventory::LOT_SALE {
                            cost = i128::from(crate::inventory::realized_cost(
                                &row.get::<_, String>(11)?,
                            )?);
                        }
                        point.realized_trade += amount - cost;
                    }
                    _ => {}
                }
            } else {
                opening_capital += capital;
                opening_available += available;
            }
        }
        for day in &mut days {
            opening_capital += day.capital;
            opening_available += day.available;
            day.capital = opening_capital;
            day.available = opening_available;
        }
        Ok(days)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, Kind};
    use uuid::Uuid;

    #[test]
    fn opening_transfer_and_adjustment_are_not_income() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let cash = ledger.create_account("A", "Наличные", true)?;
        let deposit = ledger.create_account("A", "Вклад", false)?;
        let opening = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Opening,
            amount: 1000,
            debit: None,
            credit: Some(&cash),
            date: 0,
            category: "",
            comment: "",
        };
        ledger.post(&opening)?;
        ledger.post(&Entry {
            id: Uuid::new_v4(),
            kind: Kind::Transfer,
            amount: 200,
            debit: Some(&cash),
            credit: Some(&deposit),
            date: 86_400,
            ..opening
        })?;
        ledger.reconcile("A", &cash, 795, 500, 86_400)?;
        let days = ledger.timeline("A", 1, 2)?;
        assert_eq!(days[0].capital, 995);
        assert_eq!(days[0].available, 795);
        assert_eq!(days[0].net(), 0);
        assert_eq!(days[1].capital, 995);
        Ok(())
    }
}
