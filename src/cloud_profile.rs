use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::cloud::{parse_endpoint, Api, CloudError, Identity, Result, Secret};
use crate::Ledger;
use base64::{engine::general_purpose::STANDARD, Engine};

#[derive(Clone)]
pub struct CloudProfile {
    pub endpoint: String,
    pub nickname: String,
    pub server: String,
    pub owner: Option<Uuid>,
    pub cursor: u64,
}

pub(crate) struct CloudCredentials {
    pub profile: CloudProfile,
    pub secret: Secret,
}

// Authenticate the exact profile first so a legitimately unlinked legacy
// profile can be bound by the authoritative server route. Google identity
// and server-confirmed linkage remain mandatory; discovery alone is not auth.
fn verify_session_checks(
    owner: Uuid,
    require_google: impl FnOnce() -> Result<()>,
    authenticate: impl FnOnce() -> Result<Uuid>,
    discover: impl FnOnce() -> Result<bool>,
) -> Result<()> {
    require_google()?;
    if authenticate()? != owner {
        return Err(CloudError::GoogleMismatch);
    }
    if !discover()? {
        return Err(CloudError::GoogleProfileMissing);
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn session_authenticates_exact_google_owner_before_discovery() {
    let owner=Uuid::new_v4();
    let trail=std::cell::RefCell::new(Vec::new());
    verify_session_checks(owner,
        ||{trail.borrow_mut().push("token");Ok(())},
        ||{trail.borrow_mut().push("owner");Ok(owner)},
        ||{trail.borrow_mut().push("discovery");Ok(true)}).unwrap();
    assert_eq!(*trail.borrow(),vec!["token","owner","discovery"]);
    assert!(matches!(verify_session_checks(owner,||Err(CloudError::GoogleRequired),||panic!("auth forbidden without token"),||panic!("discovery forbidden")),Err(CloudError::GoogleRequired)));
    assert!(matches!(verify_session_checks(owner,||Ok(()),||Ok(Uuid::new_v4()),||panic!("wrong owner")),Err(CloudError::GoogleMismatch)));
    assert!(matches!(verify_session_checks(owner,||Ok(()),||Ok(owner),||Ok(false)),Err(CloudError::GoogleProfileMissing)));
    assert!(matches!(verify_session_checks(owner,||Ok(()),||Err(CloudError::Unauthorized),||panic!("credential rejected")),Err(CloudError::Unauthorized)));
    assert!(matches!(verify_session_checks(owner,||Ok(()),||Ok(owner),||Err(CloudError::Network)),Err(CloudError::Network)));
}

impl Ledger {
    pub(crate) fn cloud_api(&self, endpoint: &str) -> Result<Api> {
        let owner=self.cloud_profile()?.and_then(|profile|profile.owner);
        let configured =
            option_env!("NEXORA_CLOUD_ENDPOINT").and_then(|value| parse_endpoint(value).ok());
        if configured.as_ref() != Some(&parse_endpoint(endpoint)?) {
            return Ok(Api::new(endpoint)?.with_owner(owner));
        }
        let token = self
            .local_setting("google_identity_token")?
            .filter(|value| !value.is_empty())
            .map(|sealed| -> Result<_> {
                let bytes = STANDARD
                    .decode(sealed)
                    .map_err(|_| CloudError::Credential)?;
                let plain = zeroize::Zeroizing::new(
                    crate::vault::unprotect(&bytes).map_err(|_| CloudError::Credential)?,
                );
                let value = std::str::from_utf8(&plain).map_err(|_| CloudError::Credential)?;
                Ok(zeroize::Zeroizing::new(value.to_owned()))
            })
            .transpose()?;
        Ok(Api::new(endpoint)?.with_google_token(token).with_owner(owner))
    }
    pub fn google_profile_exists(&self,endpoint:&str)->Result<bool>{self.cloud_api(endpoint)?.google_profile_exists()}

    /// A configured profile is not proof of a current Google session. Check
    /// the verified Google subject and then the exact owner, without restoring,
    /// replacing, syncing or deleting any local records.
    pub fn verify_online_session(&self) -> Result<()> {
        let auth = self.cloud_credentials()?.ok_or(CloudError::Credential)?;
        let owner = auth.profile.owner.ok_or(CloudError::GoogleProfileMissing)?;
        let api = self.cloud_api(&auth.profile.endpoint)?;
        verify_session_checks(owner,
            || api.require_google_token(),
            || api.authenticate_owner(&auth.profile.nickname, &auth.secret, owner).map(|identity| identity.owner),
            || api.google_profile_exists())
    }

    /// A new cloud registration must not stage a local credential when the
    /// authenticated Google account already has a profile. Existing/staged
    /// credentials are deliberately left to their idempotent verification path.
    pub fn ensure_new_google_profile(&self,endpoint:&str)->Result<()> {
        self.ensure_new_google_profile_with(||self.google_profile_exists(endpoint))
    }
    fn ensure_new_google_profile_with(&self,discover:impl FnOnce()->Result<bool>)->Result<()> {
        if self.cloud_profile()?.is_none()&&discover()? {return Err(CloudError::GoogleAlreadyLinked);}
        Ok(())
    }
    fn clear_rejected_stage(&self,profile:&CloudProfile,error:&CloudError)->Result<()> {
        // A definite registration rejection cannot have created this profile.
        // A network failure or identity mismatch is ambiguous: keep the stage.
        if matches!(error,CloudError::NicknameUnavailable|CloudError::GoogleAlreadyLinked){
            self.db.execute("DELETE FROM cloud_identity WHERE singleton=1 AND owner IS NULL AND endpoint=?1 AND nickname=?2",
                params![profile.endpoint,profile.nickname])?;
        }
        Ok(())
    }


    pub fn verify_cloud_account_deletion(&self) -> Result<bool> {
        let auth = self.cloud_credentials()?.ok_or(CloudError::Credential)?;
        auth.profile.owner.ok_or(CloudError::Credential)?;
        if self.cloud_key_change_pending()? {
            return Err(CloudError::KeyChangePending);
        }
        self.cloud_api(&auth.profile.endpoint)?
            .account_deletion_available()
    }

    pub fn delete_cloud_account(&self) -> Result<()> {
        let auth = self.cloud_credentials()?.ok_or(CloudError::Credential)?;
        let owner = auth.profile.owner.ok_or(CloudError::Credential)?;
        if self.cloud_key_change_pending()? {
            return Err(CloudError::KeyChangePending);
        }
        self.cloud_api(&auth.profile.endpoint)?.delete_account(
            &auth.profile.nickname,
            &auth.secret,
            owner,
        )
    }

    pub fn request_ai_grant(&self, body_hash: &str) -> Result<zeroize::Zeroizing<String>> {
        let auth = self.cloud_credentials()?.ok_or(CloudError::Credential)?;
        let owner = auth.profile.owner.ok_or(CloudError::Credential)?;
        self.cloud_api(&auth.profile.endpoint)?.ai_grant(
            &auth.profile.nickname,
            &auth.secret,
            owner,
            body_hash,
        )
    }

    pub fn rename_profile(&mut self, nickname: &str) -> Result<()> {
        let nickname = nickname.trim();
        if !(3..=32).contains(&nickname.chars().count())
            || !nickname
                .chars()
                .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | ' ' | '-'))
        {
            return Err(CloudError::Rejected);
        }
        if let Some(auth) = self.cloud_credentials()? {
            let owner = auth.profile.owner.ok_or(CloudError::ProfileAlreadyBound)?;
            if self.cloud_key_change_pending()? {
                return Err(CloudError::KeyChangePending);
            }
            let identity = self.cloud_api(&auth.profile.endpoint)?.rename_profile(
                &auth.profile.nickname,
                &auth.secret,
                owner,
                nickname,
            )?;
            if identity.owner != owner {
                return Err(CloudError::Unauthorized);
            }
            self.save_profile_nickname(&identity.nickname)?;
        } else {
            self.set_local_setting("profile_nickname", nickname)?;
        }
        Ok(())
    }

    fn save_profile_nickname(&self, nickname: &str) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        tx.execute(
            "UPDATE cloud_identity SET nickname=?1 WHERE singleton=1",
            [nickname],
        )?;
        tx.execute("INSERT INTO local_settings(key,value) VALUES('profile_nickname',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [nickname])?;
        tx.commit()?;
        Ok(())
    }
    pub(crate) fn synchronize_profile_server(
        &mut self,
        api: &Api,
        auth: &CloudCredentials,
        identity: &Identity,
    ) -> Result<()> {
        let pending = self.local_setting("cloud_server_pending")?;
        if let Some(server) = pending.as_deref().filter(|value| *value != identity.server) {
            let status=self.static_status(server)?;
            if status.state==crate::cloud_static::StaticState::Conflict {return Ok(());}
            match api.set_profile_server(&identity.nickname,&auth.secret,server,Some(&status)) {
                Ok(reply)=>self.observe_static_reply(&reply)?,
                Err(CloudError::StaticIdUnavailable|CloudError::StaticIdLocked|CloudError::StaticLegacyChanged)=>{
                    self.mark_static_conflict(server)?;
                    return Ok(()); // keep pending server transition, let ledger sync continue
                },
                Err(error)=>return Err(error),
            }
        }
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE cloud_identity SET server=?1 WHERE singleton=1 AND server<>?1",
            [pending.as_deref().unwrap_or(&identity.server)],
        )?;
        if let Some(server) = pending {
            tx.execute(
                "DELETE FROM local_settings WHERE key='cloud_server_pending' AND value=?1",
                [server],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn cloud_profile(&self) -> Result<Option<CloudProfile>> {
        Ok(self.db.query_row(
            "SELECT endpoint,nickname,server,owner,cursor FROM cloud_identity WHERE singleton=1",
            [],
            |row| {
                let owner: Option<String> = row.get(3)?;
                let owner = owner.as_deref().map(Uuid::parse_str).transpose().map_err(|error|
                    rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(error)))?;
                Ok(CloudProfile {
                    endpoint: row.get(0)?, nickname: row.get(1)?, server: row.get(2)?,
                    owner, cursor: row.get(4)?,
                })
            },
        ).optional()?)
    }

    pub fn stage_cloud_profile(&self, endpoint: &str, nickname: &str, server: &str) -> Result<()> {
        let endpoint = parse_endpoint(endpoint)?;
        let nickname = nickname.trim();
        if !(3..=32).contains(&nickname.chars().count())
            || !nickname
                .chars()
                .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | ' ' | '-'))
            || server.trim().is_empty()
        {
            return Err(CloudError::Rejected);
        }
        if let Some(existing) = self.cloud_profile()? {
            return if existing.endpoint == endpoint.as_str() && existing.nickname == nickname {
                Ok(())
            } else {
                Err(CloudError::ProfileAlreadyBound)
            };
        }
        let secret = Secret::generate()?.protect()?;
        let inserted = self.db.execute(
            "INSERT INTO cloud_identity(singleton,endpoint,nickname,server,secret)
             VALUES (1,?1,?2,?3,?4) ON CONFLICT(singleton) DO NOTHING",
            params![endpoint.as_str(), nickname, server.trim(), secret],
        )?;
        if inserted != 1 {
            return Err(CloudError::ProfileAlreadyBound);
        }
        Ok(())
    }

    pub fn register_cloud_profile(&self,endpoint:&str,nickname:&str,server:&str)->Result<()> {
        self.stage_cloud_profile(endpoint,nickname,server)?;
        let auth=self.cloud_credentials()?.ok_or(CloudError::Credential)?;
        let api=self.cloud_api(endpoint)?;
        self.verify_cloud(&api,&auth)?;
        Ok(())
    }

    pub fn change_cloud_endpoint(&self, endpoint: &str) -> Result<()> {
        let endpoint = parse_endpoint(endpoint)?;
        let auth = self.cloud_credentials()?.ok_or(CloudError::Credential)?;
        if endpoint.as_str() == auth.profile.endpoint {
            return Ok(());
        }
        let owner = auth.profile.owner.ok_or(CloudError::ProfileAlreadyBound)?;
        let remote = self
            .cloud_api(endpoint.as_str())?
            .authenticate(&auth.profile.nickname, &auth.secret)?;
        if remote.owner != owner {
            return Err(CloudError::Unauthorized);
        }
        self.db.execute(
            "UPDATE cloud_identity SET endpoint=?1 WHERE singleton=1",
            [endpoint.as_str()],
        )?;
        Ok(())
    }

    pub(crate) fn cloud_credentials(&self) -> Result<Option<CloudCredentials>> {
        let Some(profile) = self.cloud_profile()? else {
            return Ok(None);
        };
        let protected: Vec<u8> = self.db.query_row(
            "SELECT secret FROM cloud_identity WHERE singleton=1",
            [],
            |row| row.get(0),
        )?;
        Ok(Some(CloudCredentials {
            profile,
            secret: Secret::unprotect(&protected)?,
        }))
    }

    pub fn cloud_key_change_pending(&self) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM cloud_identity WHERE pending_secret IS NOT NULL)",
            [],
            |row| row.get(0),
        )?)
    }

    pub fn rotate_cloud_key(&self) -> Result<()> {
        let auth = self.cloud_credentials()?.ok_or(CloudError::Credential)?;
        let owner = auth.profile.owner.ok_or(CloudError::Credential)?;
        if !self.cloud_key_change_pending()? {
            let sealed = Secret::generate()?.protect()?;
            self.db.execute(
                "UPDATE cloud_identity SET pending_secret=?1
                 WHERE singleton=1 AND owner=?2 AND pending_secret IS NULL",
                params![sealed, owner.to_string()],
            )?;
        }
        let api = self.cloud_api(&auth.profile.endpoint)?;
        self.resume_cloud_key_change(&api, &auth)?;
        Ok(())
    }

    pub(crate) fn resume_cloud_key_change(
        &self,
        api: &Api,
        auth: &CloudCredentials,
    ) -> Result<bool> {
        let sealed: Option<Vec<u8>> = self.db.query_row(
            "SELECT pending_secret FROM cloud_identity WHERE singleton=1",
            [],
            |row| row.get(0),
        )?;
        let Some(sealed) = sealed else {
            return Ok(false);
        };
        let owner = auth.profile.owner.ok_or(CloudError::Credential)?;
        let next = Secret::unprotect(&sealed)?;
        let nick = &auth.profile.nickname;
        // Google might have already committed the change before the response was lost.
        let confirmed = match api.authenticate(nick, &next) {
            Ok(identity) => identity.owner,
            Err(CloudError::Unauthorized) => api.rotate_key(nick, &auth.secret, &next)?,
            Err(error) => return Err(error),
        };
        if owner != confirmed {
            return Err(CloudError::Unauthorized);
        }
        let applied = self.db.execute(
            "UPDATE cloud_identity SET secret=pending_secret,pending_secret=NULL
             WHERE singleton=1 AND owner=?1 AND pending_secret=?2",
            params![owner.to_string(), sealed],
        )?;
        if applied != 1 {
            return Err(CloudError::ProfileAlreadyBound);
        }
        Ok(true)
    }

    pub(crate) fn verify_cloud(&self, api: &Api, settings: &CloudCredentials) -> Result<Identity> {
        let profile = &settings.profile;
        let identity = if let Some(owner) = profile.owner {
            let identity = api.authenticate_owner(&profile.nickname, &settings.secret, owner)?;
            if owner != identity.owner {
                return Err(CloudError::Unauthorized);
            }
            if identity.nickname != profile.nickname {
                self.save_profile_nickname(&identity.nickname)?;
            }
            identity
        } else {
            let static_status=self.static_status(&profile.server)?;
            if static_status.state==crate::cloud_static::StaticState::Conflict {return Err(CloudError::StaticIdUnavailable);}
            let identity = match api.register_static(&profile.nickname,&profile.server,&settings.secret,&static_status)
            {
                Ok(identity) => identity,
                Err(error @ (CloudError::NicknameUnavailable|CloudError::GoogleAlreadyLinked))=>{
                    self.clear_rejected_stage(profile,&error)?;
                    return Err(error);
                }
                Err(error @ (CloudError::StaticIdUnavailable|CloudError::StaticIdLocked|CloudError::StaticLegacyChanged))=>{
                    self.mark_static_conflict(&profile.server)?;return Err(error);
                },
                Err(error) => return Err(error),
            };
            let updated = self.db.execute(
                "UPDATE cloud_identity SET owner=?1,nickname=?2 WHERE singleton=1
                 AND owner IS NULL AND endpoint=?3 AND nickname=?4",
                params![
                    identity.owner.to_string(),
                    identity.nickname,
                    profile.endpoint,
                    profile.nickname
                ],
            )?;
            if updated != 1 {
                return Err(CloudError::ProfileAlreadyBound);
            }
            identity
        };
        self.observe_static_identity(&identity)?;
        Ok(identity)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn existing_google_discovery_never_stages_or_changes_local_finances() -> Result<()> {
        let ledger=Ledger::open(":memory:")?;
        let asset=ledger.add_rental_asset("QA","Synthetic local asset","QA",123)?;
        assert!(matches!(ledger.ensure_new_google_profile_with(||Ok(true)),Err(CloudError::GoogleAlreadyLinked)));
        assert!(ledger.cloud_profile()?.is_none());
        assert_eq!(ledger.rental_assets("QA")?[0].id,asset);
        assert!(matches!(ledger.ensure_new_google_profile_with(||Err(CloudError::Network)),Err(CloudError::Network)));
        assert!(ledger.cloud_profile()?.is_none());
        Ok(())
    }

    #[test]
    fn linked_rejection_clears_only_unbound_stage_not_finances_or_ambiguous_registration() -> Result<()> {
        let ledger=Ledger::open(":memory:")?;
        let url="https://script.google.com/macros/s/qa/exec";
        ledger.add_rental_asset("QA","Synthetic local asset","QA",123)?;
        ledger.stage_cloud_profile(url,"QA_Player","QA")?;
        let staged=ledger.cloud_profile()?.unwrap();
        assert!(ledger.ensure_new_google_profile_with(||panic!("an existing stage must be verified idempotently")).is_ok());
        ledger.clear_rejected_stage(&staged,&CloudError::Network)?;
        assert!(ledger.cloud_profile()?.is_some());
        ledger.clear_rejected_stage(&staged,&CloudError::GoogleAlreadyLinked)?;
        assert!(ledger.cloud_profile()?.is_none());
        assert_eq!(ledger.rental_assets("QA")?.len(),1);
        ledger.stage_cloud_profile(url,"QA_Player","QA")?;
        ledger.db.execute("UPDATE cloud_identity SET owner=?1 WHERE singleton=1",[Uuid::new_v4().to_string()])?;
        ledger.clear_rejected_stage(&staged,&CloudError::GoogleAlreadyLinked)?;
        assert!(ledger.cloud_profile()?.unwrap().owner.is_some());
        Ok(())
    }

    #[test]
    fn registration_retry_keeps_the_same_sealed_key() -> Result<()> {
        let ledger = Ledger::open(":memory:")?;
        let url = "https://script.google.com/macros/s/qa/exec";
        ledger.stage_cloud_profile(url, "QA_Player", "QA")?;
        let read = || -> rusqlite::Result<Vec<u8>> {
            ledger
                .db
                .query_row("SELECT secret FROM cloud_identity", [], |row| row.get(0))
        };
        let before = read()?;
        ledger.stage_cloud_profile(url, "QA_Player", "QA")?;
        assert_eq!(before, read()?);
        assert!(ledger.stage_cloud_profile(url, "Different", "QA").is_err());
        assert!(ledger.cloud_credentials()?.is_some());
        Ok(())
    }
}
