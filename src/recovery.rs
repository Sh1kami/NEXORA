use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use rusqlite::{params, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    fs::OpenOptions,
    io::{Read, Write},
    path::Path,
};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::{
    cloud::{CloudError, Identity, Result, Secret},
    Ledger,
};

const MAGIC: &[u8; 8] = b"NEXORA01";
const HEADER: usize = 8 + 16 + 24;
const MAX_FILE: u64 = 16_384;

#[derive(Serialize, Deserialize)]
struct Data {
    endpoint: String,
    nickname: String,
    server: String,
    owner: Uuid,
    secret: String,
}

impl Drop for Data {
    fn drop(&mut self) {
        self.secret.zeroize();
    }
}

impl Ledger {
    pub fn save_cloud_recovery(&self, path: &Path) -> Result<Zeroizing<String>> {
        let (file, code) = self.cloud_recovery_bytes()?;
        let mut writer = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|_| CloudError::RecoveryIo)?;
        writer
            .write_all(&file)
            .and_then(|_| writer.sync_all())
            .map_err(|_| CloudError::RecoveryIo)?;
        Ok(code)
    }

    pub fn cloud_recovery_bytes(&self) -> Result<(Vec<u8>, Zeroizing<String>)> {
        self.recovery_bytes(false)
    }

    pub fn verified_cloud_recovery_bytes(&self) -> Result<(Vec<u8>, Zeroizing<String>)> {
        self.recovery_bytes(true)
    }

    fn recovery_bytes(&self, validate_remote: bool) -> Result<(Vec<u8>, Zeroizing<String>)> {
        if self.cloud_key_change_pending()? {
            return Err(CloudError::KeyChangePending);
        }
        let auth = self.cloud_credentials()?.ok_or(CloudError::Credential)?;
        let identity = auth.profile;
        let owner = identity.owner.ok_or(CloudError::Credential)?;
        let nickname = if validate_remote {
            let remote = self.cloud_api(&identity.endpoint)?.authenticate_owner(
                &identity.nickname,
                &auth.secret,
                owner,
            )?;
            if remote.owner != owner {
                return Err(CloudError::Unauthorized);
            }
            remote.nickname
        } else {
            identity.nickname
        };
        let data = Data {
            endpoint: identity.endpoint,
            nickname,
            server: identity.server,
            owner,
            secret: auth.secret.as_str().to_owned(),
        };
        let code = recovery_code()?;
        let file = seal(&data, &code)?;
        Ok((file, code))
    }

    pub fn restore_cloud_profile(&mut self, path: &Path, code: &str) -> Result<()> {
        self.ensure_empty_cloud()?;
        let file = OpenOptions::new()
            .read(true)
            .open(path)
            .map_err(|_| CloudError::RecoveryIo)?;
        let mut bytes = Vec::new();
        file.take(MAX_FILE + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| CloudError::RecoveryIo)?;
        self.restore_cloud_recovery_bytes(&bytes, code)
    }

    pub fn restore_cloud_recovery_bytes(&mut self, bytes: &[u8], code: &str) -> Result<()> {
        self.ensure_empty_cloud()?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(CloudError::RecoveryFile);
        }
        let data = unseal(bytes, code.trim())?;
        let api = self.cloud_api(&data.endpoint)?;
        let secret = Secret::from_hex(Zeroizing::new(data.secret.clone()))?;
        let remote = api.authenticate_owner(&data.nickname, &secret, data.owner)?;
        if remote.owner != data.owner {
            return Err(CloudError::Unauthorized);
        }
        self.attach_recovered_profile(&data.endpoint,&remote,&secret)
    }

    pub fn restore_google_profile(&mut self,endpoint:&str)->Result<()> {
        self.ensure_empty_cloud()?;
        let secret=Secret::generate()?;
        let remote=self.cloud_api(endpoint)?.recover_google(&secret)?;
        self.attach_recovered_profile(endpoint,&remote,&secret)
    }

    fn attach_recovered_profile(&mut self,endpoint:&str,remote:&Identity,secret:&Secret)->Result<()> {
        let protected = secret.protect()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure_empty(&tx)?;
        tx.execute(
            "INSERT INTO cloud_identity(singleton,endpoint,nickname,server,secret,owner)
             VALUES (1,?1,?2,?3,?4,?5)",
            params![
                endpoint,
                remote.nickname,
                remote.server,
                protected,
                remote.owner.to_string()
            ],
        )?;
        tx.execute(
            "INSERT INTO local_settings(key,value) VALUES ('active_server',?1)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [&remote.server],
        )?;
        tx.execute("INSERT INTO local_settings(key,value) VALUES('profile_nickname',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[&remote.nickname])?;
        // Only an otherwise-empty, unbound database may reach this point.
        // Discard abandoned signup drafts so their unverified static cannot
        // become a claim for the different, recovered owner.
        tx.execute("DELETE FROM local_settings WHERE key LIKE 'static_identity_v1/%'",[])?;
        tx.commit()?;
        self.observe_static_identity(remote)?;
        Ok(())
    }

    pub fn ensure_empty_cloud(&self) -> Result<()> {
        ensure_empty(&self.db)
    }
}

