// Pure local connection-observation policy. No game controls or external I/O.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Spawn { LastExit, Family, Faction }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all="snake_case")]
pub enum Observation { Waiting, Uncertain, Suspicious, Connected, IdentityUnverified, IdentityMismatch, CharacterCandidate, Timeout, DisconnectedUnknown, Sanction }
impl Observation {
    pub fn disconnect(self)->bool { matches!(self,Self::Timeout|Self::DisconnectedUnknown|Self::Sanction) }
    pub fn halt(self)->bool { self.disconnect() || self==Self::IdentityMismatch }
}
#[derive(Clone, Debug)]
pub struct Target { pub server:String, pub id:Option<String>, pub name:Option<String>, pub spawn:Spawn }
impl Target {
    pub fn new(server:&str,id:&str,name:&str,spawn:Spawn)->Option<Self>{
        let server=server.trim();
        if server.is_empty()||server.chars().count()>64{return None;}
        let id=id.trim();
        let id=if id.is_empty(){None}else{Some(normalize_id(id)?)};
        let name=name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.chars().count()>64 || name.chars().any(|c|!(c.is_alphanumeric()||matches!(c,' '|'_'|'-'|'.'))){return None;}
        let name=(!name.is_empty()).then_some(name);
        if id.is_none()&&name.is_none(){return None;}
        Some(Self{server:server.into(),id,name,spawn})
    }
}
fn normalize_id(s:&str)->Option<String>{
    if s.is_empty() || s.len()>12 || !s.bytes().all(|b|b.is_ascii_digit()){return None;}
    let s=s.trim_start_matches('0');(!s.is_empty()).then(||s.into())
}
fn norm(s:&str)->String{s.trim_start_matches(|c:char|c.is_whitespace()||matches!(c,'●'|'•'|'·'|'!')).split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()}
fn exact(rows:&[String],phrases:&[&str])->bool{
    rows.iter().any(|s|phrases.iter().any(|phrase|norm(s)==*phrase))
}
fn hash_ids(rows:&[String])->Vec<String>{
    let mut ids=Vec::new();
    for row in rows{
        // Entire explicit hash-tagged value, not a balance or arbitrary number.
        let normalized=norm(row);
        if let Some(rest)=normalized.strip_prefix('#'){
            if let Some(id)=normalize_id(rest.trim()){if !ids.contains(&id){ids.push(id);}}
        }
    }
    ids
}
pub fn classify(target:&Target,header:&[String],center:&[String],dialog:&[String])->Observation{
    let server=norm(&target.server);
    let correct_center=center.iter().any(|row|norm(row)==server);
    let disconnected=exact(center,&["нет подключения","no connection","немає підключення","байланыс жоқ"]);
    let lost=exact(dialog,&["соединение разорвано","connection lost","connection interrupted","з’єднання розірвано","з'єднання розірвано","байланыс үзілді"]);
    if correct_center&&disconnected&&lost{
        let reason=dialog.iter().map(|row|norm(row)).collect::<Vec<_>>();
        if reason.iter().any(|row|["заблокирован","блокировка","бан","banned","ban","suspended","санкция","kick","kicked","кик","исключён","исключен","заблоковано","заблокований","бұғатталған"].iter().any(|marker|row.split(|c:char|!c.is_alphanumeric()).any(|word|word==*marker))){
            return Observation::Sanction;
        }
        if exact(dialog,&["timed out","timeout","connection timed out","время ожидания истекло","час очікування вичерпано"]){return Observation::Timeout;}
        return Observation::DisconnectedUnknown;
    }
    // Partial/contradictory disconnect evidence is never a positive HUD.
    if disconnected||lost{return Observation::Suspicious;}
    let majestic=header.iter().any(|row|norm(row)=="majestic");
    let online=header.iter().map(|row|norm(row)).any(|row| {
        let starts=["online:","online ","онлайн:","онлайн "].iter().any(|prefix|row.starts_with(*prefix));
        starts && row.strip_suffix(server.as_str()).is_some_and(|rest|rest.chars().last().is_some_and(char::is_whitespace))
    });
    if majestic&&online{
        let ids=hash_ids(header);
        return match (&target.id,ids.as_slice()){
            (Some(id),[observed]) if id==observed=>Observation::Connected,
            (Some(_),[_])=>Observation::IdentityMismatch,
            _=>Observation::IdentityUnverified,
        }
    }
    // A visible character candidate is NOT a selected/authenticated character.
    // Both pieces of evidence must agree if both configured; multiple IDs fail.
    let ids=hash_ids(dialog);
    let name_match=target.name.as_ref().map_or(true,|name|dialog.iter().any(|row|norm(row)==norm(name)));
    let id_match=target.id.as_ref().map_or(true,|id|ids.len()==1&&ids.first()==Some(id));
    if ids.len()<=1&&name_match&&id_match&&exact(dialog,&["начать игру","start game","почати гру","ойынды бастау"]){
        return Observation::CharacterCandidate;
    }
    Observation::Uncertain
}
// Client-relative percent coordinates, not absolute desktop coordinates.
pub const HEADER:[u32;4]=[78,0,100,12];
pub const CENTER:[u32;4]=[24,19,76,48];
pub const DIALOG:[u32;4]=[18,69,82,96];
pub fn relative_crop(w:u32,h:u32,edges:[u32;4])->Option<(u32,u32,u32,u32)>{
    let [x1,y1,x2,y2]=edges;
    if w<320||h<240||x1>=x2||y1>=y2||x2>100||y2>100{return None;}
    let coord=|size:u32,p:u32|((u64::from(size)*u64::from(p))/100) as u32;
    let (a,b,c,d)=(coord(w,x1),coord(h,y1),coord(w,x2),coord(h,y2));
    Some((a,b,c-a,d-b))
}
// Ordinary observations are spaced a minute apart. Only explicit partial
// disconnect anchors or a halt candidate justify a bounded confirmation burst.
pub const NORMAL_SECS:u64=60;
pub const CONFIRM_SECS:u64=8;
#[derive(Default)]
pub struct Cadence { fast_reads:u8 }
impl Cadence {
    pub fn after(&mut self,next:Observation)->u64{
        if next==Observation::Suspicious||next.halt(){
            if self.fast_reads<2 { self.fast_reads+=1;return CONFIRM_SECS; }
        }
        self.fast_reads=0;
        NORMAL_SECS
    }
}
#[derive(Default)]
pub struct Debounce { pending:Option<(Observation,i64)> }
impl Debounce {
    pub fn observe(&mut self,next:Observation,at:i64)->Option<Observation>{
        if matches!(next,Observation::Waiting|Observation::Uncertain|Observation::Suspicious){
            self.pending=None;return Some(if next==Observation::Suspicious{Observation::Uncertain}else{next});
        }
        // Wall time also guards against suspend/resume and backward clock
        // changes. A candidate from a long gap is not consecutive evidence.
        let max_gap=if next.halt(){25}else{90};
        let confirmed=self.pending.is_some_and(|(previous,seen)|previous==next
            && at.checked_sub(seen).is_some_and(|gap|(0..=max_gap).contains(&gap)));
        self.pending=Some((next,at));
        confirmed.then_some(next)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn rows(values:&[&str])->Vec<String>{values.iter().map(|s|s.to_string()).collect()}
    fn target()->Target{Target::new("Phoenix","42","TEST PLAYER",Spawn::Family).unwrap()}
    #[test] fn timeout_requires_three_exact_anchors_and_debounce(){
        let t=target();let center=rows(&["PHOENIX","Нет подключения"]);
        let dialog=rows(&["Соединение разорвано","Timed out","Выйти из игры"]);
        assert_eq!(classify(&t,&[],&center,&dialog),Observation::Timeout);
        assert_eq!(classify(&t,&[],&rows(&["PHOENIX","● Нет подключения"]),&rows(&["! Соединение разорвано","Timed out"])),Observation::Timeout);
        assert_eq!(classify(&t,&[],&rows(&["Нет подключения"]),&dialog),Observation::Suspicious);
        assert_eq!(classify(&t,&[],&center,&rows(&["Timed out"])),Observation::Suspicious);
        let mut d=Debounce::default();
        assert_eq!(d.observe(Observation::Timeout,1),None);
        assert_eq!(d.observe(Observation::Uncertain,2),Some(Observation::Uncertain));
        assert_eq!(d.observe(Observation::Timeout,3),None);
        assert_eq!(d.observe(Observation::Timeout,4),Some(Observation::Timeout));
    }
    #[test] fn evidence_expires_across_sleep_or_clock_reversal(){
        let mut d=Debounce::default();
        assert_eq!(d.observe(Observation::Timeout,100),None);
        assert_eq!(d.observe(Observation::Timeout,180),None);
        assert_eq!(d.observe(Observation::Timeout,170),None);
        assert_eq!(d.observe(Observation::Timeout,178),Some(Observation::Timeout));
    }
    #[test] fn sanctions_unknown_loading_and_false_chat_never_reconnect(){
        let t=target();let center=rows(&["Phoenix","Нет подключения"]);
        assert_eq!(classify(&t,&[],&center,&rows(&["Соединение разорвано","Banned","Timed out"])),Observation::Sanction);
        assert_eq!(classify(&t,&[],&center,&rows(&["Соединение разорвано","Some unreadable reason"])),Observation::DisconnectedUnknown);
        assert_eq!(classify(&t,&rows(&["Majestic","Online: 500 Phoenix","#42"]),&[],&[]),Observation::Connected);
        assert_eq!(classify(&t,&rows(&["Majestic","Online: 500 Phoenix","#424"]),&[],&[]),Observation::IdentityMismatch);
        assert_eq!(classify(&t,&rows(&["Majestic","Online: 500 Phoenix","42"]),&[],&[]),Observation::IdentityUnverified);
        assert_eq!(classify(&t,&rows(&["Majestic","Online: 500 Phoenix","#42"]),&[],&rows(&["Соединение разорвано"])),Observation::Suspicious);
        assert_eq!(classify(&t,&[],&rows(&["Loading"]),&rows(&["Chat: connection lost"])),Observation::Uncertain);
        assert_eq!(classify(&t,&[],&[],&rows(&["TEST PLAYER","#42","Начать игру"])),Observation::CharacterCandidate);
        assert_eq!(classify(&t,&[],&[],&rows(&["TEST PLAYER","#42","#43","Начать игру"])),Observation::Uncertain);
    }
    #[test] fn minute_cadence_bounded_confirmation_and_recovery(){
        let mut c=Cadence::default();
        for observation in [Observation::Connected,Observation::IdentityUnverified,Observation::Waiting,Observation::Uncertain,Observation::CharacterCandidate]{
            for _ in 0..10 {assert_eq!(c.after(observation),60);}
        }
        assert_eq!(c.after(Observation::Suspicious),8);
        assert_eq!(c.after(Observation::Timeout),8);
        assert_eq!(c.after(Observation::Timeout),60);
        assert_eq!(c.after(Observation::Timeout),8);
        assert_eq!(c.after(Observation::Connected),60);
        assert_eq!(c.after(Observation::Sanction),8);
        assert_eq!(c.after(Observation::Uncertain),60);
        assert_eq!(c.after(Observation::IdentityMismatch),8);
        assert_eq!(c.after(Observation::Waiting),60);
        let mut d=Debounce::default();
        assert_eq!(d.observe(Observation::Connected,100),None);
        assert_eq!(d.observe(Observation::Connected,160),Some(Observation::Connected));
        assert_eq!(d.observe(Observation::Connected,255),None);
        assert_eq!(d.observe(Observation::Suspicious,315),Some(Observation::Uncertain));
        assert_eq!(d.observe(Observation::Timeout,323),None);
        assert_eq!(d.observe(Observation::Timeout,331),Some(Observation::Timeout));
        assert_eq!(d.observe(Observation::Sanction,391),None);
        assert_eq!(d.observe(Observation::Sanction,451),None);
    }
    #[test] fn crops_are_client_relative_and_bounded(){
        for (w,h) in [(800,580),(800,600),(1920,1080),(2560,1440),(3840,2160),(3440,1440),(5120,1440),(1280,720)]{
            for r in [HEADER,CENTER,DIALOG]{let (x,y,a,b)=relative_crop(w,h,r).unwrap();assert!(a>0&&b>0&&x+a<=w&&y+b<=h);}
        }
        assert_eq!(relative_crop(800,600,CENTER),Some((192,114,416,174)));
        assert!(relative_crop(200,100,CENTER).is_none());
        assert!(Target::new("Phoenix","0","",Spawn::LastExit).is_none());
    }
}
