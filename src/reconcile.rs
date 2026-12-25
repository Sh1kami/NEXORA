use std::collections::BTreeMap;

use rusqlite::{params, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::{Entry, Error, Kind, Ledger, Result};

#[derive(Clone, Debug)]
pub struct ReportedBalance {
    pub account: String,
    pub expected: i64,
    pub actual: i64,
}

impl ReportedBalance {
    pub fn difference(&self) -> i128 {
        i128::from(self.actual) - i128::from(self.expected)
    }

    pub fn basis_points(&self) -> Option<i128> {
        (self.expected != 0)
            .then(|| self.difference().abs() * 10_000 / i128::from(self.expected).abs())
    }
}

#[derive(Clone, Debug)]
pub enum Allocation {
    Unrecorded {
        account: String,
        delta: i64,
    },
    Adjustment {
        account: String,
        delta: i64,
    },
    Transfer {
        source: String,
        target: String,
        amount: i64,
    },
}

impl Ledger {
    /// Stable routing for new ordinary operations without modifying historical
    /// account identities or their journal. The ledger intentionally permits
    /// a signed per-account balance; only the combined amount is meaningful.
    pub fn unified_posting_account(&self, server: &str) -> Result<String> {
        Self::unified_posting_account_in(&self.db,server)
    }

    pub(crate) fn unified_posting_account_in(db: &rusqlite::Connection, server: &str) -> Result<String> {
        db.query_row(
            "SELECT a.id FROM accounts a WHERE a.server=?1 AND a.archived=0 AND a.available=1
             AND NOT EXISTS(SELECT 1 FROM deposit_terms d WHERE d.account=a.id)
             ORDER BY CASE a.name WHEN 'Банк' THEN 0 WHEN 'Наличные' THEN 1 ELSE 2 END,a.id LIMIT 1",
            [server], |row| row.get(0),
        ).optional()?.ok_or(Error::AccountUnavailable)
    }

    /// Compare the exact available aggregate, then post only its difference.
    /// All component reports are stale-checked inside reconcile_accounts,
    /// including components which receive no posting.
    pub fn reconcile_total(&mut self, server: &str, expected: i128, actual: i128,
        unrecorded: Option<bool>, threshold: u64, date: i64) -> Result<()> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut reported: Vec<ReportedBalance> = {
            let mut stmt = tx.prepare("SELECT id,balance FROM accounts WHERE server=?1 AND archived=0 AND available=1")?;
            let rows = stmt.query_map([server], |row| {
                let balance = row.get(1)?;
                Ok(ReportedBalance{account:row.get(0)?,expected:balance,actual:balance})
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let current: i128 = reported.iter().map(|a| i128::from(a.expected)).sum();
        if current != expected { return Err(Error::StaleEntry); }
        let delta = i64::try_from(actual.checked_sub(expected).ok_or(Error::Overflow)?)
            .map_err(|_|Error::Overflow)?;
        let primary = Self::unified_posting_account_in(&tx,server)?;
        let main = reported.iter_mut().find(|a|a.account==primary).ok_or(Error::AccountUnavailable)?;
        main.actual = main.expected.checked_add(delta).ok_or(Error::Overflow)?;
        let allocation = unrecorded.filter(|_|delta!=0).map(|unrecorded| if unrecorded {
           [Allocation::Unrecorded{account:primary.clone(), delta}]
        } else { [Allocation::Adjustment{account:primary.clone(), delta}] });
        Self::reconcile_in_transaction(&tx,server,&reported,allocation.as_ref().map(|a|a.as_slice()),threshold,date)?;
        tx.commit()?;
        Ok(())
    }

    pub fn last_reconciliation(&self, server: &str) -> Result<Option<i64>> {
        Ok(self.db.query_row(
            "SELECT MAX(date) FROM reconciliations WHERE server=?1",
            [server],
            |row| row.get(0),
        )?)
    }

    pub fn reconcile_accounts(
        &mut self,
        server: &str,
        reported: &[ReportedBalance],
        allocations: Option<&[Allocation]>,
        threshold: u64,
        date: i64,
    ) -> Result<()> {
        if reported.is_empty() {
            return Err(Error::InvalidEntry);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        Self::reconcile_in_transaction(&tx,server,reported,allocations,threshold,date)?;
        tx.commit()?;
        Ok(())
    }

    fn reconcile_in_transaction(tx:&rusqlite::Transaction<'_>, server:&str, reported:&[ReportedBalance],
        allocations:Option<&[Allocation]>, threshold:u64, date:i64) -> Result<()> {
        let mut difference = BTreeMap::<&str, i128>::new();
        for report in reported {
            let expected: i64 = tx
                .query_row(
                    "SELECT balance FROM accounts WHERE id=?1 AND server=?2 AND archived=0",
                    params![report.account, server],
                    |row| row.get(0),
                )
                .optional()?
                .ok_or(Error::AccountUnavailable)?;
            if expected != report.expected {
                return Err(Error::StaleEntry);
            }
            if difference
                .insert(&report.account, report.difference())
                .is_some()
            {
                return Err(Error::InvalidEntry);
            }
        }

        let automatic;
        let allocations = match allocations {
            Some(allocations) => allocations,
            None => {
                let mut adjustments = Vec::new();
                for report in reported {
                    let delta =
                        crate::reconciliation_delta(report.expected, report.actual, threshold)?;
                    if delta != 0 {
                        adjustments.push(Allocation::Adjustment {
                            account: report.account.clone(),
                            delta,
                        });
                    }
                }
                automatic = adjustments;
                &automatic
            }
        };

        let mut drafts = Vec::with_capacity(allocations.len());
        for allocation in allocations {
            let (kind, amount, debit, credit, comment) = match allocation {
                Allocation::Transfer {
                    source,
                    target,
                    amount,
                } => (
                    Kind::Transfer,
                    *amount,
                    Some(source.as_str()),
                    Some(target.as_str()),
                    "Перевод при сверке",
                ),
                Allocation::Unrecorded { account, delta } => {
                    let (kind, debit, credit) = if *delta > 0 {
                        (Kind::Income, None, Some(account.as_str()))
                    } else {
                        (Kind::Expense, Some(account.as_str()), None)
                    };
                    (
                        kind,
                        delta.checked_abs().ok_or(Error::Overflow)?,
                        debit,
                        credit,
                        "Неучтённая операция при сверке",
                    )
                }
                Allocation::Adjustment { account, delta } => (
                    Kind::Adjustment,
                    delta.checked_abs().ok_or(Error::Overflow)?,
                    (*delta < 0).then_some(account.as_str()),
                    (*delta > 0).then_some(account.as_str()),
                    "Корректировка при сверке",
                ),
            };
            if amount <= 0 || debit == credit {
                return Err(Error::InvalidEntry);
            }
            for (account, applied) in [(debit, -i128::from(amount)), (credit, i128::from(amount))] {
                if let Some(account) = account {
                    *difference
                        .get_mut(account)
                        .ok_or(Error::AccountUnavailable)? -= applied;
                }
            }
            drafts.push(Entry {
                id: Uuid::new_v4(),
                server,
                kind,
                amount,
                debit,
                credit,
                date,
                category: "Сверка",
                comment,
            });
        }
        if difference.values().any(|balance| *balance != 0) {
            return Err(Error::ReconciliationRequired);
        }
        let id = Uuid::new_v4().to_string();
        for report in reported {
            let mut reasons: Vec<_> = drafts
                .iter()
                .filter(|entry| {
                    entry.debit == Some(report.account.as_str())
                        || entry.credit == Some(report.account.as_str())
                })
                .map(|entry| entry.comment)
                .collect();
            reasons.sort_unstable();
            reasons.dedup();
            let reason = if reasons.is_empty() {
                "Без расхождений".into()
            } else {
                reasons.join(" · ")
            };
            tx.execute(
                "INSERT INTO reconciliations(id,server,account,expected,actual,difference,date,reason)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![id,server,report.account,report.expected,report.actual,report.difference().to_string(),date,reason],
            )?;
        }
        for entry in drafts {
            Self::post_in_transaction(tx, &entry)?;
        }
        Ok(())
    }
}

pub fn suggested_transfers(reported: &[ReportedBalance]) -> Vec<Allocation> {
    let mut positive: Vec<_> = reported
        .iter()
        .filter(|report| report.difference() > 0)
        .map(|report| (&report.account, report.difference()))
        .collect();
    let mut result = Vec::new();
    for report in reported.iter().filter(|report| report.difference() < 0) {
        let mut remaining = -report.difference();
        for (target, increase) in &mut positive {
            let matched = remaining.min(*increase);
            if matched == 0 {
                continue;
            }
            let Ok(amount) = i64::try_from(matched) else {
                continue;
            };
            remaining -= matched;
            *increase -= matched;
            result.push(Allocation::Transfer {
                source: report.account.clone(),
                target: (*target).clone(),
                amount,
            });
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unified_balance_preserves_accounts_transfers_and_server_scope() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let cash=ledger.create_account("QA","Наличные",true)?;
        let bank=ledger.create_account("QA","Банк",true)?;
        let reserve=ledger.create_account("QA","Резерв",false)?;
        let other=ledger.create_account("OTHER","Банк",true)?;
        fn entry<'a>(kind:Kind,amount:i64,debit:Option<&'a str>,credit:Option<&'a str>)->Entry<'a> { Entry {
            id: Uuid::new_v4(), server:"QA",kind,amount,debit,credit,date:0,category:"",comment:""
        }}
        ledger.post(&entry(Kind::Opening,1000,None,Some(cash.as_str())))?;
        ledger.post(&entry(Kind::Opening,200,None,Some(bank.as_str())))?;
        ledger.post(&entry(Kind::Opening,500,None,Some(reserve.as_str())))?;
        ledger.post(&entry(Kind::Transfer,50,Some(cash.as_str()),Some(bank.as_str())))?;
        let before=ledger.history("QA",20)?;
        assert_eq!(ledger.unified_posting_account("QA")?, bank);
        assert_eq!(ledger.unified_posting_account("OTHER")?, other);
        // Spending 800 when only 250 is on the internal posting account
        // remains valid: the aggregate is 400 and no historical rows change.
        let posted=entry(Kind::Expense,800,Some(bank.as_str()),None);
        assert!(ledger.post(&posted)?);
        assert!(!ledger.post(&posted)?);
        assert_eq!(ledger.balance("QA",&bank)?,-550);
        let aggregate=|l:&Ledger| -> Result<i128> { Ok(l.accounts("QA")?.iter().filter(|a|a.available).map(|a|i128::from(a.balance)).sum()) };
        assert_eq!(aggregate(&ledger)?, 400);
        assert!(matches!(ledger.reconcile_total("QA",1200,500,Some(false),200,5),Err(Error::StaleEntry)));
        assert_eq!(aggregate(&ledger)?,400);
        ledger.reconcile_total("QA",400,450,Some(false),200,6)?;
        assert_eq!(aggregate(&ledger)?,450);
        assert_eq!(ledger.balance("QA",&cash)?,950);
        assert_eq!(ledger.balance("QA",&reserve)?,500);
        assert_eq!(ledger.balance("OTHER",&other)?,0);
        let current=ledger.history("QA",20)?;
        for original in before {
            let preserved=current.iter().find(|r|r.id==original.id).unwrap();
            assert_eq!((preserved.version,preserved.amount,preserved.kind),(original.version,original.amount,original.kind));
            assert_eq!((&preserved.debit_id,&preserved.credit_id),(&original.debit_id,&original.credit_id));
        }
        // A genuinely negative overall balance remains visible rather than
        // silently discarding a spend; existing ledger semantics permit it.
        ledger.post(&entry(Kind::Expense,500,Some(bank.as_str()),None))?;
        assert_eq!(aggregate(&ledger)?,-50);
        Ok(())
    }

    #[test]
    fn records_zero_difference_without_posting_to_the_ledger() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let account = ledger.create_account("QA", "Cash", true)?;
        let check = ReportedBalance {
            account,
            expected: 0,
            actual: 0,
        };
        ledger.reconcile_accounts("QA", &[check], None, 200, 17)?;
        assert_eq!(ledger.last_reconciliation("QA")?, Some(17));
        assert!(ledger.history("QA", 10)?.is_empty());
        Ok(())
    }

    #[test]
    fn parallel_correction_checks_snapshot_and_creates_one_transfer() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let cash = ledger.create_account("QA", "Наличные", true)?;
        let bank = ledger.create_account("QA", "Банк", true)?;
        ledger.post(&Entry {
            id: Uuid::new_v4(),
            server: "QA",
            kind: Kind::Opening,
            amount: 1000,
            debit: None,
            credit: Some(&cash),
            date: 0,
            category: "",
            comment: "",
        })?;
        let report = [
            ReportedBalance {
                account: cash.clone(),
                expected: 1000,
                actual: 200,
            },
            ReportedBalance {
                account: bank.clone(),
                expected: 0,
                actual: 800,
            },
        ];
        assert!(matches!(
            ledger.reconcile_accounts("QA", &report, None, 500, 1),
            Err(Error::ReconciliationRequired)
        ));
        let transfers = suggested_transfers(&report);
        ledger.reconcile_accounts("QA", &report, Some(&transfers), 500, 1)?;
        assert_eq!(ledger.balance("QA", &cash)?, 200);
        assert_eq!(ledger.balance("QA", &bank)?, 800);
        assert_eq!(ledger.history("QA", 10)?.len(), 2);
        assert!(matches!(
            ledger.reconcile_accounts("QA", &report, Some(&transfers), 500, 2),
            Err(Error::StaleEntry)
        ));
        Ok(())
    }
}
