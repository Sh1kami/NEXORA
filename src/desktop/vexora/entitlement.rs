//! Native proof lifecycle. No cached or local-only authority, no payment
//! record or Google token is sent to the VEXORA subprocess or webview.
use super::super::{State,open,now,err,google_drive};
use serde::Serialize;
use std::{
    sync::{Mutex,Once,LazyLock,atomic::{AtomicBool,AtomicUsize,Ordering}},
    time::{Duration,Instant},
};
use tauri::{AppHandle,Emitter};
mod lease;
pub(super) use lease::Ticket;
use lease::{Gate,duration_from_server};

static GATE:LazyLock<Mutex<Gate>>=LazyLock::new(||Mutex::new(Gate::default()));
static NETWORK:Mutex<()>=Mutex::new(());
static WATCH:Once=Once::new();
static RENEWING:AtomicBool=AtomicBool::new(false);
static LOCAL_CHECKING:AtomicBool=AtomicBool::new(false);
static CLOSED:AtomicBool=AtomicBool::new(false);
static SUSPENDED:AtomicUsize=AtomicUsize::new(0);
fn blocked()->bool{CLOSED.load(Ordering::Acquire)||SUSPENDED.load(Ordering::Acquire)!=0}
const DENIED:&str="VEXORA доступна только после подтверждения активного профиля Google.";

#[derive(Clone,Copy,Serialize)]
pub struct Access { authorized:bool, remaining_ms:u64 }
pub(super) fn denied()->Access { Access{authorized:false,remaining_ms:0} }
pub(super) fn access()->Access {
    if blocked(){return denied();}
    let Ok(g)=GATE.lock() else{return denied();};
    let left=g.remaining(Instant::now());
    Access{authorized:!left.is_zero(),remaining_ms:left.as_millis().min(60_000) as u64}
}
pub(super) fn valid(ticket:Ticket)->bool {
    !blocked()&&GATE.lock().is_ok_and(|g|g.valid(ticket,Instant::now()))
}
pub(super) fn current()->Option<Ticket> {
    if blocked(){return None;}
    GATE.lock().ok()?.ticket(Instant::now())
}
pub(super) fn activate(ticket:Ticket)->bool {
    !blocked()&&GATE.lock().is_ok_and(|mut g|g.activate(ticket,Instant::now()))
}
pub(super) fn close() {
    if let Ok(mut g)=GATE.lock(){g.close();}
}
fn notify(app:&AppHandle,value:Access) { let _=app.emit_to("main","nexora-vexora-access",value); }
fn stop_revoked() {
    #[cfg(windows)]
    super::platform::stop_revoked();
}
fn remove_access(app:&AppHandle) {
    if let Ok(mut g)=GATE.lock(){g.revoke();}
    // Remove the renderer capability before waiting on process teardown.
    notify(app,denied());
    stop_revoked();
}
pub(super) fn revoke(app:&AppHandle){remove_access(app);}
pub struct Suspension(());
impl Drop for Suspension{fn drop(&mut self){SUSPENDED.fetch_sub(1,Ordering::AcqRel);}}
pub(super) fn suspend(app:&AppHandle)->Suspension{
    SUSPENDED.fetch_add(1,Ordering::AcqRel);remove_access(app);Suspension(())
}
pub(super) fn shutdown(){
    CLOSED.store(true,Ordering::Release);
    if let Ok(mut g)=GATE.lock(){g.revoke();}
}

fn local_owner(state:&State)->Result<Option<u128>,String>{
    Ok(open(&state.path)?.vexora_local_owner().map_err(err)?.map(|v|v.as_u128()))
}

fn verify(state:&State)->Result<(u128,Instant),String>{
    // Serialize with Google sign-out, token refresh and cloud-key changes.
    let _cloud=state.cloud.lock().map_err(err)?;
    if blocked(){return Err(DENIED.into());}
    let ledger=open(&state.path)?;
    let owner=ledger.vexora_local_owner().map_err(err)?.ok_or(DENIED)?;
    // Use a currently valid Google JWT; renew only when necessary. The
    // entitlement server verifies it afresh every time independently.
    google_drive::ensure_identity_token(&ledger)?;
    let expiry=ledger.vexora_access_until().map_err(err)?.ok_or(DENIED)?;
    if ledger.vexora_local_owner().map_err(err)?!=Some(owner){return Err(DENIED.into());}
    let duration=duration_from_server(expiry,now()).ok_or(DENIED)?;
    let deadline=Instant::now().checked_add(duration).ok_or(DENIED)?;
    Ok((owner.as_u128(),deadline))
}

