use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::cloud::{Batch, Change, CloudError, Push, Result};
use crate::{domain_sync, photos, Error, Ledger};

#[derive(Clone, Serialize, Deserialize)]
struct Queued {
    generation: i64,
    change: Change,
}

#[derive(Serialize, Deserialize)]
struct AccountData {
    server: String,
    name: String,
    available: bool,
    archived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deposit: Option<domain_sync::DepositData>,
}

#[derive(Serialize, Deserialize)]
struct EntryData {
    server: String,
    kind: i64,
    amount: String,
    debit: Option<String>,
    credit: Option<String>,
    date: i64,
    category: String,
    comment: String,
    version: i64,
    #[serde(default)]
    voided: bool,
}

#[derive(Debug, Default, serde::Serialize)]
pub struct SyncStatus {
    pub pending: u64,
    pub conflicts: u64,
    pub blocked: u64,
    pub refreshed: bool,
    /// The server paginates a global log, including other owners' rows.
    /// A clean outgoing queue does not mean the incoming replay is finished.
    pub pull_pending: bool,
    pub pull_cursor: Option<u64>,
}

// The cursor and its completeness marker describe the same committed SQLite
// transaction. An interrupted replay or exhausted page budget stays pending.
fn record_pull_progress(tx:&Transaction<'_>,cursor:u64,more:bool)->Result<()> {
    if tx.execute("UPDATE cloud_identity SET cursor=?1 WHERE singleton=1",[cursor])?!=1 {
        return Err(CloudError::InvalidResponse);
    }
    tx.execute("INSERT INTO local_settings(key,value) VALUES('cloud_pull_pending',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [if more{"1"}else{"0"}])?;
    Ok(())
}

impl Ledger {
    pub fn drive_finance_key(&self) -> Result<(Uuid, zeroize::Zeroizing<[u8; 32]>)> {
        use sha2::{Digest, Sha256};
        let auth = self.cloud_credentials()?.ok_or(CloudError::Unauthorized)?;
        let owner = auth.profile.owner.ok_or(CloudError::Unauthorized)?;
        let mut digest = Sha256::new();
        digest.update(b"NEXORA Drive finance journal v1\0");
        digest.update(owner.as_bytes());
        digest.update(auth.secret.as_str().as_bytes());
        Ok((owner, zeroize::Zeroizing::new(digest.finalize().into())))
    }

    /// Apply committed finance records downloaded from the owner's Drive. Keep the Apps Script
    /// cursor untouched so that the normal sync can still fetch media and reconcile server state.
    pub fn apply_drive_finances(&mut self, owner: Uuid, batches: &[Batch]) -> Result<usize> {
        if self.cloud_profile()?.and_then(|profile| profile.owner) != Some(owner) {
            return Err(CloudError::ProfileAlreadyBound);
        }
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut previous = 0;
        let mut applied = 0;
        for batch in batches {
            if batch.revision <= previous {
                return Err(CloudError::InvalidResponse);
            }
            previous = batch.revision;
            let mut products = BTreeSet::new();
            for change in &batch.changes {
                if !matches!(change.entity.as_str(), "accounts" | "transactions" | "goals" | "trades" | "farmSessions" | "farmTrips" | "rentalAssets") {
                    continue;
                }
                let id = change.id.to_string();
                if batch.revision <= head(&tx, &change.entity, &id)? { continue; }
                let dirty: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM sync_queue WHERE entity=?1 AND id=?2)",
                    params![change.entity,id], |row| row.get(0))?;
                if dirty {
                    let payload=serde_json::to_string(change).map_err(|_| CloudError::InvalidResponse)?;
                    store_conflict(&tx,&change.entity,change.id,batch.revision,&payload)?;
                    continue;
                }
                products.extend(stock_key(change));
                apply(&tx,change,batch.revision)?;
                applied+=1;
            }
            verify_pulled_stock(&tx,products)?;
        }
        tx.commit()?;
        Ok(applied)
    }

    pub fn capture_drive_finances(&self, max_pages: usize) -> Result<(u64, Vec<Batch>)> {
        let auth = self.cloud_credentials()?.ok_or(CloudError::Unauthorized)?;
        let owner = auth.profile.owner.ok_or(CloudError::Unauthorized)?;
        let api = self.cloud_api(&auth.profile.endpoint)?;
        let remote = api.authenticate_owner(&auth.profile.nickname,&auth.secret,owner)?;
        if remote.owner != owner { return Err(CloudError::Unauthorized); }
        let mut cursor=0;
        let mut complete=Vec::new();
        for _ in 0..max_pages {
            let page=api.pull(&remote.nickname,&auth.secret,cursor)?;
            let mut previous=cursor;
            if page.cursor<cursor || (page.more && page.cursor==cursor) { return Err(CloudError::InvalidResponse); }
            for mut batch in page.batches {
                if batch.revision<=previous || batch.revision>page.cursor { return Err(CloudError::InvalidResponse); }
                previous=batch.revision;
                batch.changes.retain(|change| matches!(change.entity.as_str(), "accounts" | "transactions" | "goals" | "trades" | "farmSessions" | "farmTrips" | "rentalAssets"));
                if !batch.changes.is_empty() { complete.push(batch); }
            }
            cursor=page.cursor;
            if !page.more { return Ok((cursor,complete)); }
        }
        Err(CloudError::Quota)
    }

    pub fn sync_status(&self) -> Result<SyncStatus> {
        let (pending, blocked, conflicts, rejected): (u64, u64, u64, u64) = self.db.query_row(
            "SELECT (SELECT COUNT(*) FROM sync_queue),
                    (SELECT COUNT(*) FROM sync_queue q JOIN sync_conflicts c USING(entity,id)),
                    (SELECT COUNT(*) FROM sync_conflicts),
                    (SELECT COUNT(*) FROM stock_sync_rejections WHERE dismissed=0)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?;
        let (pull_cursor,pull_marker):(Option<u64>,Option<String>)=self.db.query_row(
            "SELECT (SELECT cursor FROM cloud_identity WHERE singleton=1),
                    (SELECT value FROM local_settings WHERE key='cloud_pull_pending')",
            [],|row|Ok((row.get(0)?,row.get(1)?)))?;
        Ok(SyncStatus {
            pending,
            conflicts: conflicts + rejected,
            blocked,
            refreshed: false,
            // Old databases lack the marker and have not yet proven that a
            // pull reached the end. Establish it only after a real sync.
            pull_pending:pull_cursor.is_some()&&pull_marker.as_deref()!=Some("0"),
            pull_cursor,
        })
    }

    pub fn sync_once(&mut self) -> Result<SyncStatus> {
        let Some(auth) = self.cloud_credentials()? else {
            return self.sync_status();
        };
        // Do not retain an earlier complete receipt through a failed/new
        // network attempt. Each successfully applied page updates this marker.
        self.set_local_setting("cloud_pull_pending","1")?;
        let api = self.cloud_api(&auth.profile.endpoint)?;
        let auth = if self.resume_cloud_key_change(&api, &auth)? {
            self.cloud_credentials()?.ok_or(CloudError::Credential)?
        } else {
            auth
        };
        let profile = &auth.profile;
        let identity = self.verify_cloud(&api, &auth)?;
        self.synchronize_profile_server(&api, &auth, &identity)?;
        if identity.static_locking {
            let active=self.cloud_profile()?.map(|profile|profile.server).unwrap_or_else(||identity.server.clone());
            self.sync_pending_static(&api,&auth,&active)?;
        }
        let nick = &identity.nickname;
        let mut refreshed = false;

        for _ in 0..4 {
            let Some((id, pending)) = self.pending_batch(identity.rental_sync,identity.farm_trip_sync)? else {
                break;
            };
            let changes: Vec<_> = pending.iter().map(|queued| queued.change.clone()).collect();
            if changes.first().is_some_and(|row| is_photo(&row.entity)) {
                let upload = (|| -> Result<()> {
                    let root = self.root.as_ref().ok_or(CloudError::InvalidResponse)?;
                    for change in &changes {
                        if let Some(photo) = photo_ref(change)? {
                            let id = photo.media_id.ok_or(CloudError::InvalidResponse)?;
                            api.put_image(
                                nick,
                                &auth.secret,
                                id,
                                &photos::jpeg_for_cloud(root, id)?,
                            )?;
                        }
                    }
                    Ok(())
                })();
                if let Err(error) = upload {
                    self.db
                        .execute("DELETE FROM sync_pending WHERE id=?1", [id.to_string()])?;
                    return Err(error);
                }
            }
            let reply = match api.push(nick, &auth.secret, id, &changes) {
                Err(CloudError::StockConflict) => {
                    self.reject_stock_batch(id, &pending)?;
                    refreshed = true;
                    continue;
                }
                other => other?,
            };
            match reply {
                Push::Applied(revision) => self.ack_cloud_batch(id, &pending, revision)?,
                Push::Conflicts(conflicts) => {
                    if conflicts.is_empty()
                        || !conflicts.iter().all(|conflict| {
                            changes.iter().any(|change| {
                                change.id == conflict.proposed.id
                                    && change.entity == conflict.proposed.entity
                            })
                        })
                    {
                        return Err(CloudError::InvalidResponse);
                    }
                    let tx = self
                        .db
                        .transaction_with_behavior(TransactionBehavior::Immediate)?;
                    for conflict in conflicts {
                        let proposed = conflict.proposed;
                        let (revision, remote) = match conflict.existing {
                            Some(existing)
                                if existing.change.entity == proposed.entity
                                    && existing.change.id == proposed.id =>
                            {
                                (
                                    existing.revision,
                                    serde_json::to_string(&existing.change)
                                        .map_err(|_| CloudError::InvalidResponse)?,
                                )
                            }
                            Some(_) => return Err(CloudError::InvalidResponse),
                            None => (0, "null".to_owned()),
                        };
                        store_conflict(&tx, &proposed.entity, proposed.id, revision, &remote)?;
                    }
                    tx.execute("DELETE FROM sync_pending WHERE id=?1", [id.to_string()])?;
                    tx.commit()?;
                }
            }
        }

        let rental_replay=identity.rental_sync&&self.local_setting("cloud_rental_replay")?.as_deref()!=Some("1");
        let trip_replay=identity.farm_trip_sync&&self.local_setting("cloud_farm_trip_replay")?.as_deref()!=Some("1");
        let mut cursor = if rental_replay||trip_replay {
            // A legacy client could advance past rental-only rows. Preserve per-entity heads.
            let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute("UPDATE cloud_identity SET cursor=0 WHERE singleton=1", [])?;
            if rental_replay {tx.execute(
                "INSERT INTO local_settings(key,value) VALUES ('cloud_rental_replay','1')
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [],
            )?;}
            if trip_replay {
                tx.execute("INSERT INTO local_settings(key,value) VALUES('cloud_farm_trip_replay','1') ON CONFLICT(key) DO UPDATE SET value=excluded.value",[])?;
            }
            tx.commit()?;
            0
        } else {
            profile.cursor
        };
        for _ in 0..4 {
            let page = api.pull(nick, &auth.secret, cursor)?;
            if page.cursor < cursor || (page.more && page.cursor == cursor) {
                return Err(CloudError::InvalidResponse);
            }
            for batch in &page.batches {
                for change in &batch.changes {
                    if let Some(photo) = photo_ref(change)? {
                        if batch.revision <= head(&self.db, &change.entity, &change.id.to_string())? {
                            continue;
                        }
                        let root = self.root.as_ref().ok_or(CloudError::InvalidResponse)?;
                        let id = photo.media_id.ok_or(CloudError::InvalidResponse)?;
                        if !photos::downloaded(root, id) {
                            let bytes = api.get_image(nick, &auth.secret, id)?;
                            photos::save_download(root, id, &bytes)?;
                        }
                    }
                }
            }
            let tx = self
                .db
                .transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mut previous_revision = cursor;
            for batch in page.batches {
                if batch.revision <= previous_revision || batch.revision > page.cursor {
                    return Err(CloudError::InvalidResponse);
                }
                previous_revision = batch.revision;
                let mut products = BTreeSet::new();
                for change in batch.changes {
                    let id = change.id.to_string();
                    let head = head(&tx, &change.entity, &id)?;
                    if batch.revision <= head {
                        continue;
                    }
                    let dirty: bool = tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sync_queue WHERE entity=?1 AND id=?2)",
                        params![change.entity, id],
                        |row| row.get(0),
                    )?;
                    if dirty {
                        let payload = serde_json::to_string(&change)
                            .map_err(|_| CloudError::InvalidResponse)?;
                        store_conflict(&tx, &change.entity, change.id, batch.revision, &payload)?;
                        continue;
                    }
                    products.extend(stock_key(&change));
                    apply(&tx, &change, batch.revision)?;
                    refreshed = true;
                }
                verify_pulled_stock(&tx, products)?;
            }
            record_pull_progress(&tx,page.cursor,page.more)?;
            tx.commit()?;
            cursor = page.cursor;
            if !page.more {
                break;
            }
        }
        let mut status = self.sync_status()?;
        status.refreshed = refreshed;
        Ok(status)
    }

    fn pending_batch(&mut self, rental_sync: bool, farm_trip_sync:bool) -> Result<Option<(Uuid, Vec<Queued>)>> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let pending: Option<(String, String)> = tx
            .query_row(
                "SELECT id,payload FROM sync_pending WHERE singleton=1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((id, payload)) = pending {
            let queued: Vec<Queued> = serde_json::from_str(&payload).map_err(|_| CloudError::InvalidResponse)?;
            if queued.iter().any(|row|(!rental_sync&&is_rental(&row.change.entity))||(!farm_trip_sync&&row.change.entity=="farmTrips")) {
                return Ok(None);
            }
            return Ok(Some((
                Uuid::parse_str(&id).map_err(|_| CloudError::InvalidResponse)?,
                queued,
            )));
        }
        let mut queued = Vec::new();
        let mut bytes = 0;
        {
            let mut statement = tx.prepare(
                "SELECT q.entity,q.id,q.generation,COALESCE(h.revision,0)
                 FROM sync_queue q LEFT JOIN sync_heads h ON h.entity=q.entity AND h.id=q.id
                 LEFT JOIN sync_conflicts c ON c.entity=q.entity AND c.id=q.id
                 LEFT JOIN entries e ON q.entity='transactions' AND e.id=q.id
                 WHERE c.id IS NULL AND (?1 OR q.entity NOT IN ('rentalAssets','rentalPhotos'))
                   AND (?2 OR q.entity<>'farmTrips')
                   AND (q.entity<>'farmTrips' OR EXISTS(
                        SELECT 1 FROM farm_trips t JOIN sync_heads h ON h.id=t.session AND h.entity='farmSessions' WHERE t.id=q.id))
                   AND (q.entity<>'rentalPhotos' OR EXISTS(
                         SELECT 1 FROM sync_heads WHERE entity='rentalAssets' AND id=q.id))
                 ORDER BY CASE WHEN q.entity='accounts' THEN 1 WHEN q.entity='transactions' THEN 2
                               WHEN q.entity IN ('images','rentalPhotos') THEN 4 ELSE 3 END,
                    q.entity,e.date,q.id LIMIT 50",
            )?;
            let mut rows = statement.query([rental_sync,farm_trip_sync])?;
            while let Some(row) = rows.next()? {
                let entity: String = row.get(0)?;
                let id: String = row.get(1)?;
                if queued.first().is_some_and(|first: &Queued| {
                    is_photo(&first.change.entity) != is_photo(&entity)
                }) {
                    break;
                }
                let (deleted, data) = snapshot(&tx, &entity, &id)?;
                let change = Change {
                    id: Uuid::parse_str(&id).map_err(|_| CloudError::InvalidResponse)?,
                    entity,
                    base: row.get(3)?,
                    deleted,
                    data: Some(data),
                };
                if let Some(first) = queued.first() {
                    let product = stock_key(&change);
                    if product != stock_key(&first.change)
                        || (product.is_some() && stock_kind(&change) != stock_kind(&first.change))
                    {
                        break;
                    }
                }
                let size = serde_json::to_vec(&change)
                    .map_err(|_| CloudError::InvalidResponse)?
                    .len();
                if size > 27_000 {
                    return Err(CloudError::Rejected);
                }
                if bytes + size > 28_000 {
                    break;
                }
                bytes += size;
                queued.push(Queued {
                    change,
                    generation: row.get(2)?,
                });
            }
        }
        if queued.is_empty() {
            return Ok(None);
        }
        let id = Uuid::new_v4();
        tx.execute(
            "INSERT INTO sync_pending(singleton,id,payload) VALUES (1,?1,?2)",
            params![
                id.to_string(),
                serde_json::to_string(&queued).map_err(|_| CloudError::InvalidResponse)?
            ],
        )?;
        tx.commit()?;
        Ok(Some((id, queued)))
    }

    fn reject_stock_batch(&mut self, batch: Uuid, rejected: &[Queued]) -> Result<()> {
        let keys: BTreeSet<_> = rejected
            .iter()
            .filter_map(|row| stock_key(&row.change))
            .collect();
        if keys.is_empty() {
            return Err(CloudError::InvalidResponse);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let contains_sale = rejected
            .iter()
            .any(|row| stock_kind(&row.change) == Some(5));
        let rejected_ids = rejected
            .iter()
            .filter(|row| !contains_sale || stock_kind(&row.change) == Some(5))
            .map(|row| row.change.id)
            .collect();
        quarantine_stock(&tx, &keys, &rejected_ids)?;
        tx.execute("DELETE FROM sync_pending WHERE id=?1", [batch.to_string()])?;
        tx.commit()?;
        Ok(())
    }

    pub fn stock_sync_rejections(&self) -> Result<Vec<(String, String, i64)>> {
        let mut query = self.db.prepare(
            "SELECT e.id,e.category,e.comment,e.amount,e.server FROM stock_sync_rejections r
             JOIN entries e ON e.id=r.entry WHERE r.dismissed=0 ORDER BY r.rejected_at DESC,e.id",
        )?;
        let rows = query.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        rows.map(|row| {
            let (id, category, comment, amount, server) = row?;
            let description = self
                .stock_history_description(&server, &category, &comment)
                .unwrap_or(category);
            Ok((id, description, amount))
        })
        .collect()
    }

    pub fn dismiss_stock_sync_rejection(&self, entry: &str) -> Result<()> {
        self.db.execute(
            "UPDATE stock_sync_rejections SET dismissed=1 WHERE entry=?1",
            [entry],
        )?;
        Ok(())
    }

    fn ack_cloud_batch(&mut self, batch: Uuid, queued: &[Queued], revision: u64) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for row in queued {
            if revision <= row.change.base {
                return Err(CloudError::InvalidResponse);
            }
            let id = row.change.id.to_string();
            record_head(&tx, &row.change.entity, &id, revision)?;
            let removed = tx.execute(
                "DELETE FROM sync_queue WHERE entity=?1 AND id=?2 AND generation=?3",
                params![row.change.entity, id, row.generation],
            )?;
            if removed == 1 && row.change.entity == "transactions" {
                tx.execute("DELETE FROM outbox WHERE entry_id=?1", [&id])?;
            }
        }
        tx.execute("DELETE FROM sync_pending WHERE id=?1", [batch.to_string()])?;
        tx.commit()?;
        Ok(())
    }

    pub fn cloud_conflicts(&self) -> Result<Vec<CloudConflict>> {
        let mut statement = self
            .db
            .prepare("SELECT entity,id,revision,remote FROM sync_conflicts ORDER BY entity,id")?;
        let rows = statement.query_map([], |row| {
            Ok(CloudConflict {
                entity: row.get(0)?,
                id: row.get(1)?,
                revision: row.get(2)?,
                remote: row.get(3)?,
                local: String::new(),
            })
        })?;
        let mut conflicts = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        for conflict in &mut conflicts {
            let (deleted, data) = snapshot(&self.db, &conflict.entity, &conflict.id)?;
            conflict.local = serde_json::to_string_pretty(&serde_json::json!({
                "deleted": deleted,
                "data": data
            }))
            .map_err(|_| CloudError::InvalidResponse)?;
        }
        Ok(conflicts)
    }

    pub fn resolve_cloud_conflict(
        &mut self,
        conflict: &CloudConflict,
        keep_local: bool,
    ) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let remote: String = tx
            .query_row(
                "SELECT remote FROM sync_conflicts WHERE entity=?1 AND id=?2 AND revision=?3",
                params![conflict.entity, conflict.id, conflict.revision],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(CloudError::Conflict)?;
        if keep_local {
            record_head(&tx, &conflict.entity, &conflict.id, conflict.revision)?;
        } else {
            let entry: Change = serde_json::from_str(&remote).map_err(|_| CloudError::Rejected)?;
            apply(&tx, &entry, conflict.revision)?;
        }
        tx.execute(
            "DELETE FROM sync_conflicts WHERE entity=?1 AND id=?2",
            params![conflict.entity, conflict.id],
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn verify_pulled_stock(tx: &Transaction<'_>, products: BTreeSet<(String, Uuid)>) -> Result<()> {
    for (server, product) in products {
        if crate::inventory::check_product(tx, &server, product).is_err() {
            quarantine_stock(
                tx,
                &BTreeSet::from([(server.clone(), product)]),
                &BTreeSet::new(),
            )?;
            crate::inventory::check_product(tx, &server, product)?;
        }
    }
    Ok(())
}

fn quarantine_stock(
    tx: &Transaction<'_>,
    keys: &BTreeSet<(String, Uuid)>,
    rejected: &BTreeSet<Uuid>,
) -> Result<()> {
    let queued = {
        let mut query = tx.prepare(
            "SELECT e.id FROM entries e JOIN sync_queue q ON q.id=e.id AND q.entity='transactions'
                 LEFT JOIN sync_heads h ON h.id=e.id AND h.entity='transactions'
                 WHERE h.id IS NULL AND e.voided=0 AND
                   ((e.kind=4 AND e.category=?1) OR (e.kind=5 AND e.category=?2))
                 ORDER BY e.kind DESC,e.date DESC,e.id",
        )?;
        let rows = query.query_map(
            [crate::inventory::LOT_PURCHASE, crate::inventory::LOT_SALE],
            |row| row.get::<_, String>(0),
        )?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    for id in queued {
        let (_, data) = snapshot(tx, "transactions", &id)?;
        let mut operation = Change {
            entity: "transactions".into(),
            id: Uuid::parse_str(&id).map_err(|_| CloudError::InvalidResponse)?,
            deleted: false,
            base: 0,
            data: Some(data),
        };
        if !stock_key(&operation).is_some_and(|key| keys.contains(&key)) {
            continue;
        }
        let was_rejected = rejected.contains(&operation.id);
        let sale = operation
            .data
            .as_ref()
            .and_then(|data| data["kind"].as_i64())
            == Some(5);
        if !was_rejected && !sale {
            continue;
        }
        let payload = serde_json::to_string(&operation).map_err(|_| CloudError::InvalidResponse)?;
        tx.execute(
            "INSERT INTO stock_sync_rejections(entry,payload) VALUES (?1,?2)",
            params![id, payload],
        )?;
        operation.deleted = true;
        apply_entry(tx, &operation, &id)?;
        tx.execute("DELETE FROM outbox WHERE entry_id=?1", [&id])?;
        tx.execute(
            "DELETE FROM sync_queue WHERE entity='transactions' AND id=?1",
            [&id],
        )?;
    }
    Ok(())
}

fn stock_kind(change: &Change) -> Option<i64> {
    change.data.as_ref()?["kind"].as_i64()
}

fn stock_key(change: &Change) -> Option<(String, Uuid)> {
    if change.entity != "transactions" || change.deleted {
        return None;
    }
    let data = change.data.as_ref()?;
    let category = data["category"].as_str()?;
    if !matches!(
        (data["kind"].as_i64(), category),
        (Some(4), crate::inventory::LOT_PURCHASE) | (Some(5), crate::inventory::LOT_SALE)
    ) {
        return None;
    }
    let meta: serde_json::Value = serde_json::from_str(data["comment"].as_str()?).ok()?;
    Some((
        data["server"].as_str()?.to_owned(),
        Uuid::parse_str(meta["product"].as_str()?).ok()?,
    ))
}

#[derive(serde::Serialize)]
pub struct CloudConflict {
    pub entity: String,
    pub id: String,
    pub revision: u64,
    pub remote: String,
    pub local: String,
}

fn snapshot(tx: &Connection, entity: &str, id: &str) -> Result<(bool, serde_json::Value)> {
    let (deleted, data) = match entity {
        "accounts" => {
            let mut data = tx.query_row(
                "SELECT server,name,available,archived FROM accounts WHERE id=?1",
                [id],
                |row| {
                    Ok(AccountData {
                        server: row.get(0)?,
                        name: row.get(1)?,
                        available: row.get(2)?,
                        archived: row.get(3)?,
                        deposit: None,
                    })
                },
            )?;
            data.deposit = domain_sync::deposit_snapshot(tx, id)?;
            (false, serde_json::to_value(data))
        }
        "transactions" => {
            let data = tx.query_row(
                "SELECT server,kind,amount,debit,credit,date,category,comment,version,voided FROM entries WHERE id=?1",
                [id], |row| Ok(EntryData {
                    server: row.get(0)?, kind: row.get(1)?, amount: row.get::<_, i64>(2)?.to_string(),
                    debit: row.get(3)?, credit: row.get(4)?, date: row.get(5)?,
                    category: row.get(6)?, comment: row.get(7)?, version: row.get(8)?, voided: row.get(9)?,
                }),
            )?;
            (false, serde_json::to_value(data))
        }
        "images" | "rentalPhotos" => {
            let photo = photos::ref_snapshot(tx, id, entity == "rentalPhotos")?;
            (photo.media_id.is_none(), serde_json::to_value(photo))
        }
        _ => return domain_sync::snapshot(tx, entity, id).map(|value| (false, value)),
    };
    Ok((deleted, data.map_err(|_| CloudError::InvalidResponse)?))
}

fn head(tx: &Connection, entity: &str, id: &str) -> Result<u64> {
    Ok(tx
        .query_row(
            "SELECT revision FROM sync_heads WHERE entity=?1 AND id=?2",
            params![entity, id],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

fn record_head(tx: &Transaction<'_>, entity: &str, id: &str, revision: u64) -> Result<()> {
    tx.execute(
        "INSERT INTO sync_heads(entity,id,revision) VALUES (?1,?2,?3)
         ON CONFLICT(entity,id) DO UPDATE SET revision=excluded.revision",
        params![entity, id, revision],
    )?;
    Ok(())
}

fn store_conflict(
    tx: &Transaction<'_>,
    entity: &str,
    id: Uuid,
    revision: u64,
    remote: &str,
) -> Result<()> {
    tx.execute(
        "INSERT INTO sync_conflicts(entity,id,revision,remote) VALUES (?1,?2,?3,?4)
         ON CONFLICT(entity,id) DO UPDATE SET revision=excluded.revision,remote=excluded.remote
         WHERE excluded.revision>=sync_conflicts.revision",
        params![entity, id.to_string(), revision, remote],
    )?;
    Ok(())
}

fn apply(tx: &Transaction<'_>, change: &Change, revision: u64) -> Result<()> {
    let id = change.id.to_string();
    match change.entity.as_str() {
        "accounts" if !change.deleted => {
            let account: AccountData =
                serde_json::from_value(change.data.clone().ok_or(CloudError::InvalidResponse)?)
                    .map_err(|_| CloudError::InvalidResponse)?;
            if account.server.is_empty() || account.name.is_empty() {
                return Err(CloudError::InvalidResponse);
            }
            let changed = tx.execute(
                "INSERT INTO accounts(id,server,name,available,archived) VALUES (?1,?2,?3,?4,?5)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name,available=excluded.available,
                 archived=excluded.archived WHERE accounts.server=excluded.server",
                params![
                    id,
                    account.server,
                    account.name,
                    account.available,
                    account.archived
                ],
            )?;
            if changed != 1 {
                return Err(CloudError::InvalidResponse);
            }
            if let Some(deposit) = account.deposit {
                domain_sync::apply_deposit(tx, &id, deposit)?;
            }
        }
        "transactions" => apply_entry(tx, change, &id)?,
        "images" | "rentalPhotos" => photos::apply_ref(tx, &id, photo_ref(change)?, change.entity == "rentalPhotos")?,
        _ if !change.deleted => domain_sync::apply(
            tx,
            &change.entity,
            &id,
            change.data.clone().ok_or(CloudError::InvalidResponse)?,
        )?,
        _ => return Err(CloudError::InvalidResponse),
    }
    record_head(tx, &change.entity, &id, revision)?;
    tx.execute(
        "DELETE FROM sync_queue WHERE entity=?1 AND id=?2",
        params![change.entity, id],
    )?;
    if change.entity == "transactions" {
        tx.execute("DELETE FROM outbox WHERE entry_id=?1", [&id])?;
    }
    Ok(())
}

fn photo_ref(change: &Change) -> Result<Option<photos::PhotoRef>> {
    if !is_photo(&change.entity) || change.deleted {
        return Ok(None);
    }
    serde_json::from_value(change.data.clone().ok_or(CloudError::InvalidResponse)?)
        .map(Some)
        .map_err(|_| CloudError::InvalidResponse)
}

fn is_photo(entity: &str) -> bool {
    matches!(entity, "images" | "rentalPhotos")
}

fn is_rental(entity: &str) -> bool {
    matches!(entity, "rentalAssets" | "rentalPhotos")
}

#[cfg(test)]
#[test]
fn clean_outgoing_queue_is_not_complete_while_global_pull_has_more_pages()->Result<()> {
    let mut db=Ledger::open(":memory:")?;
    let owner=Uuid::new_v4();
    db.db.execute("INSERT INTO cloud_identity(singleton,endpoint,nickname,server,secret,owner) VALUES(1,'https://script.google.com/macros/s/test/exec','QA_Test','Phoenix',x'01',?1)",[owner.to_string()])?;
    let initial=db.sync_status()?;
    assert_eq!(initial.pending,0);
    assert!(initial.pull_pending,"an old database has no completed-pull marker");
    assert_eq!(initial.pull_cursor,Some(0));
    // Simulate the fourth global page; other owners' rows still consume
    // cursor positions and no outgoing queue is necessary to be behind.
    {
        let tx=db.db.transaction()?;
        record_pull_progress(&tx,120,true)?;
        tx.commit()?;
    }
    let partial=db.sync_status()?;
    assert_eq!((partial.pending,partial.conflicts,partial.blocked),(0,0,0));
    assert!(partial.pull_pending);
    assert_eq!(partial.pull_cursor,Some(120));
    {
        let tx=db.db.transaction()?;
        record_pull_progress(&tx,121,false)?;
        tx.rollback()?;
    }
    assert!(db.sync_status()?.pull_pending);
    assert_eq!(db.sync_status()?.pull_cursor,Some(120));
    {
        let tx=db.db.transaction()?;
        record_pull_progress(&tx,150,false)?;
        tx.commit()?;
    }
    assert!(!db.sync_status()?.pull_pending);
    assert_eq!(db.sync_status()?.pull_cursor,Some(150));
    db.set_local_setting("cloud_pull_pending","1")?;
    assert!(db.sync_status()?.pull_pending,"a new/failed pull cannot retain a stale receipt");
    Ok(())
}

#[cfg(test)]
#[test]
fn drive_replay_is_atomic_profile_scoped_and_does_not_advance_apps_script_cursor() -> Result<()> {
    let mut db=Ledger::open(":memory:")?;
    let owner=Uuid::new_v4();
    db.db.execute("INSERT INTO cloud_identity(singleton,endpoint,nickname,server,secret,owner) VALUES(1,'https://script.google.com/macros/s/test/exec','QA_Test','Phoenix',x'01',?1)",[owner.to_string()])?;
    let account=Uuid::new_v4();
    let batch=|revision|Batch{revision,batch:Uuid::new_v4(),changes:vec![Change{
        entity:"accounts".into(),id:account,base:0,deleted:false,data:Some(serde_json::json!({"server":"Phoenix","name":"QA Drive","available":true,"archived":false})),
    }]};
    assert!(db.apply_drive_finances(Uuid::new_v4(),&[batch(9)]).is_err());
    assert!(db.apply_drive_finances(owner,&[batch(9),batch(7)]).is_err());
    assert!(db.accounts("Phoenix")?.is_empty());
    assert_eq!(db.apply_drive_finances(owner,&[batch(9)])?,1);
    assert_eq!(db.apply_drive_finances(owner,&[batch(9)])?,0);
    assert_eq!(db.accounts("Phoenix")?[0].name,"QA Drive");
    assert_eq!(db.cloud_profile()?.unwrap().cursor,0);
    Ok(())
}

#[cfg(test)]
#[test]
fn rental_asset_precedes_its_photo_and_deletion_replays() -> Result<()> {
    let mut sender = Ledger::open(":memory:")?;
    let mut receiver = Ledger::open(":memory:")?;
    let asset = sender.add_rental_asset("QA", "Garage", "Property", 250_000)?;
    let media = Uuid::new_v4();
    sender.db.execute(
        "INSERT INTO rental_photos(asset,media_id) VALUES (?1,?2)",
        params![asset, media.to_string()],
    )?;
    assert!(sender.pending_batch(false,false)?.is_none());
    let mut replay = |sender: &mut Ledger, expected: &str, revision| -> Result<()> {
        let (id, batch) = sender.pending_batch(true,true)?.expect("batch");
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].change.entity, expected);
        let tx = receiver.db.transaction()?;
        apply(&tx, &batch[0].change, revision)?;
        tx.commit()?;
        sender.ack_cloud_batch(id, &batch, revision)
    };
    replay(&mut sender, "rentalAssets", 1)?;
    replay(&mut sender, "rentalPhotos", 2)?;
    sender.db.execute("DELETE FROM rental_photos WHERE asset=?1", [&asset])?;
    replay(&mut sender, "rentalPhotos", 3)?;
    assert_eq!(receiver.rental_assets("QA")?[0].value, 250_000);
    assert_eq!(receiver.photo_id("QA", "rental", &asset)?, None);
    assert_eq!(receiver.sync_status()?.pending, 0);
    Ok(())
}

fn apply_entry(tx: &Transaction<'_>, change: &Change, id: &str) -> Result<()> {
    let previous = tx
        .query_row(
            "SELECT server,amount,debit,credit,voided FROM entries WHERE id=?1",
            [id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, bool>(4)?,
                ))
            },
        )
        .optional()?;
    let new: Option<EntryData> = if change.deleted {
        None
    } else {
        Some(
            serde_json::from_value(change.data.clone().ok_or(CloudError::InvalidResponse)?)
                .map_err(|_| CloudError::InvalidResponse)?,
        )
    };
    let server = match (&previous, &new) {
        (Some(row), Some(data)) if row.0 != data.server => return Err(CloudError::InvalidResponse),
        (_, Some(data)) => &data.server,
        (Some(row), _) => &row.0,
        (None, None) => return Ok(()),
    };
    let mut moves = BTreeMap::<&str, i128>::new();
    if let Some((_, amount, debit, credit, false)) = &previous {
        track(
            &mut moves,
            debit.as_deref(),
            credit.as_deref(),
            -i128::from(*amount),
        );
    }
    let mut amount = 0_i64;
    if let Some(data) = &new {
        amount = data
            .amount
            .parse()
            .map_err(|_| CloudError::InvalidResponse)?;
        let shape = (data.debit.is_some(), data.credit.is_some());
        let valid = match data.kind {
            1 | 2 | 5 | 9 => shape == (false, true),
            3 | 4 | 11 => shape == (true, false),
            6..=8 => shape == (true, true),
            10 => shape.0 ^ shape.1,
            _ => false,
        };
        if amount <= 0 || data.version <= 0 || data.debit == data.credit || !valid {
            return Err(CloudError::InvalidResponse);
        }
        if !data.voided {
            track(
                &mut moves,
                data.debit.as_deref(),
                data.credit.as_deref(),
                i128::from(amount),
            );
        }
    }
    for (account, delta) in moves {
        let balance: i64 = tx
            .query_row(
                "SELECT balance FROM accounts WHERE server=?1 AND id=?2",
                params![server, account],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::AccountUnavailable)?;
        let balance = i64::try_from(i128::from(balance) + delta).map_err(|_| Error::Overflow)?;
        tx.execute(
            "UPDATE accounts SET balance=?1 WHERE id=?2",
            params![balance, account],
        )?;
    }
    if previous.is_some() {
        tx.execute(
            "INSERT INTO entry_revisions(entry,version,amount,debit,credit,date,category,comment,voided)
             SELECT id,version,amount,debit,credit,date,category,comment,voided FROM entries WHERE id=?1
             ON CONFLICT(entry,version) DO NOTHING",
            [id],
        )?;
    }
    if let Some(data) = new {
        tx.execute(
            "INSERT INTO entries(id,server,kind,amount,debit,credit,date,category,comment,version,voided)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(id) DO UPDATE SET kind=excluded.kind,amount=excluded.amount,
             debit=excluded.debit,credit=excluded.credit,date=excluded.date,category=excluded.category,
             comment=excluded.comment,version=MAX(entries.version+1,excluded.version),
             modified=unixepoch(),voided=excluded.voided",
            params![id,data.server,data.kind,amount,data.debit,data.credit,data.date,data.category,data.comment,data.version,data.voided],
        )?;
    } else {
        tx.execute(
            "UPDATE entries SET voided=1,version=version+1,modified=unixepoch() WHERE id=?1",
            [id],
        )?;
    }
    Ok(())
}

fn track<'a>(
    moves: &mut BTreeMap<&'a str, i128>,
    debit: Option<&'a str>,
    credit: Option<&'a str>,
    amount: i128,
) {
    if let Some(debit) = debit {
        *moves.entry(debit).or_default() -= amount;
    }
    if let Some(credit) = credit {
        *moves.entry(credit).or_default() += amount;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, Kind};

    #[test]
    fn concurrent_stock_sales_preserve_the_loser_and_reconcile_without_double_credit() -> Result<()>
    {
        let mut first = Ledger::open(":memory:")?;
        let mut second = Ledger::open(":memory:")?;
        let bank = first.create_account("QA", "Банк", true)?;
        let mut operation = crate::StockOperation {
            id: Uuid::new_v4(),
            server: "QA",
            product: Uuid::new_v4(),
            account: &bank,
            units: 1,
            date: 100,
        };
        first.purchase_stock(&operation, "Диски", 400_000)?;
        for revision in 1..=2 {
            let (batch, pending) = first.pending_batch(true,true)?.unwrap();
            let tx = second.db.transaction()?;
            for item in &pending {
                apply(&tx, &item.change, revision)?;
            }
            tx.commit()?;
            first.ack_cloud_batch(batch, &pending, revision)?;
        }
        operation.date = 200;
        operation.id = Uuid::new_v4();
        first.sell_stock(&operation, 500_000, 100, 400_000, "")?;
        let (winner_batch, winner) = first.pending_batch(true,true)?.unwrap();
        operation.id = Uuid::new_v4();
        second.sell_stock(&operation, 550_000, 0, 400_000, "")?;
        let (loser_batch, loser) = second.pending_batch(true,true)?.unwrap();
        let bonus = Entry {
            id: Uuid::new_v4(),
            server: "QA",
            kind: Kind::Income,
            amount: 25_000,
            debit: None,
            credit: Some(&bank),
            date: 201,
            category: "",
            comment: "",
        };
        second.post(&bonus)?;
        assert_eq!(second.balance("QA", &bank)?, 175_000);
        second.reject_stock_batch(loser_batch, &loser)?;
        assert_eq!(second.balance("QA", &bank)?, -375_000);
        let conflicts = second.stock_sync_rejections()?;
        assert_eq!(conflicts.len(), 1);
        assert!(conflicts[0].1.contains("Диски"));
        assert_eq!(second.sync_status()?.blocked, 0);
        let (next, pending) = second.pending_batch(true,true)?.unwrap();
        assert_ne!(next, loser_batch);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].change.id, bonus.id);
        second.ack_cloud_batch(next, &pending, 4)?;
        first.ack_cloud_batch(winner_batch, &winner, 3)?;

        let tx = first.db.transaction()?;
        apply(&tx, &pending[0].change, 4)?;
        tx.commit()?;
        let tx = second.db.transaction()?;
        apply(&tx, &winner[0].change, 3)?;
        apply(&tx, &winner[0].change, 3)?;
        verify_pulled_stock(&tx, stock_key(&winner[0].change).into_iter().collect())?;
        tx.commit()?;
        assert_eq!(first.balance("QA", &bank)?, 120_000);
        assert_eq!(second.balance("QA", &bank)?, 120_000);
        assert_eq!(second.stock_products("QA")?[0].units, 0);
        assert_eq!(second.trade_projection("QA")?.profit, 95_000);
        second.dismiss_stock_sync_rejection(&conflicts[0].0)?;
        assert!(second.stock_sync_rejections()?.is_empty());
        let stored: i64 = second.db.query_row(
            "SELECT COUNT(*) FROM stock_sync_rejections WHERE dismissed=1 AND json_valid(payload)",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(stored, 1);
        Ok(())
    }

    #[test]
    fn acknowledge_preserves_concurrent_local_edit() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let bank = ledger.create_account("QA", "Банк", true)?;
        let entry = Entry {
            id: Uuid::new_v4(),
            server: "QA",
            kind: Kind::Income,
            amount: 500,
            debit: None,
            credit: Some(&bank),
            date: 0,
            category: "",
            comment: "",
        };
        ledger.post(&entry)?;
        let (batch, queued) = ledger.pending_batch(true,true)?.unwrap();
        ledger.revise_entry("QA", entry.id, 1, Some((750, "", "")))?;
        assert_eq!(ledger.pending_batch(true,true)?.unwrap().0, batch);
        ledger.ack_cloud_batch(batch, &queued, 1)?;
        assert_eq!(ledger.sync_status()?.pending, 1);
        let (_, next) = ledger.pending_batch(true,true)?.unwrap();
        assert_eq!(next[0].change.base, 1);
        assert_eq!(ledger.balance("QA", &bank)?, 750);
        Ok(())
    }

    #[test]
    fn restored_journal_reapplies_delta_instead_of_crediting_twice() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let account = Uuid::new_v4();
        let income = Uuid::new_v4();
        let mut change = Change {
            entity: "transactions".into(),
            id: income,
            base: 0,
            deleted: false,
            data: Some(
                serde_json::json!({ "server": "QA","kind": 2,"amount": "500","debit": null,
                "credit": account,"date": 0,"category": "","comment": "","version": 1 }),
            ),
        };
        let tx = ledger.db.transaction()?;
        apply(
            &tx,
            &Change {
                entity: "accounts".into(),
                id: account,
                base: 0,
                deleted: false,
                data: Some(
                    serde_json::json!({ "server": "QA","name": "Банк","available": true,"archived": false }),
                ),
            },
            1,
        )?;
        apply(&tx, &change, 1)?;
        apply(&tx, &change, 2)?;
        change.deleted = true;
        apply(&tx, &change, 3)?;
        apply(&tx, &change, 4)?;
        tx.commit()?;
        assert_eq!(ledger.balance("QA", &account.to_string())?, 0);
        assert_eq!(ledger.sync_status()?.pending, 0);
        Ok(())
    }
}

