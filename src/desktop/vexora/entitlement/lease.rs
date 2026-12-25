//! In-memory entitlement only. Never persists admission or payment metadata.
use std::time::{Duration, Instant};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Ticket { owner:u128, epoch:u64 }

#[derive(Clone,Copy,Debug)]
struct Lease { ticket:Ticket, until:Instant }

#[derive(Debug,Default)]
pub(super) struct Gate {
    epoch:u64,
    lease:Option<Lease>,
    wanted:bool,
}

pub(super) fn duration_from_server(expires:i64, wall:i64)->Option<Duration> {
    let seconds=expires.checked_sub(wall)?;
    (1..=60).contains(&seconds).then(||Duration::from_secs(seconds as u64))
}

impl Gate {
    pub(super) fn epoch(&self)->u64 { self.epoch }
    pub(super) fn ticket(&self, at:Instant)->Option<Ticket> {
        self.lease.filter(|v|v.until>at).map(|v|v.ticket)
    }
    pub(super) fn valid(&self, ticket:Ticket, at:Instant)->bool {
        self.ticket(at)==Some(ticket)
    }
    pub(super) fn owner(&self)->Option<u128> { self.lease.map(|v|v.ticket.owner) }
    pub(super) fn remaining(&self,at:Instant)->Duration {
        self.lease.map(|v|v.until.saturating_duration_since(at)).unwrap_or_default()
    }
    pub(super) fn wanted(&self)->bool { self.wanted }
    pub(super) fn revoke(&mut self)->bool {
        let changed=self.lease.take().is_some()||self.wanted;
        self.wanted=false;
        self.epoch=self.epoch.wrapping_add(1);
        changed
    }
    pub(super) fn expire(&mut self,at:Instant)->bool {
        if self.lease.is_some_and(|v|v.until<=at) { self.revoke() } else { false }
    }
    pub(super) fn accept(&mut self, epoch:u64,owner:u128,duration:Duration,at:Instant)->Option<Ticket> {
        if epoch!=self.epoch||duration.is_zero()||duration>Duration::from_secs(60) { return None; }
        // If an old lease expired before a response could renew it, that
        // process ticket must never become valid again.
        self.expire(at);
        if epoch!=self.epoch { return None; }
        if self.owner().is_some_and(|v|v!=owner) { self.revoke();return None; }
        let ticket=Ticket{owner,epoch:self.epoch};
        self.lease=Some(Lease{ticket,until:at.checked_add(duration)?});
        Some(ticket)
    }
    pub(super) fn activate(&mut self,ticket:Ticket,at:Instant)->bool {
        if !self.valid(ticket,at){return false;}
        self.wanted=true;true
    }
    pub(super) fn close(&mut self){self.wanted=false;}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn local_and_anonymous_never_start() {
        let mut g=Gate::default();let now=Instant::now();
        assert!(g.ticket(now).is_none());
        assert!(!g.activate(Ticket{owner:1,epoch:0},now));
        assert!(!g.wanted());
    }
    #[test] fn accepted_server_lease_expires_monotonically() {
        let mut g=Gate::default();let now=Instant::now();
        let t=g.accept(0,1,Duration::from_secs(60),now).unwrap();
        assert!(g.activate(t,now));
        let later=now+Duration::from_secs(60);
        assert!(!g.valid(t,later));assert!(g.expire(later));assert!(!g.wanted());
        assert!(g.accept(0,1,Duration::from_secs(60),later).is_none());
        let fresh=g.accept(g.epoch(),1,Duration::from_secs(60),later).unwrap();
        assert_ne!(fresh,t);
    }
    #[test] fn denial_revocation_or_changed_owner_invalidates_late_proof() {
        let mut g=Gate::default();let now=Instant::now();
        let t=g.accept(0,7,Duration::from_secs(45),now).unwrap();g.activate(t,now);
        assert!(g.revoke());assert!(!g.valid(t,now));
        assert!(g.accept(0,7,Duration::from_secs(30),now).is_none());
        let fresh=g.accept(g.epoch(),7,Duration::from_secs(30),now).unwrap();
        assert!(g.accept(g.epoch(),8,Duration::from_secs(30),now).is_none());
        assert!(!g.valid(fresh,now));assert!(!g.wanted());
    }
    #[test] fn renewal_keeps_same_owner_ticket_and_manual_stop_does_not_revoke_nav() {
        let mut g=Gate::default();let now=Instant::now();
        let t=g.accept(0,1,Duration::from_secs(30),now).unwrap();g.activate(t,now);
        assert_eq!(g.accept(0,1,Duration::from_secs(60),now+Duration::from_secs(15)),Some(t));
        assert!(g.wanted());g.close();assert!(!g.wanted());assert!(g.valid(t,now));
    }
    #[test] fn fails_closed_on_malformed_stale_or_excessive_lease() {
        for expiry in [i64::MIN,-1,100,161,i64::MAX] {
            assert!(duration_from_server(expiry,100).is_none());
        }
        assert_eq!(duration_from_server(160,100),Some(Duration::from_secs(60)));
        assert_eq!(duration_from_server(101,100),Some(Duration::from_secs(1)));
    }
}
