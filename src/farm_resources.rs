//! Manual session-scoped resource quantities; strictly local, no ledger entries or OCR.
use std::collections::{BTreeMap,HashSet,VecDeque};
use rusqlite::{params,OptionalExtension,TransactionBehavior};
use serde::{Deserialize,Serialize};
use uuid::Uuid;
use crate::{Error,Ledger,Result};
use super::FarmState;

const MAX_TYPES:usize=64;
const MAX_COUNT:i64=1_000_000_000;
const MAX_DELTA:i64=1_000_000;
const MAX_OPERATIONS:usize=128;

#[derive(Clone,Debug,Serialize,Deserialize)]
struct ResourceCount {name:String,count:i64}
#[derive(Clone,Debug,Serialize,Deserialize)]
struct ResourceOperation {id:Uuid,key:String,delta:Option<i64>}
#[derive(Default,Serialize,Deserialize)]
struct ResourceBook {
    items:BTreeMap<String,ResourceCount>,
    operations:VecDeque<ResourceOperation>,
}

fn resource_job(title:&str)->bool {
    static JOBS:std::sync::OnceLock<HashSet<String>>=std::sync::OnceLock::new();
    JOBS.get_or_init(|| {
        let table:BTreeMap<String,serde_json::Value>=serde_json::from_str(include_str!("../assets/majestic-farm-capabilities.json")).unwrap_or_default();
        table.into_iter().filter(|(_,cap)|cap["resources"].as_bool()==Some(true)).map(|(name,_)|name.to_lowercase()).collect()
    }).contains(&title.trim().to_lowercase())
}

fn resource_name(input:&str)->Result<(String,String)> {
    if input.len()>512||input.chars().any(char::is_control){return Err(Error::InvalidEntry);}
    let name=input.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty()||name.chars().count()>64
        ||!name.chars().any(char::is_alphanumeric)
        ||name.chars().any(|c|!c.is_alphanumeric()&&!matches!(c,' '|'-'|'_'|'.'|'('|')')){
        return Err(Error::InvalidEntry);
    }
    let key=name.to_lowercase();
    // Case-folded storage keys must also pass the same policy on reload.
    // Reject unusual expanding lowercase forms instead of poisoning the book.
    if key.chars().count()>64||key.chars().any(|c|!c.is_alphanumeric()&&!matches!(c,' '|'-'|'_'|'.'|'('|')')){
        return Err(Error::InvalidEntry);
    }
    Ok((key,name))
}

fn resource_key(session:&str)->Result<String>{
    let id=Uuid::parse_str(session).map_err(|_|Error::InvalidEntry)?;
    if id.to_string()!=session{return Err(Error::InvalidEntry);}
    Ok(format!("farm_resources/v1/{id}"))
}

fn resource_session(conn:&rusqlite::Connection,server:&str,session:&str)->Result<(bool,bool)>{
    let (title,state):(String,i64)=conn.query_row(
        "SELECT title,state FROM farm_sessions WHERE id=?1 AND server=?2",
        params![session,server],|row|Ok((row.get(0)?,row.get(1)?))
    ).optional()?.ok_or(Error::InvalidEntry)?;
    let eligible=resource_job(&title);
    let state=FarmState::try_from(state)?;
    Ok((eligible,eligible&&matches!(state,FarmState::Running|FarmState::Paused)))
}

fn resource_book(raw:Option<String>)->Result<ResourceBook>{
    let Some(raw)=raw else{return Ok(ResourceBook::default());};
    if raw.len()>128*1024{return Err(Error::InvalidEntry);}
    let book:ResourceBook=serde_json::from_str(&raw).map_err(|_|Error::InvalidEntry)?;
    if book.items.len()>MAX_TYPES||book.operations.len()>MAX_OPERATIONS
        ||book.items.iter().any(|(key,item)|resource_name(&item.name).map_or(true,|(normalized,name)|normalized!=*key||name!=item.name)
            ||!(1..=MAX_COUNT).contains(&item.count))
        ||book.operations.iter().any(|op|op.id.is_nil()
            ||resource_name(&op.key).map_or(true,|(key,_)|key!=op.key)
            ||op.delta.is_some_and(|delta|delta==0||!(-MAX_DELTA..=MAX_DELTA).contains(&delta))) {
        return Err(Error::InvalidEntry);
    }
    Ok(book)
}

fn read_resource_book(conn:&rusqlite::Connection,key:&str)->Result<ResourceBook>{
    let raw:Option<String>=conn.query_row("SELECT value FROM local_settings WHERE key=?1",[key],|row|row.get(0)).optional()?;
    resource_book(raw)
}

fn resource_view(session:&str,eligible:bool,editable:bool,book:&ResourceBook)->serde_json::Value {
    serde_json::json!({"session":session,"eligible":eligible,"editable":editable,"localOnly":true,
        "items":book.items.values().collect::<Vec<_>>()})
}