fn ensure_empty(db: &rusqlite::Connection) -> Result<()> {
    let empty: bool = db.query_row(
        "SELECT NOT(EXISTS(SELECT 1 FROM cloud_identity) OR EXISTS(SELECT 1 FROM accounts)
         OR EXISTS(SELECT 1 FROM goals) OR EXISTS(SELECT 1 FROM entries)
         OR EXISTS(SELECT 1 FROM outbox) OR EXISTS(SELECT 1 FROM entry_revisions)
         OR EXISTS(SELECT 1 FROM deposit_terms) OR EXISTS(SELECT 1 FROM trades)
         OR EXISTS(SELECT 1 FROM trade_costs) OR EXISTS(SELECT 1 FROM rental_assets)
         OR EXISTS(SELECT 1 FROM rentals) OR EXISTS(SELECT 1 FROM rental_entries)
         OR EXISTS(SELECT 1 FROM rental_photos) OR EXISTS(SELECT 1 FROM farm_sessions)
         OR EXISTS(SELECT 1 FROM farm_entries) OR EXISTS(SELECT 1 FROM farm_trips)
         OR EXISTS(SELECT 1 FROM local_images) OR EXISTS(SELECT 1 FROM reconciliations)
         OR EXISTS(SELECT 1 FROM sync_queue) OR EXISTS(SELECT 1 FROM sync_heads)
         OR EXISTS(SELECT 1 FROM sync_pending) OR EXISTS(SELECT 1 FROM sync_conflicts)
         OR EXISTS(SELECT 1 FROM sync_photo_refs) OR EXISTS(SELECT 1 FROM stock_sync_rejections)
         OR EXISTS(SELECT 1 FROM local_settings WHERE key IN ('active_server','profile_nickname','local_profile_id')))",
        [],
        |row| row.get(0),
    )?;
    if !empty {
        return Err(CloudError::RecoveryRequiresEmptyDatabase);
    }
    Ok(())
}

fn recovery_code() -> Result<Zeroizing<String>> {
    let mut random = Zeroizing::new([0_u8; 16]);
    getrandom::fill(random.as_mut()).map_err(|_| CloudError::Credential)?;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut code = Zeroizing::new(String::with_capacity(32));
    for byte in random.iter().copied() {
        code.push(HEX[(byte >> 4) as usize] as char);
        code.push(HEX[(byte & 15) as usize] as char);
    }
    Ok(code)
}

