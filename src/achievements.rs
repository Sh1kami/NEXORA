use crate::{FarmState, Ledger, Result};

#[derive(serde::Serialize)]
pub struct Achievement {
    pub id: String,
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
    /// Balance captures while GTA is running only change capital; avoid
    /// scanning complete farm/trade/goal histories on each HUD sample.
    pub fn capital_achievements(&self, server: &str) -> Result<Vec<Achievement>> {
        let capital:i128=self.accounts(server)?.iter().map(|row|i128::from(row.balance)).sum();
        Ok([1,5,10,25,50,100].into_iter().map(|million|Achievement{
            id:format!("capital-{million}"),
            name:format!("Капитал {million} млн"),
            category:"Капитал",
            progress:capital,
            target:i128::from(million)*1_000_000,
        }).collect())
    }

    pub fn achievements(&self, server: &str, now: i64) -> Result<Vec<Achievement>> {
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
        let trades = self.trade_projection(server)?;
        let sold = i128::from(trades.sales);
        let profitable = i128::from(trades.profitable);
        let trade_profit = trades.profit;
        let goals = self.goals(server)?;
        let achieved = goals.iter().filter(|row| row.completed).count() as i128;
        let expensive = goals
            .iter()
            .filter(|row| row.completed && row.price > 10_000_000)
            .count() as i128;
        let mut result = self.capital_achievements(server)?;
        let mut add = |id, category, name, progress, target| {
            result.push(Achievement {
                id,
                name,
                category,
                progress,
                target,
            })
        };
        add("farm-session-1".into(), "Фарм", "Первая завершённая сессия".into(), count, 1);
        for hours in [10, 50, 100, 500] {
            add(
                format!("farm-hours-{hours}"),
                "Фарм",
                format!("{hours} часов активного фарма"),
                seconds,
                hours * 3600,
            );
        }
        add("farm-profit-1".into(), "Фарм", "Миллион фармом".into(), farm_profit, 1_000_000);
        add("trade-profitable-1".into(), "Перекуп", "Первая прибыльная сделка".into(), profitable, 1);
        for deals in [10, 50, 100] {
            add(
                format!("trade-count-{deals}"),
                "Перекуп",
                format!("{deals} завершённых сделок"),
                sold,
                deals,
            );
        }
        for million in [1, 10] {
            add(
                format!("trade-profit-{million}"),
                "Перекуп",
                format!("{million} млн чистой прибыли"),
                trade_profit,
                million * 1_000_000,
            );
        }
        for goals in [1, 5, 10] {
            add(format!("goal-count-{goals}"), "Цели", format!("Куплено целей: {goals}"), achieved, goals);
        }
        add("goal-expensive-1".into(), "Цели", "Цель дороже 10 млн".into(), expensive, 1);
        Ok(result)
    }

    /// Only a verified local operation can cross a threshold. Record previous
    /// completions silently, including restored/imported history; never award
    /// a second notification if a correction later drops and re-crosses it.
    /// The durable keys are local to this ledger/server, not a cloud event.
    pub fn record_achievement_unlocks(
        &mut self, server: &str, before: &[Achievement], after: Vec<Achievement>,
    ) -> Result<Vec<Achievement>> {
        let tx = self.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for item in before.iter().filter(|item| item.completed()) {
            tx.execute("INSERT OR IGNORE INTO local_settings(key,value) VALUES (?1,'1')",
                [format!("achievement_seen/{server}/{}",item.id)])?;
        }
        let mut unlocked=Vec::new();
        for item in after.into_iter().filter(|item|item.completed()){
            // Unknown ids are not a local crossing (e.g. a changed catalog).
            let Some(previous)=before.iter().find(|old|old.id==item.id) else {continue;};
            if previous.completed(){continue;}
            if tx.execute("INSERT OR IGNORE INTO local_settings(key,value) VALUES (?1,'1')",
                [format!("achievement_seen/{server}/{}",item.id)])? == 1 {
                unlocked.push(item);
            }
        }
        tx.commit()?;
        Ok(unlocked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, Kind};
    use uuid::Uuid;

    #[test]
    fn historical_complete_and_other_server_do_not_confuse_new_unlocks() -> Result<()> {
        let mut ledger=Ledger::open(":memory:")?;
        let milestone=|progress|Achievement{id:"capital-1".into(),name:"Капитал".into(),category:"Капитал",progress,target:1_000_000};
        assert!(ledger.record_achievement_unlocks("Phoenix",&[milestone(1_000_000)],vec![milestone(1_000_000)])?.is_empty());
        assert!(ledger.record_achievement_unlocks("Phoenix",&[milestone(999_999)],vec![milestone(1_000_000)])?.is_empty());
        assert_eq!(ledger.record_achievement_unlocks("Chicago",&[milestone(999_999)],vec![milestone(1_000_000)])?.len(),1);
        assert!(ledger.record_achievement_unlocks("Chicago",&[milestone(999_999)],vec![milestone(1_000_000)])?.is_empty());
        // No native notice for an incomplete measurement or uncatalogued id.
        assert!(ledger.record_achievement_unlocks("Dallas",&[milestone(900_000)],vec![milestone(999_999)])?.is_empty());
        assert!(ledger.record_achievement_unlocks("Dallas",&[],vec![milestone(1_000_000)])?.is_empty());
        Ok(())
    }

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
        let before=ledger.achievements("QA",1)?;
        ledger.post(&entry)?;
        let after=ledger.achievements("QA",1)?;
        let unlocked=ledger.record_achievement_unlocks("QA",&before,after)?;
        assert_eq!(unlocked.len(),1);
        assert_eq!(unlocked[0].id,"capital-1");
        assert!(ledger.achievements("QA", 1)?[0].completed());
        ledger.revise_entry("QA", entry.id, 1, Some((999_999, "", "")))?;
        assert!(!ledger.achievements("QA", 1)?[0].completed());
        let before=ledger.achievements("QA",1)?;
        ledger.revise_entry("QA", entry.id, 2, Some((1_000_000, "", "")))?;
        let after=ledger.achievements("QA",1)?;
        assert!(ledger.record_achievement_unlocks("QA",&before,after)?.is_empty());
        let historical=ledger.achievements("QA",1)?;
        let after=ledger.achievements("QA",1)?;
        assert!(ledger.record_achievement_unlocks("QA",&historical,after)?.is_empty());
        Ok(())
    }
}
