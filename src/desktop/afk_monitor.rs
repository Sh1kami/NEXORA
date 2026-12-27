use super::{blocking,err,open,Result,State};
use crate::afk_monitor::{Cadence,Debounce,Observation,Spawn,Target,NORMAL_SECS};
use serde::Serialize;
use serde_json::{json,Value};
use std::{collections::VecDeque,sync::Mutex,time::{Duration,Instant}};
use tauri::{AppHandle,Emitter};

const MAX_EVENTS:usize=32;
#[derive(Clone,Debug,Serialize)]
struct Event { at:i64, reason:Observation }
struct Monitor {
    generation:u64, target:Option<Target>, status:Observation, spawn:Spawn,
    journal:VecDeque<Event>, debounce:Debounce,
}
impl Default for Monitor{
    fn default()->Self{Self{generation:0,target:None,status:Observation::Waiting,spawn:Spawn::LastExit,journal:VecDeque::new(),debounce:Debounce::default()}}
}
impl Monitor{
    fn reset(&mut self){self.generation=self.generation.wrapping_add(1);self.target=None;self.debounce=Debounce::default();}
    fn view(&self)->Value{json!({"enabled":self.target.is_some(),"observation":self.status,
        "spawn":self.spawn,"journal":self.journal,"generation":self.generation})}
    fn apply_checked(&mut self,generation:u64,next:Observation,at:i64,server_matches:bool,fresh:bool)->Option<Event>{
        if self.generation!=generation||self.target.is_none(){return None;}
        if !server_matches{self.reset();self.status=Observation::Uncertain;return None;}
        self.apply(generation,if fresh{next}else{Observation::Uncertain},at)
    }
    fn apply(&mut self,generation:u64,next:Observation,at:i64)->Option<Event>{
        if self.generation!=generation||self.target.is_none(){return None;}
        let Some(next)=self.debounce.observe(next,at) else{self.status=Observation::Uncertain;return None;};
        self.status=next;
        if next.halt(){
            // Halt on every confirmed loss or wrong identity. No automatic retry,
            // process launch, input simulation or sanction circumvention.
            self.reset();
            let event=Event{at,reason:next};
            self.journal.push_front(event.clone());self.journal.truncate(MAX_EVENTS);
            return Some(event);
        }
        None
    }
}
static MONITOR:std::sync::LazyLock<Mutex<Monitor>>=std::sync::LazyLock::new(||Mutex::new(Monitor::default()));