impl Ledger {
    /// Read only the given server's own session. Existing quantities remain
    /// viewable even when the job title changes or the session is finished.
    pub fn farm_resource_counts(&self,server:&str,session:&str)->Result<serde_json::Value>{
        let key=resource_key(session)?;
        let (eligible,editable)=resource_session(&self.db,server,session)?;
        let book=read_resource_book(&self.db,&key)?;
        Ok(resource_view(session,eligible,editable,&book))
    }

    /// Separate index for session cards; no extra queries in the frequently
    /// polled farm_sessions/HUD OCR runtime.
    pub fn farm_resource_index(&self,server:&str)->Result<serde_json::Value>{
        let mut query=self.db.prepare(
            "SELECT f.id,f.title,f.state,s.value FROM farm_sessions f LEFT JOIN local_settings s
             ON s.key='farm_resources/v1/'||f.id WHERE f.server=?1 ORDER BY f.started DESC,f.id")?;
        let mut rows=query.query([server])?;
        let mut result=Vec::new();
        while let Some(row)=rows.next()?{
            let session:String=row.get(0)?;
            let title:String=row.get(1)?;
            let state=FarmState::try_from(row.get::<_,i64>(2)?)?;
            let book=resource_book(row.get(3)?)?;
            let eligible=resource_job(&title);
            let has_items=!book.items.is_empty();
            if eligible||has_items{
                result.push(serde_json::json!({"session":session,"eligible":eligible,
                    "editable":eligible&&matches!(state,FarmState::Running|FarmState::Paused),"hasItems":has_items}));
            }
        }
        Ok(serde_json::json!(result))
    }

    pub fn adjust_farm_resource(&mut self,server:&str,session:&str,name:&str,delta:i64,request_id:Uuid)->Result<serde_json::Value>{
        self.change_farm_resource(server,session,name,Some(delta),request_id)
    }

    /// Explicit per-counter clear; no implicit resets or bulk deletion.
    pub fn clear_farm_resource(&mut self,server:&str,session:&str,name:&str,request_id:Uuid)->Result<serde_json::Value>{
        self.change_farm_resource(server,session,name,None,request_id)
    }

    fn change_farm_resource(&mut self,server:&str,session:&str,name:&str,delta:Option<i64>,request_id:Uuid)->Result<serde_json::Value>{
        if delta.is_some_and(|value|value==0||!(-MAX_DELTA..=MAX_DELTA).contains(&value))||request_id.is_nil(){
            return Err(Error::InvalidEntry);
        }
        let (name_key,name)=resource_name(name)?;
        let key=resource_key(session)?;
        let tx=self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (eligible,editable)=resource_session(&tx,server,session)?;
        if !editable {return Err(Error::InvalidEntry);}
        let mut book=read_resource_book(&tx,&key)?;
        if let Some(operation)=book.operations.iter().find(|op|op.id==request_id){
            if operation.key!=name_key||operation.delta!=delta{return Err(Error::InvalidEntry);}
            return Ok(resource_view(session,eligible,editable,&book));
        }
        let current=book.items.get(&name_key).map_or(0,|item|item.count);
        let count=match delta {
            Some(value)=>current.checked_add(value).filter(|value|(0..=MAX_COUNT).contains(value)).ok_or(Error::InvalidEntry)?,
            None=>0,
        };
        if count==0 {
            book.items.remove(&name_key);
        }else if let Some(item)=book.items.get_mut(&name_key){
            item.count=count;
        }else{
            if book.items.len()>=MAX_TYPES{return Err(Error::InvalidEntry);}
            book.items.insert(name_key.clone(),ResourceCount{name,count});
        }
        book.operations.push_back(ResourceOperation{id:request_id,key:name_key,delta});
        while book.operations.len()>MAX_OPERATIONS{book.operations.pop_front();}
        let saved=serde_json::to_string(&book).map_err(|_|Error::InvalidEntry)?;
        tx.execute("INSERT INTO local_settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,saved])?;
        tx.commit()?;
        Ok(resource_view(session,eligible,editable,&book))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoped_manual_counts_are_atomic_idempotent_and_separate_from_money()->Result<()>{
        let mut ledger=Ledger::open(":memory:")?;
        let cash=ledger.create_account("A","Cash",true)?;
        let first=ledger.start_farm("A",&cash,"Лесоруб",1)?;
        let second=ledger.start_farm("A",&cash,"Карьерщик",1)?;
        let unknown=ledger.start_farm("A",&cash,"Произвольная работа",1)?;
        let request=Uuid::new_v4();
        let initial=ledger.farm_resource_counts("A",&first)?;
        assert_eq!(initial["eligible"],true);
        assert_eq!(initial["localOnly"],true);
        assert_eq!(initial["items"].as_array().unwrap().len(),0);
        let updated=ledger.adjust_farm_resource("A",&first,"  Брёвна  ",10,request)?;
        assert_eq!(updated["items"][0]["name"],"Брёвна");
        assert_eq!(updated["items"][0]["count"],10);
        assert_eq!(ledger.adjust_farm_resource("A",&first,"брёвна",10,request)?["items"][0]["count"],10);
        assert!(ledger.adjust_farm_resource("A",&first,"брёвна",11,request).is_err());
        assert_eq!(ledger.adjust_farm_resource("A",&first,"БРЁВНА",-2,Uuid::new_v4())?["items"][0]["count"],8);
        assert!(ledger.adjust_farm_resource("A",&first,"Брёвна",-9,Uuid::new_v4()).is_err());
        assert_eq!(ledger.farm_resource_counts("A",&second)?["items"].as_array().unwrap().len(),0);
        assert!(ledger.farm_resource_counts("B",&first).is_err());
        assert!(!ledger.farm_resource_counts("A",&unknown)?["eligible"].as_bool().unwrap());
        assert!(ledger.adjust_farm_resource("A",&unknown,"Брёвна",1,Uuid::new_v4()).is_err());
        assert_eq!(ledger.balance("A",&cash)?,0);
        assert!(ledger.farm_sessions("A",2)?.iter().all(|f|f.income==0&&f.expense==0&&f.trips.is_empty()));
        let clear=Uuid::new_v4();
        assert!(ledger.clear_farm_resource("A",&first,"брёвна",clear)?["items"].as_array().unwrap().is_empty());
        assert_eq!(ledger.adjust_farm_resource("A",&first,"брёвна",3,Uuid::new_v4())?["items"][0]["count"],3);
        assert_eq!(ledger.clear_farm_resource("A",&first,"брёвна",clear)?["items"][0]["count"],3);
        assert!(ledger.adjust_farm_resource("A",&first,"брёвна",-1,clear).is_err());
        Ok(())
    }
    #[test]
    fn limits_malformed_and_read_only_history()->Result<()>{
        let mut ledger=Ledger::open(":memory:")?;
        let cash=ledger.create_account("A","Cash",true)?;
        let session=ledger.start_farm("A",&cash,"Карьерщик",1)?;
        for name in ["","  ","<script>","path/name","bad\nname","\u{202e}x","!!!","İ"] {
            assert!(ledger.adjust_farm_resource("A",&session,name,1,Uuid::new_v4()).is_err());
        }
        for delta in [0,i64::MIN,i64::MAX,MAX_DELTA+1]{
            assert!(ledger.adjust_farm_resource("A",&session,"Руда",delta,Uuid::new_v4()).is_err());
        }
        assert!(ledger.adjust_farm_resource("A",&session,"Руда",1,Uuid::nil()).is_err());
        for i in 0..MAX_TYPES{
            ledger.adjust_farm_resource("A",&session,&format!("Ресурс {i}"),1,Uuid::new_v4())?;
        }
        assert!(ledger.adjust_farm_resource("A",&session,"Новый",1,Uuid::new_v4()).is_err());
        ledger.change_farm_state("A",&session,FarmState::Paused,2,None)?;
        ledger.adjust_farm_resource("A",&session,"Ресурс 0",1,Uuid::new_v4())?;
        ledger.change_farm_state("A",&session,FarmState::Finished,3,None)?;
        assert_eq!(ledger.farm_resource_counts("A",&session)?["editable"],false);
        assert!(ledger.clear_farm_resource("A",&session,"Ресурс 0",Uuid::new_v4()).is_err());
        ledger.edit_farm("A",&session,"Неизвестная работа","",None)?;
        let history=ledger.farm_resource_counts("A",&session)?;
        assert_eq!(history["eligible"],false);
        assert_eq!(history["items"].as_array().unwrap().len(),MAX_TYPES);
        assert!(ledger.farm_resource_index("A")?.as_array().unwrap().iter().any(|item|item["session"]==session&&item["hasItems"]==true));
        Ok(())
    }
    #[test]
    fn counts_survive_database_reopen_and_never_guess_price()->Result<()>{
        let root=std::env::temp_dir().join(format!("nexora-manual-resource-test-{}",Uuid::new_v4()));
        std::fs::create_dir(&root)?;
        let path=root.join("ledger.sqlite3");
        let result=(||->Result<()>{
            let (session,account,request)={
                let mut ledger=Ledger::open(&path)?;
                let account=ledger.create_account("A","Cash",true)?;
                let session=ledger.start_farm("A",&account,"Лесоруб",1)?;
                let request=Uuid::new_v4();
                ledger.adjust_farm_resource("A",&session,"Древесина",7,request)?;
                (session,account,request)
            };
            let mut ledger=Ledger::open(&path)?;
            assert_eq!(ledger.adjust_farm_resource("A",&session,"ДРЕВЕСИНА",7,request)?["items"][0]["count"],7);
            assert_eq!(ledger.balance("A",&account)?,0);
            let data=ledger.farm_resource_counts("A",&session)?;
            assert!(data["items"][0].get("price").is_none());
            assert_eq!(data["localOnly"],true);
            Ok(())
        })();
        let _=std::fs::remove_dir_all(root);
        result
    }
}
