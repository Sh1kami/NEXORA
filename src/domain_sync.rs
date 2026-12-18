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
    #[serde(default)]
    description: String,
    #[serde(default)]
    category: String,
    #[serde(default = "default_priority")]
    priority: u8,
    #[serde(default)]
    main: bool,
    #[serde(default)]
    desired_date: Option<String>,
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    completed_at: Option<i64>,
    #[serde(default)]
    is_public: bool,
    #[serde(default)]
    public_photo: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    public_media: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct TradeData {
    server: String,
    title: String,
    purchase: String,
    sale: Option<String>,
    costs: Vec<String>,
    #[serde(default)]
    imported_costs: Vec<String>,
    #[serde(default)]
    removed: bool,
    #[serde(default = "initial_trade_version")]
    version: i64,
    #[serde(default)]
    details: crate::TradeDetails,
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

#[derive(Serialize, Deserialize)]
struct FarmTripData {
    server:String,
    session:String,
    observed_at:i64,
    distance_m:i64,
    duration_s:i64,
    fuel_ml:Option<i64>,
    payout:String,
    cargo:String,
}

#[derive(Serialize, Deserialize)]
struct RentalAssetData {
    server: String,
    title: String,
    category: String,
    value: String,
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
        "rentalAssets" => {
            let asset = db.query_row(
                "SELECT server,title,category,value FROM rental_assets WHERE id=?1",
                [id],
                |row| Ok(RentalAssetData {
                    server: row.get(0)?,
                    title: row.get(1)?,
                    category: row.get(2)?,
                    value: row.get::<_, i64>(3)?.to_string(),
                }),
            )?;
            serde_json::to_value(asset)
        }
        "goals" => {
            let row = db.query_row(
                "SELECT server,name,price,created,purchase_entry,description,category,priority,primary_goal,
                 desired_date,archived,completed_at,is_public,public_photo,
                 CASE WHEN public_photo THEN
                    (SELECT media_id FROM sync_photo_refs WHERE card=goals.id AND entity='goal' AND server=goals.server)
                 END FROM goals WHERE id=?1",
                [id],
                |row| {
                    Ok(GoalData {
                        server: row.get(0)?,
                        name: row.get(1)?,
                        price: row.get::<_, i64>(2)?.to_string(),
                        created: row.get(3)?,
                        purchase: row.get(4)?,
                        description: row.get(5)?,
                        category: row.get(6)?,
                        priority: row.get(7)?,
                        main: row.get(8)?,
                        desired_date: row.get(9)?,
                        archived: row.get(10)?,
                        completed_at: row.get(11)?,
                        is_public: row.get(12)?,
                        public_photo: row.get(13)?,
                        public_media: row.get(14)?,
                    })
                },
            )?;
            serde_json::to_value(row)
        }
        "trades" => {
            let mut row = db.query_row(
                "SELECT server,title,purchase,sale,removed,version,details FROM trades WHERE id=?1",
                [id],
                |row| {
                    Ok(TradeData {
                        server: row.get(0)?,
                        title: row.get(1)?,
                        purchase: row.get(2)?,
                        sale: row.get(3)?,
                        costs: Vec::new(),
                        imported_costs: Vec::new(),
                        removed: row.get(4)?,
                        version: row.get(5)?,
                        details: serde_json::from_str(&row.get::<_, String>(6)?).map_err(
                            |error| {
                                rusqlite::Error::FromSqlConversionFailure(
                                    6,
                                    rusqlite::types::Type::Text,
                                    Box::new(error),
                                )
                            },
                        )?,
                    })
                },
            )?;
            row.costs = links(
                db,
                "SELECT entry FROM trade_costs WHERE trade=?1 ORDER BY entry",
                id,
            )?;
            row.imported_costs = links(
                db,
                "SELECT entry FROM trade_costs WHERE trade=?1 AND imported=1 ORDER BY entry",
                id,
            )?;
            serde_json::to_value(row)
        }
        "farmTrips" => {
            let row=db.query_row("SELECT f.server,t.session,t.observed_at,t.distance_m,t.duration_s,t.fuel_ml,t.payout,t.cargo
                FROM farm_trips t JOIN farm_sessions f ON f.id=t.session WHERE t.id=?1",[id],|row|Ok(FarmTripData{
                    server:row.get(0)?,session:row.get(1)?,observed_at:row.get(2)?,distance_m:row.get(3)?,duration_s:row.get(4)?,
                    fuel_ml:row.get(5)?,payout:row.get::<_,i64>(6)?.to_string(),cargo:row.get(7)?}))?;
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
        "rentalAssets" => {
            let asset: RentalAssetData =
                serde_json::from_value(value).map_err(|_| CloudError::InvalidResponse)?;
            check_text(&asset.server, &asset.title)?;
            let value = amount(&asset.value)?;
            if asset.title.chars().count() > 128 || asset.category.chars().count() > 80 || value < 0 {
                return Err(CloudError::InvalidResponse);
            }
            tx.execute(
                "INSERT INTO rental_assets(id,server,title,category,value) VALUES (?1,?2,?3,?4,?5)
                 ON CONFLICT(id) DO UPDATE SET title=excluded.title,category=excluded.category,value=excluded.value
                 WHERE rental_assets.server=excluded.server",
                params![id, asset.server, asset.title, asset.category, value],
            )?
        }
        "goals" => {
            let goal: GoalData =
                serde_json::from_value(value).map_err(|_| CloudError::InvalidResponse)?;
            check_text(&goal.server, &goal.name)?;
            if let Some(purchase) = &goal.purchase {
                check_entry(tx, purchase, &goal.server, &[3, 11])?;
            }
            let main = goal.main && !goal.archived && goal.purchase.is_none();
            if main {
                tx.execute(
                    "UPDATE goals SET primary_goal=0 WHERE server=?1 AND id<>?2 AND primary_goal=1",
                    params![goal.server, id],
                )?;
            }
            tx.execute(
                "INSERT INTO goals(id,server,name,price,created,purchase_entry,description,category,priority,
                 primary_goal,desired_date,archived,completed_at,is_public,public_photo)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name,price=excluded.price,purchase_entry=excluded.purchase_entry,
                 description=excluded.description,category=excluded.category,priority=excluded.priority,
                 primary_goal=excluded.primary_goal,desired_date=excluded.desired_date,archived=excluded.archived,
                 completed_at=excluded.completed_at,is_public=excluded.is_public,public_photo=excluded.public_photo
                 WHERE goals.server=excluded.server",
                params![id,goal.server,goal.name,amount(&goal.price)?,goal.created,goal.purchase,goal.description,
                    goal.category,goal.priority,main,goal.desired_date,goal.archived,goal.completed_at,
                    goal.is_public,goal.is_public && goal.public_photo],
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
                "INSERT INTO trades(id,server,title,purchase,sale,removed,version,details)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
                 ON CONFLICT(id) DO UPDATE SET title=excluded.title,purchase=excluded.purchase,sale=excluded.sale
                 ,removed=excluded.removed,version=MAX(trades.version+1,excluded.version),details=excluded.details
                 WHERE trades.server=excluded.server",
                params![id, trade.server, trade.title, trade.purchase, trade.sale,trade.removed,trade.version,
                    trade.details.encoded()?],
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
                    "INSERT INTO trade_costs(trade,entry,imported) VALUES (?1,?2,?3)",
                    params![id, entry, trade.imported_costs.contains(entry)],
                )?;
            }
            changed
        }
        "farmTrips" => {
            let trip:FarmTripData=serde_json::from_value(value).map_err(|_|CloudError::InvalidResponse)?;
            let payout=amount(&trip.payout)?;
            if trip.observed_at<0||!(1..=10_000_000).contains(&trip.distance_m)||!(1..=86400).contains(&trip.duration_s)
                ||trip.fuel_ml.is_some_and(|fuel|!(0..=10_000_000).contains(&fuel))||payout<0||trip.cargo.chars().count()>128{
                return Err(CloudError::InvalidResponse);
            }
            let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM farm_sessions WHERE id=?1 AND server=?2 AND started<=?3)",
                params![trip.session,trip.server,trip.observed_at],|row|row.get(0))?;
            if !valid{return Err(CloudError::InvalidResponse);}
            tx.execute("INSERT INTO farm_trips(id,session,observed_at,distance_m,duration_s,fuel_ml,payout,cargo)
                VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
                ON CONFLICT(id) DO UPDATE SET observed_at=excluded.observed_at,distance_m=excluded.distance_m,
                duration_s=excluded.duration_s,fuel_ml=excluded.fuel_ml,payout=excluded.payout,cargo=excluded.cargo
                WHERE farm_trips.session=excluded.session",
                params![id,trip.session,trip.observed_at,trip.distance_m,trip.duration_s,trip.fuel_ml,payout,trip.cargo])?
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

fn default_priority() -> u8 {
    1
}

fn initial_trade_version() -> i64 {
    1
}
