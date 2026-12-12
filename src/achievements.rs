use crate::{FarmState, Ledger, Result};

pub struct Achievement {
    pub name: String,
    pub category: &'static str,
    pub progress: i128,
    pub target: i128,
}

impl Achievement {
    pub fn completed(&self) -> bool {
        self.progress >= self.target
    }
}

impl Ledger {
    pub fn achievements(&self, server: &str, now: i64) -> Result<Vec<Achievement>> {
        let capital = self
            .accounts(server)?
            .iter()
            .map(|row| i128::from(row.balance))
            .sum();
        let sessions = self.farm_sessions(server, now)?;
        let finished = sessions
            .iter()
            .filter(|row| row.state == FarmState::Finished);
        let count = finished.clone().count() as i128;
        let seconds: i128 = finished
            .clone()
            .map(|row| i128::from(row.active_seconds))
            .sum();
        let farm_profit = finished.map(|row| i128::from(row.net)).sum();
        let trades: Vec<_> = self
            .trades(server)?
            .into_iter()
            .filter(|trade| !trade.removed)
            .collect();
        let mut sold = trades.iter().filter(|row| row.sale.is_some()).count() as i128;
        let mut trade_profit: i128 = trades
            .iter()
            .filter_map(|row| row.profit)
            .map(i128::from)
            .sum();
        let mut profitable = trades
            .iter()
            .filter(|row| row.profit.is_some_and(|profit| profit > 0))
            .count() as i128;
        let mut query = self.db.prepare(
            "SELECT amount,comment FROM entries WHERE server=?1 AND kind=5 AND voided=0 AND category=?2",
        )?;
        let mut rows = query.query((server, crate::inventory::LOT_SALE))?;
        while let Some(row) = rows.next()? {
            let profit = i128::from(row.get::<_, i64>(0)?)
                - i128::from(crate::inventory::realized_cost(&row.get::<_, String>(1)?)?);
            sold += 1;
            profitable += i128::from(profit > 0);
            trade_profit += profit;
        }
        let goals = self.goals(server)?;
        let achieved = goals.iter().filter(|row| row.completed).count() as i128;
        let expensive = goals
            .iter()
            .filter(|row| row.completed && row.price > 10_000_000)
            .count() as i128;
        let mut result = Vec::new();
        let mut add = |category, name, progress, target| {
            result.push(Achievement {
                name,
                category,
                progress,
                target,
            })
        };
        for million in [1, 5, 10, 25, 50, 100] {
            add(
                "Капитал",
                format!("Капитал {million} млн"),
                capital,
                million * 1_000_000,
            );
        }
        add("Фарм", "Первая завершённая сессия".into(), count, 1);
        for hours in [10, 50, 100, 500] {
            add(
                "Фарм",
                format!("{hours} часов активного фарма"),
                seconds,
                hours * 3600,
            );
        }
        add("Фарм", "Миллион фармом".into(), farm_profit, 1_000_000);
        add("Перекуп", "Первая прибыльная сделка".into(), profitable, 1);
        for deals in [10, 50, 100] {
            add(
                "Перекуп",
                format!("{deals} завершённых сделок"),
                sold,
                deals,
            );
        }
        for million in [1, 10] {
            add(
                "Перекуп",
                format!("{million} млн чистой прибыли"),
                trade_profit,
                million * 1_000_000,
            );
        }
        for goals in [1, 5, 10] {
            add("Цели", format!("Куплено целей: {goals}"), achieved, goals);
        }
        add("Цели", "Цель дороже 10 млн".into(), expensive, 1);
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, Kind};
    use uuid::Uuid;

    #[test]
    fn correcting_a_financial_record_recalculates_an_achievement() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let cash = ledger.create_account("QA", "Наличные", true)?;
        let entry = Entry {
            id: Uuid::new_v4(),
            server: "QA",
            kind: Kind::Opening,
            amount: 1_000_000,
            debit: None,
            credit: Some(&cash),
            date: 0,
            category: "",
            comment: "",
        };
        ledger.post(&entry)?;
        assert!(ledger.achievements("QA", 1)?[0].completed());
        ledger.revise_entry("QA", entry.id, 1, Some((999_999, "", "")))?;
        assert!(!ledger.achievements("QA", 1)?[0].completed());
        Ok(())
    }
}