#[tauri::command]
pub async fn afk_monitor(app:AppHandle,state:tauri::State<'_,State>,name:String,data:Value)->Result<Value>{
    let path=state.path.clone();
    let changed=name!="status";
    let value=blocking(move||{
        let mut monitor=MONITOR.lock().map_err(err)?;
        match name.as_str(){
            "status"=>{},
            "enable"=>{
                if monitor.target.is_some(){return Err("Connection monitor is already enabled".into());}
                let ledger=open(&path)?;
                let server=ledger.active_server().map_err(err)?.ok_or("Choose a game server")?;
                // Require the explicit current settings screen's server; do not
                // silently arm a monitor for a different active profile.
                if data["server"].as_str()!=Some(server.as_str()){return Err("Game server changed; review the profile".into());}
                let spawn:Spawn=serde_json::from_value(data["spawn"].clone()).map_err(err)?;
                let target=Target::new(&server,data["id"].as_str().unwrap_or(""),data["name"].as_str().unwrap_or(""),spawn)
                    .ok_or("Enter an exact character ID or name")?;
                monitor.reset();
                monitor.spawn=target.spawn;
                monitor.target=Some(target);
                monitor.status=Observation::Waiting;
            },
            "disable"=>{monitor.reset();monitor.status=Observation::Waiting;},
            "clear"=>{if monitor.target.is_some(){return Err("Disable monitoring before clearing the journal".into());}monitor.journal.clear();monitor.status=Observation::Waiting;},
            _=>return Err("Unknown connection monitor action".into()),
        }
        Ok(monitor.view())
    }).await?;
    if changed{let _=app.emit("nexora-afk-changed",());}
    Ok(value)
}
fn current(generation:u64)->bool{
    MONITOR.lock().ok().is_some_and(|monitor|monitor.generation==generation&&monitor.target.is_some())
}
fn same_server(state:&State,expected:&str)->bool{
    open(&state.path).and_then(|ledger|ledger.active_server().map_err(err))
        .ok().flatten().as_deref()==Some(expected)
}
pub fn start(app:AppHandle,state:State){
    std::thread::spawn(move||{
        let _=unsafe{windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED)};
        let mut engines=None;
        let mut previous_generation=None;
        let mut last=Instant::now();
        let mut cadence=Cadence::default();
        let mut interval=Duration::from_secs(NORMAL_SECS);
        loop{
            std::thread::sleep(Duration::from_millis(500));
            let active=MONITOR.lock().ok().and_then(|monitor|monitor.target.clone().map(|target|(monitor.generation,target)));
            let Some((generation,target))=active else{engines=None;previous_generation=None;continue;};
            if previous_generation==Some(generation)&&last.elapsed()<interval{continue;}
            if previous_generation!=Some(generation){cadence=Cadence::default();}
            previous_generation=Some(generation);
            // A server change or an inaccessible profile stops rather than
            // observing a different character/profile; it is not a disconnect.
            if !same_server(&state,&target.server) {
                if let Ok(mut monitor)=MONITOR.lock(){
                    if monitor.generation==generation{monitor.reset();monitor.status=Observation::Uncertain;}
                }
                let _=app.emit("nexora-afk-changed",());continue;
            }
            let sample_started=Instant::now();
            let sample_time=super::now();
            let next=if !state.game.load(std::sync::atomic::Ordering::Relaxed){Observation::Waiting}else{
                if engines.is_none(){engines=super::farm_capture::afk_engines().ok();}
                match engines.as_ref(){
                    Some((primary,english))=>super::farm_capture::afk_observation(primary,english.as_ref(),&target,||current(generation)).unwrap_or(Observation::Uncertain),
                    None=>Observation::Uncertain,
                }
            };
            last=Instant::now();
            let at=super::now();
            // A suspension or long OCR operation must not publish a stale
            // pre-suspend image. Re-read active server after OCR under the
            // monitor lock as the result is committed, not just before capture.
            let fresh=sample_started.elapsed()<=Duration::from_secs(25)
                && at.checked_sub(sample_time).is_some_and(|gap|(0..=25).contains(&gap));
            interval=Duration::from_secs(cadence.after(if fresh{next}else{Observation::Uncertain}));
            let event=if let Ok(mut monitor)=MONITOR.lock(){
                if monitor.generation!=generation||monitor.target.is_none(){None}
                else{monitor.apply_checked(generation,next,at,same_server(&state,&target.server),fresh)}
            }else{None};
            let _=app.emit("nexora-afk-changed",());
            if let Some(event)=event{
                // A user who has already stopped/rearmed or switched server
                // must not receive the old session's alert.
                if let Ok(monitor)=MONITOR.lock(){
                    if monitor.generation==generation.wrapping_add(1)&&monitor.target.is_none()
                        && monitor.status==event.reason&&same_server(&state,&target.server){
                        let _=app.emit("nexora-afk-alert",event);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn post_ocr_server_change_and_stale_sample_do_not_commit_disconnect(){
        let mut m=Monitor::default();
        m.target=Target::new("Phoenix","42","",Spawn::LastExit);
        assert!(m.apply_checked(0,Observation::Timeout,100,true,true).is_none());
        assert!(m.apply_checked(0,Observation::Timeout,108,true,false).is_none());
        assert_eq!(m.status,Observation::Uncertain);
        assert!(m.apply_checked(0,Observation::Timeout,116,true,true).is_none());
        assert!(m.apply_checked(0,Observation::Timeout,124,false,true).is_none());
        assert!(m.target.is_none());assert!(m.journal.is_empty());
        assert_eq!(m.status,Observation::Uncertain);
    }
    #[test] fn disabled_stale_and_halted_observations_do_not_append(){
        let mut m=Monitor::default();
        assert!(m.apply(0,Observation::Timeout,1).is_none());
        m.target=Target::new("Phoenix","42","",Spawn::LastExit);
        assert!(m.apply(0,Observation::Timeout,1).is_none());
        assert!(m.apply(0,Observation::Timeout,2).is_some());
        assert!(m.target.is_none());assert_eq!(m.journal.len(),1);
        assert!(m.apply(0,Observation::Timeout,3).is_none());
        assert_eq!(m.journal.len(),1);
        m.target=Target::new("Phoenix","42","",Spawn::LastExit);
        let current=m.generation;
        assert!(m.apply(current,Observation::Sanction,4).is_none());
        assert!(m.apply(current,Observation::Sanction,5).is_some());
        assert_eq!(m.journal.len(),2);
        assert_eq!(m.journal.front().unwrap().reason,Observation::Sanction);
    }
}