#[cfg(test)]
mod restoration_tests {
    use super::*;
    use crate::{DepositTerms, Entry, FarmState, Kind};
    use uuid::Uuid;

    #[test]
    fn restore_financial_relations_in_one_batch() -> Result<()> {
        let mut first = Ledger::open(":memory:")?;
        let bank = first.create_account("QA", "Банк", true)?;
        let deposit = first.open_deposit(
            "QA",
            "Вклад",
            false,
            DepositTerms {
                rate_bps: 100,
                period_days: 30,
                compound: true,
            },
            1,
        )?;
        let goal = first.create_goal("QA", "Цель", 900)?;
        let trade = Uuid::new_v4();
        first.purchase_item(Entry {
            id: trade,
            server: "QA",
            kind: Kind::InventoryPurchase,
            amount: 200,
            debit: Some(&bank),
            credit: None,
            date: 1,
            category: "",
            comment: "Товар",
        })?;
        let farm = first.start_farm("QA", &bank, "Работа", 1)?;
        let trip=crate::TripReport{distance_m:8000,duration_s:339,fuel_ml:Some(6000),payout:6472,cargo:"QA".into()};
        assert!(first.record_farm_trip("QA",&farm,2,&trip)?);
        assert!(!first.record_farm_trip("QA",&farm,3,&trip)?);
        first.post_farm_entry(
            &farm,
            &Entry {
                id: Uuid::new_v4(),
                server: "QA",
                kind: Kind::Income,
                amount: 500,
                debit: None,
                credit: Some(&bank),
                date: 2,
                category: "",
                comment: "",
            },
        )?;
        first.change_farm_state("QA", &farm, FarmState::Finished, 3601, Some(300))?;
        let (batch, queued) = first.pending_batch(true,true)?.unwrap();
        first.ack_cloud_batch(batch,&queued,1)?;

        let mut restored = Ledger::open(":memory:")?;
        let tx = restored.db.transaction()?;
        for row in queued {
            apply(&tx, &row.change, 1)?;
        }
        tx.commit()?;
        assert!(first.pending_batch(true,false)?.is_none());
        let (_,trips)=first.pending_batch(true,true)?.unwrap();
        assert_eq!(trips.len(),1);
        let tx=restored.db.transaction()?;
        apply(&tx,&trips[0].change,2)?;
        tx.commit()?;
        assert_eq!(restored.sync_status()?.pending, 0);
        assert_eq!(restored.balance("QA", &bank)?, 300);
        assert_eq!(restored.deposits("QA")?[0].account, deposit);
        assert_eq!(restored.goals("QA")?[0].id, goal);
        assert_eq!(restored.trades("QA")?[0].id, trade.to_string());
        assert_eq!(restored.farm_sessions("QA", 4000)?[0].hourly, Some(500));
        assert_eq!(restored.farm_sessions("QA",4000)?[0].trips[0].report,trip);
        Ok(())
    }
}