pub(super) fn authorize(app:&AppHandle,state:&State,fresh:bool)->Result<Ticket,String>{
    if blocked(){return Err(DENIED.into());}
    let _network=NETWORK.lock().map_err(err)?;
    if blocked(){return Err(DENIED.into());}
    // A lease is never sufficient for opening a new native sidecar. The
    // UI's nav heartbeat may use an existing, unexpired matching lease.
    let local=local_owner(state).ok().flatten();
    if local.is_none(){remove_access(app);return Err(DENIED.into());}
    if !fresh {
        let found=GATE.lock().ok().and_then(|g|{
            let at=Instant::now();
            if g.owner()==local&&g.remaining(at)>Duration::from_secs(15){g.ticket(at)}else{None}
        });
        if let Some(ticket)=found{return Ok(ticket);}
    }
    let epoch=GATE.lock().map_err(err)?.epoch();
    let proof=verify(state);
    let ticket=proof.ok().and_then(|(owner,deadline)|{
        // A sign-out/revocation/expiry on another thread invalidates an
        // in-flight authorization. Never restore a revoked session ticket.
        if blocked()||local_owner(state).ok().flatten()!=Some(owner){return None;}
        let at=Instant::now();
        GATE.lock().ok()?.accept(epoch,owner,deadline.saturating_duration_since(at),at)
    });
    if let Some(ticket)=ticket {
        notify(app,access());
        Ok(ticket)
    } else {
        remove_access(app);
        Err(DENIED.into())
    }
}

pub(super) fn start_watchdog(app:AppHandle,state:State){
    WATCH.call_once(move||{
        std::thread::spawn(move||{
            let mut local_checked=Instant::now();
            let mut last_renew=Instant::now();
            while !CLOSED.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(500));
                let at=Instant::now();
                let (expired,owner,wanted,left,epoch)=match GATE.lock(){
                    Ok(mut g)=>{let expired=g.expire(at);(expired,g.owner(),g.wanted(),g.remaining(at),g.epoch())},
                    Err(_)=>{notify(&app,denied());stop_revoked();break;}
                };
                if expired {notify(&app,denied());stop_revoked();continue;}
                if let Some(owner)=owner{
                    if local_checked.elapsed()>=Duration::from_secs(1)
                        &&LOCAL_CHECKING.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).is_ok(){
                        local_checked=Instant::now();
                        let app=app.clone();let state=state.clone();
                        std::thread::spawn(move||{
                            struct Reset;
                            impl Drop for Reset{fn drop(&mut self){LOCAL_CHECKING.store(false,Ordering::Release);}}
                            let _reset=Reset;
                            if local_owner(&state).ok().flatten()!=Some(owner){
                                let changed=GATE.lock().is_ok_and(|mut g|{
                                    if g.epoch()==epoch&&g.owner()==Some(owner){g.revoke();true}else{false}
                                });
                                if changed{notify(&app,denied());stop_revoked();}
                            }
                        });
                    }
                }
                // Run network renewal off the expiry/stop thread. A stalled
                // request is never allowed to extend or bypass a lease.
                if wanted&&left<=Duration::from_secs(40)&&last_renew.elapsed()>=Duration::from_secs(15)
                    &&RENEWING.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).is_ok(){
                    last_renew=Instant::now();
                    let app=app.clone();let state=state.clone();
                    std::thread::spawn(move||{
                        struct Reset;
                        impl Drop for Reset{fn drop(&mut self){RENEWING.store(false,Ordering::Release);}}
                        let _reset=Reset;
                        let _=authorize(&app,&state,true);
                    });
                }
            }
        });
    });
}

pub(super) fn check(app:&AppHandle,state:&State)->Access {
    match authorize(app,state,false){Ok(_)=>access(),Err(_)=>denied()}
}

#[cfg(all(test,windows))]
pub(super) fn admit_fixture()->Ticket{
    // Exists in unit-test binaries only; never a release/runtime IPC command.
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(),Ok("true"));
    assert_eq!(std::env::var("RUNNER_ENVIRONMENT").as_deref(),Ok("github-hosted"));
    let mut g=GATE.lock().unwrap();
    let epoch=g.epoch();
    let at=Instant::now();
    let ticket=g.accept(epoch,1,Duration::from_secs(60),at).unwrap();
    assert!(g.activate(ticket,at));ticket
}
#[cfg(all(test,windows))]
pub(super) fn revoke_fixture(){GATE.lock().unwrap().revoke();}
