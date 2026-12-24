//! Per-server, self-confirmed game static ID. Offline confirmation is pending,
//! never represented as a verified/locked remote identity until the server says so.
use crate::{cloud::{Api, CloudError, Identity, Result}, cloud_profile::CloudCredentials, Ledger};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RemoteStaticIdentity {
    pub server: String,
    pub static_id: Option<String>,
    pub locked: bool,
    pub legacy_static_id: Option<String>,
    #[serde(default)]
    pub legacy_ambiguous: bool,
}
#[derive(Debug, Deserialize)]
pub(crate) struct StaticReply {
    #[serde(default)] pub static_locking: bool,
    #[serde(default)] pub static_identity: Option<RemoteStaticIdentity>,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all="snake_case")]
pub enum StaticState { Unconfirmed, Pending, Locked, Conflict }
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct StaticStatus {
    pub server: String,
    pub id: Option<String>,
    pub state: StaticState,
    pub legacy: Option<String>,
    #[serde(default)] pub legacy_ambiguous: bool,
}

pub fn normalize_static_id(value: &str) -> Option<String> {
    let value=value.trim();
    if value.is_empty() || value.len()>12 || !value.bytes().all(|b|b.is_ascii_digit()) { return None; }
    let canonical=value.trim_start_matches('0');
    (!canonical.is_empty()).then(||canonical.to_string())
}
fn static_key(server:&str)->Result<String> {
    let server=server.trim();
    if server.is_empty() || server.chars().count()>64 || !server.starts_with(char::is_alphanumeric) ||
        !server.chars().all(|c|c.is_alphanumeric()||matches!(c,' '|'_'|'-')) {return Err(CloudError::Rejected);}
    Ok(format!("static_identity_v1/{}",server.to_lowercase()))
}

impl Ledger {
    pub fn static_status(&self,server:&str)->Result<StaticStatus>{
        let key=static_key(server)?;
        match self.local_setting(&key)? {
            Some(data)=>{
                let mut status:StaticStatus=serde_json::from_str(&data).map_err(|_|CloudError::InvalidResponse)?;
                status.server=server.to_string();
                if status.id.as_ref().is_some_and(|id|normalize_static_id(id).as_deref()!=Some(id.as_str())) {return Err(CloudError::InvalidResponse);}
                Ok(status)
            },
            None=>Ok(StaticStatus{server:server.to_string(),id:None,state:StaticState::Unconfirmed,legacy:None,legacy_ambiguous:false}),
        }
    }
    fn save_static_status(&self,status:&StaticStatus)->Result<()> {
        let key=static_key(&status.server)?;
        let data=serde_json::to_string(status).map_err(|_|CloudError::InvalidResponse)?;
        self.set_local_setting(&key,&data)?;
        Ok(())
    }
    pub fn confirm_local_static(&self,server:&str,id:&str,confirmed:bool,previous:Option<&str>)->Result<StaticStatus>{
        let id=normalize_static_id(id).filter(|_|confirmed).ok_or(CloudError::StaticIdRequired)?;
        let mut state=self.static_status(server)?;
        if state.state==StaticState::Locked || state.state==StaticState::Pending {
            if state.id.as_deref()==Some(id.as_str()) {return Ok(state);}
            return Err(CloudError::StaticIdLocked);
        }
        if state.legacy_ambiguous {return Err(CloudError::StaticLegacyChanged);}
        if let Some(ref legacy)=state.legacy {
            if legacy!=&id && previous!=Some(legacy.as_str()) {return Err(CloudError::StaticLegacyChanged);}
        }
        state.id=Some(id);
        state.state=StaticState::Pending;
        self.save_static_status(&state)?;
        Ok(state)
    }
    pub(crate) fn observe_static_identity(&self,identity:&Identity)->Result<()> {
        if let Some(ref remote)=identity.static_identity {if identity.static_locking||remote.locked {self.observe_remote_static(remote)?;}}
        Ok(())
    }
    pub(crate) fn observe_static_reply(&self,reply:&StaticReply)->Result<()> {
        if let Some(ref remote)=reply.static_identity {if reply.static_locking||remote.locked {self.observe_remote_static(remote)?;}}
        Ok(())
    }
    fn observe_remote_static(&self,remote:&RemoteStaticIdentity)->Result<()> {
        let mut state=self.static_status(&remote.server)?;
        if remote.locked {
            let id=remote.static_id.as_deref().and_then(normalize_static_id).filter(|id|Some(id.as_str())==remote.static_id.as_deref()).ok_or(CloudError::InvalidResponse)?;
            state.id=Some(id);state.state=StaticState::Locked;state.legacy=None;state.legacy_ambiguous=false;
        } else {
            // A new authoritative legacy value cannot be silently replaced by an
            // offline draft confirmed against a different (or unavailable) value.
            if state.state==StaticState::Locked || (state.state==StaticState::Pending &&
                (remote.legacy_ambiguous || remote.legacy_static_id.as_ref().is_some_and(|value|state.id.as_ref()!=Some(value)&&state.legacy.as_ref()!=Some(value)))) {
                state.state=StaticState::Conflict;
            }
            state.legacy=remote.legacy_static_id.clone();state.legacy_ambiguous=remote.legacy_ambiguous;
        }
        self.save_static_status(&state)
    }
    pub(crate) fn mark_static_conflict(&self,server:&str)->Result<()> {
        let mut status=self.static_status(server)?;
        if status.state!=StaticState::Locked {status.state=StaticState::Conflict;self.save_static_status(&status)?;}
        Ok(())
    }
    pub fn refresh_static_identity(&self,server:&str)->Result<StaticStatus>{
        if let Some(auth)=self.cloud_credentials()? {
            if auth.profile.owner.is_some(){
                let api=self.cloud_api(&auth.profile.endpoint)?;
                let reply=api.static_identity(&auth.profile.nickname,&auth.secret,server,None)?;
                self.observe_static_reply(&reply)?;
            }
        }
        self.static_status(server)
    }
    pub(crate) fn sync_pending_static(&self,api:&Api,auth:&CloudCredentials,server:&str)->Result<()> {
        let status=self.static_status(server)?;
        if status.state!=StaticState::Pending {return Ok(());}
        // Query capability and current authoritative state before mutation. An
        // older server or temporarily unavailable cosmetic/identity endpoint
        // does not block the financial sync or mark a draft locked.
        let observed=match api.static_identity(&auth.profile.nickname,&auth.secret,server,None){
            Ok(reply)=>reply,Err(_)=>return Ok(()),
        };
        self.observe_static_reply(&observed)?;
        if !observed.static_locking {return Ok(());}
        let status=self.static_status(server)?;
        if status.state!=StaticState::Pending {return Ok(());}
        match api.static_identity(&auth.profile.nickname,&auth.secret,server,Some(&status)) {
            Ok(reply)=>self.observe_static_reply(&reply),
            Err(CloudError::StaticIdUnavailable|CloudError::StaticIdLocked|CloudError::StaticLegacyChanged)=>self.mark_static_conflict(server),
            Err(_)=>Ok(()),
        }
    }
}

pub(crate) fn static_payload(mut payload:serde_json::Value, status:Option<&StaticStatus>)->serde_json::Value {
    if let Some(status)=status.filter(|state|matches!(state.state,StaticState::Pending|StaticState::Locked)) {
        if let Some(ref id)=status.id {
            payload["static_id"]=serde_json::json!(id);
            payload["static_confirmed"]=serde_json::json!(true);
            payload["previous_static_id"]=serde_json::json!(status.legacy.as_deref());
        }
    }
    payload
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_static_confirmation_is_per_server_and_not_remotely_locked(){
        let ledger=Ledger::open(":memory:").unwrap();
        assert!(ledger.confirm_local_static("Alpha","42",false,None).is_err());
        assert!(normalize_static_id("000").is_none());
        assert_eq!(ledger.confirm_local_static("Alpha"," 0042 ",true,None).unwrap().id.as_deref(),Some("42"));
        assert_eq!(ledger.static_status("alpha").unwrap().state,StaticState::Pending);
        assert!(matches!(ledger.confirm_local_static("ALPHA","43",true,None),Err(CloudError::StaticIdLocked)));
        assert_eq!(ledger.confirm_local_static("Other","43",true,None).unwrap().state,StaticState::Pending);
        ledger.observe_remote_static(&RemoteStaticIdentity{server:"Alpha".into(),static_id:None,locked:false,legacy_static_id:Some("99".into()),legacy_ambiguous:false}).unwrap();
        assert_eq!(ledger.static_status("Alpha").unwrap().state,StaticState::Conflict);
        assert!(ledger.confirm_local_static("Alpha","42",true,None).is_err());
        ledger.confirm_local_static("Alpha","42",true,Some("99")).unwrap();
        ledger.observe_remote_static(&RemoteStaticIdentity{server:"Alpha".into(),static_id:Some("42".into()),locked:true,legacy_static_id:None,legacy_ambiguous:false}).unwrap();
        assert_eq!(ledger.static_status("Alpha").unwrap().state,StaticState::Locked);
        assert!(ledger.confirm_local_static("Alpha","43",true,None).is_err());
    }
}