fn cipher(code: &str, salt: &[u8]) -> Result<XChaCha20Poly1305> {
    if code.len() != 32 || !code.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(CloudError::RecoveryFile);
    }
    let code = Zeroizing::new(code.to_ascii_lowercase());
    let params = Params::new(32 * 1024, 3, 1, Some(32)).map_err(|_| CloudError::RecoveryFile)?;
    let kdf = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0_u8; 32]);
    kdf.hash_password_into(code.as_bytes(), salt, key.as_mut())
        .map_err(|_| CloudError::RecoveryFile)?;
    XChaCha20Poly1305::new_from_slice(key.as_ref()).map_err(|_| CloudError::RecoveryFile)
}

fn seal(data: &Data, code: &str) -> Result<Vec<u8>> {
    let mut head = [0_u8; HEADER];
    head[..8].copy_from_slice(MAGIC);
    getrandom::fill(&mut head[8..]).map_err(|_| CloudError::Credential)?;
    let plain = Zeroizing::new(serde_json::to_vec(data).map_err(|_| CloudError::RecoveryFile)?);
    let encrypted = cipher(code, &head[8..24])?
        .encrypt(
            XNonce::from_slice(&head[24..]),
            Payload {
                msg: &plain,
                aad: &head,
            },
        )
        .map_err(|_| CloudError::RecoveryFile)?;
    let mut file = head.to_vec();
    file.extend_from_slice(&encrypted);
    Ok(file)
}

fn unseal(file: &[u8], code: &str) -> Result<Data> {
    if file.len() < HEADER + 16 || file.len() as u64 > MAX_FILE || &file[..8] != MAGIC {
        return Err(CloudError::RecoveryFile);
    }
    let plain = cipher(code, &file[8..24])?
        .decrypt(
            XNonce::from_slice(&file[24..HEADER]),
            Payload {
                msg: &file[HEADER..],
                aad: &file[..HEADER],
            },
        )
        .map_err(|_| CloudError::RecoveryFile)?;
    let plain = Zeroizing::new(plain);
    serde_json::from_slice(&plain).map_err(|_| CloudError::RecoveryFile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_recovery_refuses_any_local_data_before_contacting_server() -> Result<()> {
        let mut ledger=Ledger::open(":memory:")?;
        assert!(ledger.ensure_empty_cloud().is_ok());
        // A rental asset need not reference an account or goal, so checking
        // only those two tables would allow unsafe profile attachment.
        ledger.add_rental_asset("QA","Synthetic asset","QA",1)?;
        assert!(matches!(ledger.ensure_empty_cloud(),Err(CloudError::RecoveryRequiresEmptyDatabase)));
        assert!(matches!(ledger.restore_google_profile("https://script.google.com/macros/s/qa/exec"),Err(CloudError::RecoveryRequiresEmptyDatabase)));
        assert_eq!(ledger.rental_assets("QA")?.len(),1);
        assert!(ledger.cloud_profile()?.is_none());
        Ok(())
    }

    #[test]
    fn google_recovery_requires_identity_token_before_network_or_key_rotation() -> Result<()> {
        let api=crate::cloud::Api::new("https://script.google.com/macros/s/qa/exec")?;
        assert!(matches!(api.recover_google(&Secret::generate()?),Err(CloudError::GoogleRequired)));
        Ok(())
    }

    #[test]
    fn recovery_requires_correct_code_and_authentic_file() -> Result<()> {
        let profile = Data {
            endpoint: "https://script.google.com/macros/s/qa/exec".into(),
            nickname: "QA_Player".into(),
            server: "QA".into(),
            owner: Uuid::new_v4(),
            secret: Secret::generate()?.as_str().to_owned(),
        };
        let code = recovery_code()?;
        let mut file = seal(&profile, &code)?;
        assert_eq!(unseal(&file, &code)?.owner, profile.owner);
        let wrong_code = "0".repeat(32);
        assert!(unseal(&file, &wrong_code).is_err());
        file[HEADER + 3] ^= 1;
        assert!(unseal(&file, &code).is_err());
        Ok(())
    }
}
