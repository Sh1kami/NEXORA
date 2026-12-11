use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cloud::{CloudError, Result};

#[derive(Serialize, Deserialize)]
pub struct DepositData {
    rate_bps: u32,
    period_days: u32,
    compound: bool,
    opened: i64,
}

#[derive(Serialize, Deserialize)]
struct GoalData {
    server: String,
    name: String,
    price: String,
    created: i64,
    purchase: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct TradeData {
    server: String,
    title: String,
    purchase: String,
    sale: Option<String>,
    costs: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct FarmData {
    server: String,
    title: String,
    account: String,
    started: i64,
    transition_at: i64,
    active_seconds: i64,
    initial_balance: String,
    final_balance: Option<String>,
    state: i64,
    ended: Option<i64>,
    comment: String,
    entries: Vec<String>,
}

pub fn deposit_snapshot(db: &Connection, account: &str) -> Result<Option<DepositData>> {
    Ok(db
        .query_row(
            "SELECT rate_bps,period_days,compound,opened FROM deposit_terms WHERE account=?1",
            [account],
            |row| {
                Ok(DepositData {
                    rate_bps: row.get(0)?,
                    period_days: row.get(1)?,
                    compound: row.get(2)?,
                    opened: row.get(3)?,
                })
            },
        )
        .optional()?)
}

pub fn apply_deposit(tx: &Transaction<'_>, id: &str, deposit: DepositData) -> Result<()> {
    if deposit.opened < 0
        || !(1..=3650).contains(&deposit.period_days)
        || deposit.rate_bps > 1_000_000
    {
        return Err(CloudError::InvalidResponse);
    }
    tx.execute(
        "INSERT INTO deposit_terms(account,rate_bps,period_days,compound,opened) VALUES (?1,?2,?3,?4,?5)
         ON CONFLICT(account) DO UPDATE SET rate_bps=excluded.rate_bps,period_days=excluded.period_days,
         compound=excluded.compound,opened=excluded.opened",
        params![id, deposit.rate_bps, deposit.period_days, deposit.compound, deposit.opened],
    )?;
    Ok(())
}

pub fn snapshot(db: &Connection, entity: &str, id: &str) -> Result<Value> {
    let data = match entity {
        "goals" => {
            let row = db.query_row(
                "SELECT server,name,price,created,purchase_entry FROM goals WHERE id=?1",
                [id],
                |row| {
                    Ok(GoalData {
                        server: row.get(0)?,
                        name: row.get(1)?,
                        price: row.get::<_, i64>(2)?.to_string(),
                        created: row.get(3)?,
                        purchase: row.get(4)?,
                    })
                },
            )?;
            serde_json::to_value(row)
        }
        "trades" => {
            let mut row = db.query_row(
                "SELECT server,title,purchase,sale FROM trades WHERE id=?1",
                [id],
                |row| {
                    Ok(TradeData {
                        server: row.get(0)?,
                        title: row.get(1)?,
                        purchase: row.get(2)?,
                        sale: row.get(3)?,
                        costs: Vec::new(),
                    })
                },
            )?;
            row.costs = links(
                db,
                "SELECT entry FROM trade_costs WHERE trade=?1 ORDER BY entry",
                id,
            )?;
            serde_json::to_value(row)
        }
        "farmSessions" => {
            let mut row = db.query_row(
                "SELECT server,title,account,started,transition_at,active_seconds,
                 initial_balance,final_balance,state,ended,comment FROM farm_sessions WHERE id=?1",
                [id],
                |row| {
                    Ok(FarmData {
                        server: row.get(0)?,
                        title: row.get(1)?,
                        account: row.get(2)?,
                        started: row.get(3)?,
                        transition_at: row.get(4)?,
                        active_seconds: row.get(5)?,
                        initial_balance: row.get::<_, i64>(6)?.to_string(),
                        final_balance: row.get::<_, Option<i64>>(7)?.map(|value| value.to_string()),
                        state: row.get(8)?,
                        ended: row.get(9)?,
                        comment: row.get(10)?,
                        entries: Vec::new(),
                    })
                },
            )?;
            row.entries = links(
                db,
                "SELECT entry FROM farm_entries WHERE session=?1 ORDER BY entry",
                id,
            )?;
            serde_json::to_value(row)
        }
        _ => return Err(CloudError::InvalidResponse),
    };
    data.map_err(|_| CloudError::InvalidResponse)
}

fn links(db: &Connection, query: &str, id: &str) -> Result<Vec<String>> {
    let mut statement = db.prepare(query)?;
    let rows = statement.query_map([id], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn apply(tx: &Transaction<'_>, entity: &str, id: &str, value: Value) -> Result<()> {
    let changed = match entity {
        "goals" => {
            let goal: GoalData =
                serde_json::from_value(value).map_err(|_| CloudError::InvalidResponse)?;
            check_text(&goal.server, &goal.name)?;
            if let Some(purchase) = &goal.purchase {
                check_entry(tx, purchase, &goal.server, &[3, 11])?;
            }
            tx.execute(
                "INSERT INTO goals(id,server,name,price,created,purchase_entry) VALUES (?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name,price=excluded.price,
                 purchase_entry=excluded.purchase_entry WHERE goals.server=excluded.server",
                params![id, goal.server, goal.name, amount(&goal.price)?, goal.created, goal.purchase],
            )?
        }
        "trades" => {
            let trade: TradeData =
                serde_json::from_value(value).map_err(|_| CloudError::InvalidResponse)?;
            check_text(&trade.server, &trade.title)?;
            let principal = check_entry(tx, &trade.purchase, &trade.server, &[4])?;
            if let Some(sale) = &trade.sale {
                check_entry(tx, sale, &trade.server, &[5])?;
            }
            let changed = tx.execute(
                "INSERT INTO trades(id,server,title,purchase,sale) VALUES (?1,?2,?3,?4,?5)
                 ON CONFLICT(id) DO UPDATE SET title=excluded.title,purchase=excluded.purchase,sale=excluded.sale
                 WHERE trades.server=excluded.server",
                params![id, trade.server, trade.title, trade.purchase, trade.sale],
            )?;
            if changed != 1 {
                return Err(CloudError::InvalidResponse);
            }
            tx.execute("DELETE FROM trade_costs WHERE trade=?1", [id])?;
            let mut total = principal;
            for entry in &trade.costs {
                let expense = check_entry(tx, entry, &trade.server, &[3])?;
                total = total.checked_add(expense).ok_or(crate::Error::Overflow)?;
                tx.execute(
                    "INSERT INTO trade_costs(trade,entry) VALUES (?1,?2)",
                    params![id, entry],
                )?;
            }
            changed
        }
        "farmSessions" => {
            let farm: FarmData =
                serde_json::from_value(value).map_err(|_| CloudError::InvalidResponse)?;
            check_text(&farm.server, &farm.title)?;
            if farm.started < 0
                || farm.transition_at < farm.started
                || farm.active_seconds < 0
                || farm.active_seconds > farm.transition_at - farm.started
                || !(0..=3).contains(&farm.state)
                || (farm.state >= 2) != farm.ended.is_some()
                || farm.ended.is_some_and(|end| end != farm.transition_at)
                || (farm.state == 2) != farm.final_balance.is_some()
            {
                return Err(CloudError::InvalidResponse);
            }
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM accounts WHERE server=?1 AND id=?2)",
                params![farm.server, farm.account],
                |row| row.get(0),
            )?;
            if !exists {
                return Err(crate::Error::AccountUnavailable.into());
            }
            let changed = tx.execute(
                "INSERT INTO farm_sessions(id,server,title,account,started,transition_at,active_seconds,
                 initial_balance,final_balance,state,ended,comment)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
                 ON CONFLICT(id) DO UPDATE SET title=excluded.title,account=excluded.account,
                 started=excluded.started,transition_at=excluded.transition_at,active_seconds=excluded.active_seconds,
                 initial_balance=excluded.initial_balance,final_balance=excluded.final_balance,state=excluded.state,
                 ended=excluded.ended,comment=excluded.comment WHERE farm_sessions.server=excluded.server",
                params![id,farm.server,farm.title,farm.account,farm.started,farm.transition_at,
                    farm.active_seconds,amount(&farm.initial_balance)?,
                    farm.final_balance.as_deref().map(amount).transpose()?,farm.state,farm.ended,farm.comment],
            )?;
            if changed != 1 {
                return Err(CloudError::InvalidResponse);
            }
            tx.execute("DELETE FROM farm_entries WHERE session=?1", [id])?;
            for entry in &farm.entries {
                check_entry(tx, entry, &farm.server, &[2, 3])?;
                tx.execute(
                    "INSERT INTO farm_entries(session,entry) VALUES (?1,?2)",
                    params![id, entry],
                )?;
            }
            changed
        }
        _ => return Err(CloudError::InvalidResponse),
    };
    if changed != 1 {
        return Err(CloudError::InvalidResponse);
    }
    Ok(())
}

fn check_text(server: &str, name: &str) -> Result<()> {
    if server.trim().is_empty() || name.trim().is_empty() {
        return Err(CloudError::InvalidResponse);
    }
    Ok(())
}

fn amount(value: &str) -> Result<i64> {
    value.parse().map_err(|_| CloudError::InvalidResponse)
}

fn check_entry(tx: &Transaction<'_>, id: &str, server: &str, kinds: &[i64]) -> Result<i64> {
    let (kind, amount): (i64, i64) = tx
        .query_row(
            "SELECT kind,amount FROM entries WHERE server=?1 AND id=?2",
            params![server, id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or(CloudError::InvalidResponse)?;
    if !kinds.contains(&kind) {
        return Err(CloudError::InvalidResponse);
    }
    Ok(amount)
}
