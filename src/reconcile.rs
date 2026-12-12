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
            Self::post_in_transaction(&tx, &entry)?;
        }
        tx.commit()?;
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
