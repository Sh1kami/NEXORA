use rusqlite::{params, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::{farm_hourly, Entry, Error, Kind, Ledger, Result};

#[path = "farm_resources.rs"]
mod resources;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum FarmState {
    Running = 0,
    Paused = 1,
    Finished = 2,
    Cancelled = 3,
}

impl TryFrom<i64> for FarmState {
    type Error = Error;

    fn try_from(state: i64) -> Result<Self> {
        match state {
            0 => Ok(Self::Running),
            1 => Ok(Self::Paused),
            2 => Ok(Self::Finished),
            3 => Ok(Self::Cancelled),
            _ => Err(Error::InvalidEntry),
        }
    }
}

#[derive(serde::Serialize)]
pub struct FarmSession {
    pub id: String,
    pub title: String,
    pub started: i64,
    pub transition_at: i64,
    pub ended: Option<i64>,
    pub opening_balance: i64,
    pub closing_balance: Option<i64>,
    pub account: String,
    pub comment: String,
    pub state: FarmState,
    pub active_seconds: u64,
    pub income: i64,
    pub expense: i64,
    pub net: i64,
    pub hourly: Option<i64>,
    pub trips: Vec<FarmTrip>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TripReport {
    pub distance_m: i64,
    pub duration_s: i64,
    pub fuel_ml: Option<i64>,
    pub payout: i64,
    pub cargo: String,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct FarmTrip {
    pub id: String,
    pub observed_at: i64,
    #[serde(flatten)]
    pub report: TripReport,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ObservedBalance {
    Baseline,
    Unchanged,
    AlreadyRecorded,
    Recorded,
    NeedsReview,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct BalanceCheckpoint {
    visible: i64,
    ledger: i64,
}

/// A capture sample carries two independently calibrated wallet values from
/// one screenshot. No individual wallet delta is ever posted by this path.
#[derive(serde::Serialize,serde::Deserialize,PartialEq,Eq)]
struct UnifiedBalanceCheckpoint {
    generation:String,
    observed_at:i64,
    review_required:bool,
    visible: i128,
    wallet_values:[i64;2],
    ledger: i128,
    entry_count: i64,
    entry_versions: i64,
}

fn unified_snapshot(tx:&rusqlite::Transaction<'_>, server:&str, visible:i128, wallet_values:[i64;2],
    wallet_ids:[&str;2], generation:&str, observed_at:i64) -> Result<Option<UnifiedBalanceCheckpoint>> {
    let mut stmt=tx.prepare("SELECT a.id,a.name,a.balance FROM accounts a
      WHERE a.server=?1 AND a.available=1 AND a.archived=0 AND
      NOT EXISTS(SELECT 1 FROM deposit_terms d WHERE d.account=a.id)
      ORDER BY a.id")?;
    let rows=stmt.query_map([server],|row|Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,i64>(2)?)))?;
    let wallets=rows.collect::<rusqlite::Result<Vec<_>>>()?;
    let all_available:i64=tx.query_row("SELECT COUNT(*) FROM accounts WHERE server=?1 AND available=1 AND archived=0",[server],|r|r.get(0))?;
    // Any extra available account, deposit, inactive account, duplicate
    // calibrated wallet, or unknown label makes the observation partial.
    if wallets.len()!=2||all_available!=2||wallet_ids[0]==wallet_ids[1]
      || !wallets.iter().any(|a|a.1=="Банк") || !wallets.iter().any(|a|a.1=="Наличные")
      || !wallet_ids.iter().all(|id|wallets.iter().any(|a|a.0==*id)) { return Ok(None); }
    let ledger=wallets.iter().map(|a|i128::from(a.2)).sum();
    let (entry_count,entry_versions)=tx.query_row(
        "SELECT COUNT(*),COALESCE(SUM(version),0) FROM entries WHERE server=?1",
        [server],|r|Ok((r.get(0)?,r.get(1)?)))?;
    Ok(Some(UnifiedBalanceCheckpoint{generation:generation.to_owned(),observed_at,review_required:false,visible,wallet_values,ledger,entry_count,entry_versions}))
}

impl Ledger {
    /// A generation-scoped, aggregate checkpoint. A mixed/manual journal
    /// change must account for the full physical delta or the capture pauses
    /// for explicit review. Amount and journal watermark commit atomically.
    /// Never call this for a partial, independently timed, or unstable pair.
    pub fn observe_unified_farm_balance(
        &mut self, server:&str, session:&str, generation:&str,
        wallet_ids:[&str;2], amounts:[i64;2], now:i64, reset:bool, maximum_delta:i64,
    )->Result<ObservedBalance>{
        if amounts.iter().any(|n|*n<0)||now<0||maximum_delta<=0||generation.is_empty(){
            return Err(Error::InvalidEntry);
        }
        let visible=amounts.iter().map(|n|i128::from(*n)).sum();
        let tx=self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let active:bool=tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM farm_sessions WHERE id=?1 AND server=?2 AND state=0 AND started<=?3 AND transition_at<=?3)
             AND EXISTS(SELECT 1 FROM local_settings WHERE key='active_server' AND value=?2)
             AND EXISTS(SELECT 1 FROM local_settings WHERE key='farm_capture_session' AND value=?1)
             AND EXISTS(SELECT 1 FROM local_settings WHERE key='farm_capture_generation' AND value=?4)",
             params![session,server,now,generation],|r|r.get(0))?;
        if !active { return Err(Error::StaleEntry); }
        let Some(mut snapshot)=unified_snapshot(&tx,server,visible,amounts,wallet_ids,generation,now)? else {
            return Ok(ObservedBalance::NeedsReview);
        };
        let key=format!("farm_ocr_unified/{session}");
        let before=tx.query_row("SELECT value FROM local_settings WHERE key=?1",[&key],|r|r.get::<_,String>(0))
            .optional()?.map(|s|serde_json::from_str::<UnifiedBalanceCheckpoint>(&s).map_err(|_|Error::InvalidEntry)).transpose()?;
        let outcome = if let Some(mut previous)=before.filter(|p|p.generation==generation) {
            if now<previous.observed_at {return Err(Error::StaleEntry);}
            let physical_delta=visible-previous.visible;
            let ledger_delta=snapshot.ledger-previous.ledger;
            let journal_changed=snapshot.entry_count!=previous.entry_count||snapshot.entry_versions!=previous.entry_versions;
            if physical_delta==ledger_delta {
                // Even a manual write routed to the opposite wallet matches
                // at the aggregate level: advance the checkpoint, no posting.
                if physical_delta==0 {ObservedBalance::Unchanged}
                else {ObservedBalance::AlreadyRecorded}
            } else if previous.review_required||reset||journal_changed||ledger_delta!=0
                || physical_delta.abs()>i128::from(maximum_delta)
                || (amounts[0].cmp(&previous.wallet_values[0])==std::cmp::Ordering::Greater
                    && amounts[1].cmp(&previous.wallet_values[1])==std::cmp::Ordering::Less)
                || (amounts[0].cmp(&previous.wallet_values[0])==std::cmp::Ordering::Less
                    && amounts[1].cmp(&previous.wallet_values[1])==std::cmp::Ordering::Greater) {
                // Including net-zero journal transfers, edits, unrelated
                // entries, or opposed physical changes of unequal magnitude:
                // only explicit review can resolve the attribution. Keep
                // the prior baseline and persist the latch: later movement
                // alone cannot silently turn an old discrepancy into income.
                previous.review_required=true;
                previous.observed_at=now;
                let saved=serde_json::to_string(&previous).map_err(|_|Error::InvalidEntry)?;
                tx.execute("UPDATE local_settings SET value=?1 WHERE key=?2",params![saved,key])?;
                tx.commit()?;
                return Ok(ObservedBalance::NeedsReview);
            } else {
                let delta=i64::try_from(physical_delta).map_err(|_|Error::Overflow)?;
                let primary=Self::unified_posting_account_in(&tx,server)?;
                let entry=Entry{id:Uuid::new_v4(),server,
                    kind:if delta>0{Kind::Income}else{Kind::Expense},
                    amount:delta.checked_abs().ok_or(Error::Overflow)?,
                    debit:(delta<0).then_some(primary.as_str()),credit:(delta>0).then_some(primary.as_str()),
                    date:now,category:"Фарм",comment:"Автоучёт общего баланса HUD"};
                Self::post_in_transaction(&tx,&entry)?;
                tx.execute("INSERT INTO farm_entries(session,entry) VALUES(?1,?2)",params![session,entry.id.to_string()])?;
                snapshot=unified_snapshot(&tx,server,visible,amounts,wallet_ids,generation,now)?.ok_or(Error::StaleEntry)?;
                ObservedBalance::Recorded
            }
        } else {ObservedBalance::Baseline};
        let saved=serde_json::to_string(&snapshot).map_err(|_|Error::InvalidEntry)?;
        tx.execute("INSERT INTO local_settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,saved])?;
        tx.commit()?;
        Ok(outcome)
    }

    pub fn record_farm_trip(
        &mut self,
        server: &str,
        session: &str,
        observed_at: i64,
        report: &TripReport,
    ) -> Result<bool> {
        if !(1..=10_000_000).contains(&report.distance_m)
            || !(1..=86400).contains(&report.duration_s)
            || report
                .fuel_ml
                .is_some_and(|fuel| !(0..=10_000_000).contains(&fuel))
            || report.payout < 0
            || report.cargo.chars().count() > 128
            || observed_at < 0
        {
            return Err(Error::InvalidEntry);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM farm_sessions WHERE server=?1 AND id=?2 AND state=0 AND started<=?3)",
            params![server,session,observed_at],|row|row.get(0))?;
        if !valid {
            return Err(Error::InvalidEntry);
        }
        let duplicate:bool=tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM farm_trips WHERE session=?1 AND observed_at BETWEEN ?2 AND ?3
            AND distance_m=?4 AND duration_s=?5 AND fuel_ml IS ?6 AND payout=?7 AND cargo=?8)",
            params![session,observed_at.saturating_sub(60),observed_at,report.distance_m,report.duration_s,report.fuel_ml,report.payout,report.cargo],|row|row.get(0))?;
        if duplicate {
            return Ok(false);
        }
        tx.execute("INSERT INTO farm_trips(id,session,observed_at,distance_m,duration_s,fuel_ml,payout,cargo)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![Uuid::new_v4().to_string(),session,observed_at,report.distance_m,report.duration_s,report.fuel_ml,report.payout,report.cargo])?;
        tx.commit()?;
        Ok(true)
    }

    fn farm_trips(&self, session: &str) -> Result<Vec<FarmTrip>> {
        let mut statement = self.db.prepare(
            "SELECT id,observed_at,distance_m,duration_s,fuel_ml,payout,cargo
            FROM farm_trips WHERE session=?1 ORDER BY observed_at,id",
        )?;
        let rows = statement.query_map([session], |row| {
            Ok(FarmTrip {
                id: row.get(0)?,
                observed_at: row.get(1)?,
                report: TripReport {
                    distance_m: row.get(2)?,
                    duration_s: row.get(3)?,
                    fuel_ml: row.get(4)?,
                    payout: row.get(5)?,
                    cargo: row.get(6)?,
                },
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    /// Attribute a stable, explicitly selected HUD balance change to an active
    /// session. The checkpoint and journal entry commit in the same transaction.
    pub fn observe_farm_balance(
        &mut self,
        server: &str,
        session: &str,
        account: &str,
        visible: i64,
        now: i64,
        reset: bool,
        maximum_delta: i64,
    ) -> Result<ObservedBalance> {
        if visible < 0 || now < 0 || maximum_delta <= 0 {
            return Err(Error::InvalidEntry);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let valid:bool=tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM farm_sessions WHERE id=?1 AND server=?2 AND state=0 AND started<=?3)",
            params![session,server,now],|row|row.get(0))?;
        if !valid {
            return Err(Error::InvalidEntry);
        }
        let balance: i64 = tx
            .query_row(
                "SELECT balance FROM accounts WHERE id=?1 AND server=?2 AND archived=0",
                params![account, server],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::AccountUnavailable)?;
        let key = format!("farm_ocr/{session}/{account}");
        let checkpoint = tx
            .query_row(
                "SELECT value FROM local_settings WHERE key=?1",
                [&key],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .map(|value| {
                serde_json::from_str::<BalanceCheckpoint>(&value).map_err(|_| Error::InvalidEntry)
            })
            .transpose()?;
        let mut resulting = balance;
        let outcome = if let Some(previous) = checkpoint.filter(|_| !reset) {
            let delta = visible
                .checked_sub(previous.visible)
                .ok_or(Error::InvalidEntry)?;
            if delta == 0 {
                return Ok(ObservedBalance::Unchanged);
            }
            let magnitude = delta.checked_abs().ok_or(Error::InvalidEntry)?;
            if magnitude > maximum_delta {
                return Ok(ObservedBalance::NeedsReview);
            }
            let expected = previous
                .ledger
                .checked_add(delta)
                .ok_or(Error::InvalidEntry)?;
            if balance == expected {
                ObservedBalance::AlreadyRecorded
            } else if balance != previous.ledger {
                return Ok(ObservedBalance::NeedsReview);
            } else {
                let (kind, debit, credit) = if delta > 0 {
                    (Kind::Income, None, Some(account))
                } else {
                    (Kind::Expense, Some(account), None)
                };
                let entry = Entry {
                    id: Uuid::new_v4(),
                    server,
                    kind,
                    amount: magnitude,
                    debit,
                    credit,
                    date: now,
                    category: "Фарм",
                    comment: "Автоучёт баланса HUD",
                };
                Self::post_in_transaction(&tx, &entry)?;
                tx.execute(
                    "INSERT INTO farm_entries(session,entry) VALUES (?1,?2)",
                    params![session, entry.id.to_string()],
                )?;
                resulting = expected;
                ObservedBalance::Recorded
            }
        } else {
            ObservedBalance::Baseline
        };
        let saved = serde_json::to_string(&BalanceCheckpoint {
            visible,
            ledger: resulting,
        })
        .map_err(|_| Error::InvalidEntry)?;
        tx.execute("INSERT INTO local_settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key,saved])?;
        tx.commit()?;
        Ok(outcome)
    }

    pub fn start_farm(
        &mut self,
        server: &str,
        account: &str,
        title: &str,
        now: i64,
    ) -> Result<String> {
        self.start_farm_with_capture(server,account,title,now,false)
    }

    pub fn start_farm_with_capture(&mut self,server:&str,account:&str,title:&str,now:i64,capture:bool)->Result<String>{
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 128 || now < 0 {
            return Err(Error::InvalidEntry);
        }
        let id = Uuid::new_v4().to_string();
        let tx=self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let inserted = tx.execute(
            "INSERT INTO farm_sessions(id,server,title,account,started,transition_at,initial_balance)
             SELECT ?1,server,?2,id,?3,?3,balance FROM accounts
             WHERE server=?4 AND id=?5 AND archived=0",
            params![id, title, now, server, account],
        )?;
        if inserted == 0 {
            return Err(Error::AccountUnavailable);
        }
        if capture{
            for (key,value) in [("farm_capture_session",id.clone()),("farm_capture_generation",Uuid::new_v4().to_string())]{
                tx.execute("INSERT INTO local_settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value])?;
            }
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn change_farm_state(
        &mut self,
        server: &str,
        session: &str,
        next: FarmState,
        now: i64,
        actual_balance: Option<i64>,
    ) -> Result<()> {
        self.transition_farm(server, session, next, now, actual_balance, None)
    }

    /// Assign only the unrecorded difference to this session after user confirmation.
    pub fn settle_farm(
        &mut self,
        server: &str,
        session: &str,
        now: i64,
        actual_balance: i64,
        expected_balance: i64,
    ) -> Result<()> {
        self.transition_farm(
            server,
            session,
            FarmState::Finished,
            now,
            Some(actual_balance),
            Some(expected_balance),
        )
    }

    fn transition_farm(
        &mut self,
        server: &str,
        session: &str,
        next: FarmState,
        now: i64,
        actual_balance: Option<i64>,
        expected_balance: Option<i64>,
    ) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (state, then, active, account): (i64, i64, i64, String) = tx.query_row(
            "SELECT state,transition_at,active_seconds,account FROM farm_sessions WHERE id=?1 AND server=?2",
            params![session, server], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        ).optional()?.ok_or(Error::InvalidEntry)?;
        let state = FarmState::try_from(state)?;
        let valid_transition = matches!(
            (state, next),
            (
                FarmState::Running,
                FarmState::Paused | FarmState::Finished | FarmState::Cancelled
            ) | (
                FarmState::Paused,
                FarmState::Running | FarmState::Finished | FarmState::Cancelled
            )
        );
        if !valid_transition
            || now < then
            || (next != FarmState::Finished && actual_balance.is_some())
        {
            return Err(Error::InvalidEntry);
        }
        let active = active_time(active, state, then, now)?;
        let ended = matches!(next, FarmState::Finished | FarmState::Cancelled).then_some(now);
        if let (Some(actual), Some(expected)) = (actual_balance, expected_balance) {
            let current: i64 = tx
                .query_row(
                    "SELECT balance FROM accounts WHERE id=?1 AND server=?2 AND archived=0",
                    params![account, server],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or(Error::AccountUnavailable)?;
            if current != expected {
                return Err(Error::StaleEntry);
            }
            let checkpoint = tx.query_row(
                "SELECT value FROM local_settings WHERE key=?1",
                [format!("farm_ocr/{session}/{account}")],
                |r| r.get::<_,String>(0),
            ).optional()?
                .map(|value|serde_json::from_str::<BalanceCheckpoint>(&value).map_err(|_|Error::InvalidEntry))
                .transpose()?;
            // Reconcile only the change since the last verified HUD reading. Its
            // initial physical balance can differ from the ledger's opening balance.
            let difference = if let Some(checkpoint)=checkpoint {
                let target=checkpoint.ledger.checked_add(actual.checked_sub(checkpoint.visible).ok_or(Error::Overflow)?).ok_or(Error::Overflow)?;
                target.checked_sub(current).ok_or(Error::Overflow)?
            }else{actual.checked_sub(current).ok_or(Error::Overflow)?};
            if difference != 0 {
                let entry = Entry {
                    id: Uuid::new_v4(),
                    server,
                    kind: if difference > 0 {
                        Kind::Income
                    } else {
                        Kind::Expense
                    },
                    amount: difference.checked_abs().ok_or(Error::Overflow)?,
                    debit: (difference < 0).then_some(account.as_str()),
                    credit: (difference > 0).then_some(account.as_str()),
                    date: now,
                    category: "Фарм",
                    comment: "Разница при завершении сессии",
                };
                Self::post_in_transaction(&tx, &entry)?;
                tx.execute(
                    "INSERT INTO farm_entries(session,entry) VALUES (?1,?2)",
                    params![session, entry.id.to_string()],
                )?;
            }
        }
        tx.execute(
            "UPDATE farm_sessions SET state=?1,transition_at=?2,active_seconds=?3,ended=?4,
             final_balance=?5 WHERE id=?6",
            params![next as i64, now, active, ended, actual_balance, session],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn post_farm_entry(&mut self, session: &str, entry: &Entry<'_>) -> Result<bool> {
        if !matches!(entry.kind, Kind::Income | Kind::Expense) {
            return Err(Error::InvalidEntry);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let valid: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM farm_sessions WHERE server=?1 AND id=?2
             AND state<>3 AND ?3>=started AND (ended IS NULL OR ?3<=ended))",
            params![entry.server, session, entry.date],
            |row| row.get(0),
        )?;
        if !valid {
            return Err(Error::InvalidEntry);
        }
        let posted = Self::post_in_transaction(&tx, entry)?;
        tx.execute(
            "INSERT INTO farm_entries(session,entry) VALUES (?1,?2)
             ON CONFLICT(session,entry) DO NOTHING",
            params![session, entry.id.to_string()],
        )?;
        tx.commit()?;
        Ok(posted)
    }

    pub fn link_farm_entry(&self, server: &str, session: &str, entry: Uuid) -> Result<bool> {
        let id = entry.to_string();
        let changed = self.db.execute(
            "INSERT INTO farm_entries(session,entry)
             SELECT s.id,e.id FROM farm_sessions s JOIN entries e ON e.server=s.server
             WHERE s.server=?1 AND s.id=?2 AND e.id=?3 AND s.state<>3 AND e.kind IN (2,3)
             AND e.date>=s.started AND (s.ended IS NULL OR e.date<=s.ended)
             ON CONFLICT(session,entry) DO NOTHING",
            params![server, session, id],
        )?;
        Ok(changed == 1)
    }

    pub fn edit_farm(
        &self,
        server: &str,
        session: &str,
        title: &str,
        comment: &str,
        active: Option<i64>,
    ) -> Result<()> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 128 || comment.chars().count() > 2048 {
            return Err(Error::InvalidEntry);
        }
        let changed = self.db.execute(
            "UPDATE farm_sessions SET title=?1,comment=?2,active_seconds=COALESCE(?3,active_seconds)
             WHERE server=?4 AND id=?5 AND
               (?3 IS NULL OR (state=2 AND ?3 BETWEEN 0 AND ended-started))",
            params![title, comment.trim(), active, server, session],
        )?;
        if changed != 1 {
            return Err(Error::InvalidEntry);
        }
        Ok(())
    }

    pub fn farm_sessions(&self, server: &str, now: i64) -> Result<Vec<FarmSession>> {
        self.farm_sessions_matching(server, now, None)
    }

    fn farm_sessions_matching(&self, server: &str, now: i64, session: Option<&str>) -> Result<Vec<FarmSession>> {
        let mut query = self.db.prepare(
            "SELECT id,title,started,ended,initial_balance,final_balance,state,transition_at,active_seconds,account,comment
             FROM farm_sessions WHERE server=?1 AND (?2 IS NULL OR id=?2) ORDER BY started DESC,id",
        )?;
        let mut rows = query.query(params![server, session])?;
        let mut result = Vec::new();
        let mut financial = self.db.prepare(
            "SELECT e.kind,e.amount FROM farm_entries f JOIN entries e ON e.id=f.entry
             WHERE f.session=?1 AND e.voided=0",
        )?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let state = FarmState::try_from(row.get::<_, i64>(6)?)?;
            let active = u64::try_from(active_time(row.get(8)?, state, row.get(7)?, now)?)
                .map_err(|_| Error::Overflow)?;
            let mut income = 0_i64;
            let mut expense = 0_i64;
            if state != FarmState::Cancelled {
                let mut entries = financial.query([&id])?;
                while let Some(entry) = entries.next()? {
                    let total = if entry.get::<_, i64>(0)? == 2 {
                        &mut income
                    } else {
                        &mut expense
                    };
                    *total = total.checked_add(entry.get(1)?).ok_or(Error::Overflow)?;
                }
            }
            let net = income.checked_sub(expense).ok_or(Error::Overflow)?;
            let trips = self.farm_trips(&id)?;
            result.push(FarmSession {
                id,
                title: row.get(1)?,
                started: row.get(2)?,
                transition_at: row.get(7)?,
                ended: row.get(3)?,
                opening_balance: row.get(4)?,
                closing_balance: row.get(5)?,
                account: row.get(9)?,
                comment: row.get(10)?,
                state,
                active_seconds: active,
                income,
                expense,
                net,
                hourly: farm_hourly(net, active)?,
                trips,
            });
        }
        Ok(result)
    }

    /// Read an existing finished session, with only its own non-voided
    /// financial records. This never creates or changes a payout or counter.
    pub fn farm_session_report(&self, server: &str, session: &str, now: i64, offset: u32) -> Result<serde_json::Value> {
        const PAGE: usize = 40;
        let tx = self.db.unchecked_transaction()?;
        let item = self.farm_sessions_matching(server, now, Some(session))?.into_iter().next()
            .filter(|item| item.state == FarmState::Finished).ok_or(Error::InvalidEntry)?;
        // Do not display an apparently coherent report from a corrupt or
        // improperly imported cross-server/non-financial link.
        let invalid_links:bool=tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM farm_entries f JOIN entries e ON e.id=f.entry
            WHERE f.session=?1 AND e.voided=0 AND (e.server<>?2 OR e.kind NOT IN (2,3)))",
            params![session,server], |row| row.get(0))?;
        if invalid_links { return Err(Error::InvalidEntry); }
        let mut entries = {
            let mut query = tx.prepare(
                "SELECT e.id,e.date,e.kind,e.amount,e.category,e.comment
                FROM farm_entries f JOIN farm_sessions s ON s.id=f.session
                JOIN entries e ON e.id=f.entry AND e.server=s.server
                WHERE s.id=?1 AND s.server=?2 AND s.state=2 AND e.voided=0 AND e.kind IN (2,3)
                ORDER BY e.date DESC,e.id DESC LIMIT ?3 OFFSET ?4"
            )?;
            let rows = query.query_map(params![session,server,(PAGE+1) as u32,offset], |row| Ok(serde_json::json!({
                "id":row.get::<_,String>(0)?, "date":row.get::<_,i64>(1)?, "kind":row.get::<_,i64>(2)?,
                "amount":row.get::<_,i64>(3)?, "category":row.get::<_,String>(4)?, "comment":row.get::<_,String>(5)?
            })))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let has_more = entries.len()>PAGE;
        entries.truncate(PAGE);
        // Old local-only counters remain separate from money and may be absent.
        let resources = self.farm_resource_counts(server,session)?;
        let result = serde_json::json!({"server":server,"session":item,"entries":entries,
            "offset":offset,"hasMore":has_more,"resources":resources});
        tx.commit()?;
        Ok(result)
    }
}

fn active_time(active: i64, state: FarmState, then: i64, now: i64) -> Result<i64> {
    if state != FarmState::Running || now <= then {
        return Ok(active);
    }
    let elapsed = now.checked_sub(then).ok_or(Error::Overflow)?;
    active.checked_add(elapsed).ok_or(Error::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unified_capture_matches_both_wallets_and_never_duplicates_manual_entries() -> Result<()> {
        let mut ledger=Ledger::open(":memory:")?;
        ledger.select_server("A")?;
        let accounts=ledger.accounts("A")?;
        let cash=accounts.iter().find(|a|a.name=="Наличные").unwrap().id.clone();
        let bank=accounts.iter().find(|a|a.name=="Банк").unwrap().id.clone();
        let session=ledger.start_farm_with_capture("A",&bank,"Дальнобойщик",0,true)?;
        let generation=ledger.local_setting("farm_capture_generation")?.unwrap();
        let observe=|l:&mut Ledger,amounts,now,reset|l.observe_unified_farm_balance(
            "A",&session,&generation,[cash.as_str(),bank.as_str()],amounts,now,reset,1000);
        let post=|l:&mut Ledger,kind:Kind,amount:i64,debit:Option<&str>,credit:Option<&str>,date:i64|{
            l.post(&Entry{id:Uuid::new_v4(),server:"A",kind,amount,debit,credit,date,category:"",comment:""})
        };
        assert_eq!(observe(&mut ledger,[100,200],1,true)?,ObservedBalance::Baseline);
        post(&mut ledger,Kind::Income,50,None,Some(bank.as_str()),2)?;
        // Manually posted money to bank while the physical CASH HUD increased.
        assert_eq!(observe(&mut ledger,[150,200],3,false)?,ObservedBalance::AlreadyRecorded);
        assert_eq!(ledger.history("A",10)?.len(),1);
        assert_eq!(observe(&mut ledger,[150,200],4,false)?,ObservedBalance::Unchanged);
        // A transfer changes individual readings but not aggregate. No income.
        assert_eq!(observe(&mut ledger,[100,250],5,false)?,ObservedBalance::Unchanged);
        assert_eq!(ledger.history("A",10)?.len(),1);
        // Genuine extra earnings with no intervening journal mutation post once.
        assert_eq!(observe(&mut ledger,[110,260],6,false)?,ObservedBalance::Recorded);
        assert_eq!(observe(&mut ledger,[110,260],7,false)?,ObservedBalance::Unchanged);
        assert_eq!(ledger.history("A",10)?.len(),2);
        assert!(matches!(observe(&mut ledger,[180,260],5,false),Err(Error::StaleEntry)));
        assert_eq!(ledger.history("A",10)?.len(),2);
        post(&mut ledger,Kind::Expense,200,Some(cash.as_str()),None,8)?;
        // Negative internal aggregate remains valid; matching debit dedupes.
        assert_eq!(observe(&mut ledger,[30,140],9,false)?,ObservedBalance::AlreadyRecorded);
        assert_eq!(ledger.balance("A",&cash)?+ledger.balance("A",&bank)?,-130);
        // A mixed manual entry and mismatched screen delta are ambiguous.
        post(&mut ledger,Kind::Income,25,None,Some(cash.as_str()),10)?;
        let count=ledger.history("A",10)?.len();
        assert_eq!(observe(&mut ledger,[30,150],11,false)?,ObservedBalance::NeedsReview);
        assert_eq!(ledger.history("A",10)?.len(),count);
        // A gap caused by lost focus/partial read must not be auto posted.
        assert_eq!(observe(&mut ledger,[40,160],12,true)?,ObservedBalance::NeedsReview);
        assert_eq!(ledger.history("A",10)?.len(),count);
        // Duplicate/partial wallet mapping and stale capture epoch never post.
        assert_eq!(ledger.observe_unified_farm_balance("A",&session,&generation,
            [cash.as_str(),cash.as_str()],[40,160],13,false,1000)?,ObservedBalance::NeedsReview);
        assert!(matches!(ledger.observe_unified_farm_balance("A",&session,"old",
            [cash.as_str(),bank.as_str()],[100,200],14,false,1000),Err(Error::StaleEntry)));
        assert_eq!(ledger.history("A",10)?.len(),count);
        // Explicit manual correction makes the recorded and observed deltas
        // match, and the review latch clears without another posting.
        post(&mut ledger,Kind::Expense,15,Some(cash.as_str()),None,15)?;
        assert_eq!(observe(&mut ledger,[30,150],16,true)?,ObservedBalance::AlreadyRecorded);
        assert_eq!(ledger.history("A",10)?.len(),count+1);
        ledger.change_farm_state("A",&session,FarmState::Paused,17,None)?;
        assert!(matches!(observe(&mut ledger,[100,200],18,false),Err(Error::StaleEntry)));
        assert_eq!(ledger.history("A",10)?.len(),count+1);
        Ok(())
    }

    #[test]
    fn unified_capture_partial_available_accounts_and_net_zero_journal_change_are_safe() -> Result<()> {
        let mut ledger=Ledger::open(":memory:")?;
        ledger.select_server("A")?;
        let accounts=ledger.accounts("A")?;
        let cash=accounts.iter().find(|a|a.name=="Наличные").unwrap().id.clone();
        let bank=accounts.iter().find(|a|a.name=="Банк").unwrap().id.clone();
        let session=ledger.start_farm_with_capture("A",&bank,"Дальнобойщик",0,true)?;
        let gen=ledger.local_setting("farm_capture_generation")?.unwrap();
        let observe=|l:&mut Ledger,amounts,now|l.observe_unified_farm_balance(
           "A",&session,&gen,[cash.as_str(),bank.as_str()],amounts,now,false,1000);
        assert_eq!(observe(&mut ledger,[100,200],1)?,ObservedBalance::Baseline);
        // Unequal opposed physical changes and subsequent movement stay
        // review-only until the observed and ledger deltas exactly match.
        assert_eq!(observe(&mut ledger,[80,250],2)?,ObservedBalance::NeedsReview);
        assert_eq!(observe(&mut ledger,[110,250],2)?,ObservedBalance::NeedsReview);
        assert!(ledger.history("A",10)?.is_empty());
        assert_eq!(observe(&mut ledger,[100,200],2)?,ObservedBalance::Unchanged);
        ledger.post(&Entry{id:Uuid::new_v4(),server:"A",kind:Kind::Transfer,amount:10,
            debit:Some(cash.as_str()),credit:Some(bank.as_str()),date:2,category:"",comment:""})?;
        assert_eq!(observe(&mut ledger,[150,200],3)?,ObservedBalance::NeedsReview);
        assert_eq!(ledger.history("A",10)?.len(),1);
        ledger.create_account("A","Custom",true)?;
        assert_eq!(observe(&mut ledger,[110,200],4)?,ObservedBalance::NeedsReview);
        assert_eq!(ledger.history("A",10)?.len(),1);
        Ok(())
    }

    #[test]
    fn observed_balance_posts_only_verified_differences_once() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let cash = ledger.create_account("A", "Наличные", true)?;
        let session = ledger.start_farm("A", &cash, "Дальнобойщик", 0)?;
        let observe = |ledger: &mut Ledger, amount, now, reset| {
            ledger.observe_farm_balance("A", &session, &cash, amount, now, reset, 1000)
        };
        assert_eq!(
            observe(&mut ledger, 10_000, 1, true)?,
            ObservedBalance::Baseline
        );
        assert_eq!(
            observe(&mut ledger, 10_050, 2, false)?,
            ObservedBalance::Recorded
        );
        assert_eq!(
            observe(&mut ledger, 10_050, 3, false)?,
            ObservedBalance::Unchanged
        );
        ledger.post(&Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Income,
            amount: 20,
            debit: None,
            credit: Some(&cash),
            date: 4,
            category: "",
            comment: "",
        })?;
        assert_eq!(
            observe(&mut ledger, 10_070, 5, false)?,
            ObservedBalance::AlreadyRecorded
        );
        assert_eq!(
            observe(&mut ledger, 10_060, 6, false)?,
            ObservedBalance::Recorded
        );
        assert_eq!(
            observe(&mut ledger, 20_000, 7, false)?,
            ObservedBalance::NeedsReview
        );
        assert_eq!(ledger.balance("A", &cash)?, 60);
        assert_eq!(ledger.farm_sessions("A", 8)?[0].net, 40);
        ledger.change_farm_state("A", &session, FarmState::Paused, 9, None)?;
        assert!(observe(&mut ledger, 10_065, 10, false).is_err());
        Ok(())
    }

    #[test]
    fn automatic_hud_session_is_started_atomically_for_any_job()->Result<()> {
        let mut ledger=Ledger::open(":memory:")?;
        let account=ledger.create_account("A","Cash",true)?;
        let farm=ledger.start_farm_with_capture("A",&account,"Почтальон",1,true)?;
        assert_eq!(ledger.local_setting("farm_capture_session")?.as_deref(),Some(farm.as_str()));
        assert!(ledger.start_farm_with_capture("A","missing","Рыбак",2,true).is_err());
        assert_eq!(ledger.local_setting("farm_capture_session")?.as_deref(),Some(farm.as_str()));
        Ok(())
    }

    #[test]
    fn finished_report_is_session_scoped_paginated_and_read_only() -> Result<()> {
        let mut ledger=Ledger::open(":memory:")?;
        let cash=ledger.create_account("A","Cash",true)?;
        let other=ledger.create_account("B","Cash",true)?;
        let session=ledger.start_farm("A",&cash,"Дальнобойщик",0)?;
        let parallel=ledger.start_farm("A",&cash,"Таксист",0)?;
        let foreign=ledger.start_farm("B",&other,"Дальнобойщик",0)?;
        assert!(ledger.farm_session_report("A",&session,1,0).is_err());
        for n in 1..=43 {
            ledger.post_farm_entry(&session,&Entry{id:Uuid::new_v4(),server:"A",kind:Kind::Income,amount:10,
                debit:None,credit:Some(&cash),date:n,category:"Job",comment:"Own"})?;
        }
        ledger.post_farm_entry(&parallel,&Entry{id:Uuid::new_v4(),server:"A",kind:Kind::Income,amount:999,
            debit:None,credit:Some(&cash),date:44,category:"Job",comment:"Not this session"})?;
        ledger.post_farm_entry(&foreign,&Entry{id:Uuid::new_v4(),server:"B",kind:Kind::Income,amount:888,
            debit:None,credit:Some(&other),date:44,category:"Job",comment:"Foreign"})?;
        ledger.post_farm_entry(&session,&Entry{id:Uuid::new_v4(),server:"A",kind:Kind::Expense,amount:5,
            debit:Some(&cash),credit:None,date:45,category:"Job",comment:"Own expense"})?;
        ledger.change_farm_state("A",&session,FarmState::Finished,46,None)?;
        let before=ledger.balance("A",&cash)?;
        let first=ledger.farm_session_report("A",&session,50,0)?;
        let second=ledger.farm_session_report("A",&session,50,40)?;
        assert_eq!(first["session"]["income"],430);
        assert_eq!(first["session"]["expense"],5);
        assert_eq!(first["session"]["net"],425);
        assert_eq!(first["entries"].as_array().unwrap().len(),40);
        assert_eq!(first["hasMore"],true);
        assert_eq!(second["entries"].as_array().unwrap().len(),4);
        assert_eq!(second["hasMore"],false);
        assert!(first["entries"].as_array().unwrap().iter().chain(second["entries"].as_array().unwrap()).all(|row|row["comment"].as_str().unwrap().starts_with("Own")));
        assert!(ledger.farm_session_report("B",&session,55,0).is_err());
        assert!(ledger.farm_session_report("A",&foreign,55,0).is_err());
        assert_eq!(ledger.balance("A",&cash)?,before);
        assert_eq!(ledger.farm_session_report("A",&session,60,0)?,first);
        // Synthetic corruption only: the summary must reject a foreign link
        // rather than report a total that does not agree with its journal.
        let foreign_entry:String=ledger.db.query_row(
            "SELECT entry FROM farm_entries WHERE session=?1",[&foreign],|row|row.get(0))?;
        ledger.db.execute("UPDATE farm_entries SET session=?1 WHERE entry=?2",params![session,foreign_entry])?;
        assert!(ledger.farm_session_report("A",&session,60,0).is_err());
        Ok(())
    }

    #[test]
    fn closing_hud_session_excludes_preexisting_untracked_cash() -> Result<()> {
        let mut ledger=Ledger::open(":memory:")?;
        let cash=ledger.create_account("A","Cash",true)?;
        let session=ledger.start_farm("A",&cash,"Trucking",0)?;
        ledger.observe_farm_balance("A",&session,&cash,128_633,1,true,100_000)?;
        ledger.observe_farm_balance("A",&session,&cash,135_105,2,false,100_000)?;
        ledger.settle_farm("A",&session,3,135_200,6_472)?;
        assert_eq!(ledger.farm_sessions("A",3)?[0].net,6_567);
        assert_eq!(ledger.balance("A",&cash)?,6_567);
        let next=ledger.start_farm("A",&cash,"Trucking",4)?;
        ledger.change_farm_state("A",&next,FarmState::Finished,5,None)?;
        assert_eq!(ledger.farm_sessions("A",5)?[0].net,0);
        Ok(())
    }

    #[test]
    fn closing_balance_allocates_only_the_unrecorded_difference() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let bank = ledger.create_account("A", "Банк", true)?;
        let opening = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Opening,
            amount: 1_000_000,
            debit: None,
            credit: Some(&bank),
            date: 0,
            category: "",
            comment: "",
        };
        ledger.post(&opening)?;
        let first = ledger.start_farm("A", &bank, "Дальнобой", 0)?;
        let second = ledger.start_farm("A", &bank, "Курьер", 10)?;
        ledger.post(&Entry {
            id: Uuid::new_v4(),
            kind: Kind::Income,
            amount: 50_000,
            date: 100,
            ..opening
        })?;
        assert!(matches!(
            ledger.settle_farm("A", &first, 9000, 1_430_000, 1_000_000),
            Err(Error::StaleEntry)
        ));
        ledger.settle_farm("A", &first, 9000, 1_430_000, 1_050_000)?;
        ledger.settle_farm("A", &second, 9010, 1_430_000, 1_430_000)?;
        let rows = ledger.farm_sessions("A", 12_000)?;
        assert_eq!(rows[0].net, 0);
        assert_eq!(rows[1].net, 380_000);
        assert_eq!(rows[1].hourly, Some(152_000));
        assert_eq!(ledger.balance("A", &bank)?, 1_430_000);
        assert!(ledger
            .settle_farm("A", &first, 12_000, 1_430_000, 1_430_000)
            .is_err());
        Ok(())
    }

    #[test]
    fn independent_timers_and_unique_income_attribution() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let bank = ledger.create_account("A", "Банк", true)?;
        let first = ledger.start_farm("A", &bank, "Такси", 0)?;
        let second = ledger.start_farm("A", &bank, "Курьер", 100)?;
        ledger.change_farm_state("A", &first, FarmState::Paused, 2500, None)?;
        ledger.change_farm_state("A", &first, FarmState::Running, 2600, None)?;
        let entry = Entry {
            id: Uuid::new_v4(),
            server: "A",
            kind: Kind::Income,
            amount: 380_000,
            debit: None,
            credit: Some(&bank),
            date: 4000,
            category: "",
            comment: "",
        };
        ledger.post(&entry)?;
        assert!(ledger.link_farm_entry("A", &first, entry.id)?);
        assert!(!ledger.link_farm_entry("A", &first, entry.id)?);
        assert!(ledger.link_farm_entry("A", &second, entry.id).is_err());
        ledger.post(&Entry {
            id: Uuid::new_v4(),
            amount: 50_000,
            ..entry
        })?;
        ledger.change_farm_state("A", &first, FarmState::Finished, 9100, Some(430_000))?;
        let rows = ledger.farm_sessions("A", 12_000)?;
        assert_eq!(rows[0].net, 0);
        assert_eq!(rows[1].active_seconds, 9000);
        assert_eq!(rows[1].hourly, Some(152_000));
        assert_eq!(ledger.balance("A", &bank)?, 430_000);
        Ok(())
    }
}
