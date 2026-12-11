use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::cloud::{parse_endpoint, Api, CloudError, Identity, Result, Secret};
use crate::Ledger;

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

impl Ledger {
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

    pub(crate) fn verify_cloud(&self, api: &Api, settings: &CloudCredentials) -> Result<Identity> {
        let profile = &settings.profile;
        let identity = if let Some(owner) = profile.owner {
            let identity = api.authenticate(&profile.nickname, &settings.secret)?;
            if owner != identity.owner {
                return Err(CloudError::Unauthorized);
            }
            identity
        } else {
            let identity = match api.register(&profile.nickname, &profile.server, &settings.secret)
            {
                Ok(identity) => identity,
                Err(CloudError::NicknameUnavailable) => {
                    self.db.execute(
                        "DELETE FROM cloud_identity WHERE singleton=1 AND owner IS NULL AND endpoint=?1 AND nickname=?2",
                        params![profile.endpoint, profile.nickname],
                    )?;
                    return Err(CloudError::NicknameUnavailable);
                }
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
        Ok(identity)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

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
