// Local milestone announcements. No game input, process memory, hooks or injection.
use super::super::{open, setting, State};
use nexora::{Achievement, Ledger};
use std::{collections::VecDeque, sync::Mutex, time::{Duration,Instant}};
use tauri::{AppHandle, Manager, WebviewWindow};
const TTL:Duration=Duration::from_secs(20);
const MAX_QUEUE:usize=32;
const KEY:&str="achievement_notices";
struct Notice{server:String,scope:String,id:String,locale:String}
static QUEUE:Mutex<VecDeque<Notice>>=Mutex::new(VecDeque::new());
pub struct Snapshot{server:String,scope:String,before:Vec<Achievement>,capital_only:bool}
fn scope(ledger:&Ledger)->String{setting(ledger,"local_profile_id").ok().flatten().unwrap_or_default()}
pub fn before(ledger:&Ledger)->Option<Snapshot>{capture(ledger,false)}
pub fn before_capital(ledger:&Ledger)->Option<Snapshot>{capture(ledger,true)}
fn capture(ledger:&Ledger,capital_only:bool)->Option<Snapshot>{
    let server=ledger.active_server().ok().flatten()?;
    let before=(if capital_only{ledger.capital_achievements(&server)}else{ledger.achievements(&server,super::super::now())}).ok()?;
    Some(Snapshot{server,scope:scope(ledger),before,capital_only})
}
pub fn after(ledger:&mut Ledger,snapshot:Option<Snapshot>){
    let Some(snapshot)=snapshot else{return;};
    if ledger.active_server().ok().flatten().as_deref()!=Some(snapshot.server.as_str())||scope(ledger)!=snapshot.scope{return;}
    let Ok(after)=(if snapshot.capital_only{ledger.capital_achievements(&snapshot.server)}else{ledger.achievements(&snapshot.server,super::super::now())}) else{return;};
    // Notification metadata failure must never make a successful journal
    // operation appear to fail; no unsafe or guessed milestone is emitted.
    let Ok(unlocked)=ledger.record_achievement_unlocks(&snapshot.server,&snapshot.before,after) else{return;};
    if setting(ledger,KEY).ok().flatten().as_deref()==Some("0"){return;}
    let locale=setting(ledger,"ui_locale").ok().flatten().filter(|s|matches!(s.as_str(),"ru"|"uk"|"en"|"kk")).unwrap_or_else(||"ru".into());
    if let Ok(mut queue)=QUEUE.lock(){
        for item in unlocked{
            if queue.len()>=MAX_QUEUE{break;}
            queue.push_back(Notice{server:snapshot.server.clone(),scope:snapshot.scope.clone(),id:item.id,locale:locale.clone()});
        }
    }
}
pub fn can_change(name:&str)->bool{
    matches!(name,"account-add"|"account-edit"|"account-archive"|"entry"|"entry-edit"|
        "reconcile"|"reconcile-total"|"reconcile-multiple"|"goal-add"|"goal-edit"|"goal-archive"|
        "goal-purchase"|"goal-link"|"stock-buy"|"stock-sell"|"trade-add"|"trade-sell"|
        "trade-expense"|"trade-link"|"trade-edit"|"farm-start"|"farm-confirm"|"farm-state"|
        "farm-edit"|"farm-link"|"deposit-add"|"deposit-entry"|"rental-entry")
}
struct Active{label:String,server:String,scope:String,deadline:Instant}
#[derive(Default)]
pub struct Presenter{active:Option<Active>,next_check:Option<Instant>}
impl Presenter{
    pub fn tick(&mut self,app:&AppHandle,state:&State){
        if self.active.as_ref().is_some_and(|a|a.deadline<=Instant::now()||app.get_webview_window(&a.label).is_none()){
            self.dismiss(app);
        }
        if self.active.is_none()&&QUEUE.lock().map(|q|q.is_empty()).unwrap_or(true){return;}
        // The timer/close check above is cheap; do not reopen the SQLite
        // database on every service tick while a notice is visible.
        if self.active.is_some()&&self.next_check.is_some_and(|at|at>Instant::now()){return;}
        self.next_check=Some(Instant::now()+Duration::from_secs(1));
        let Ok(ledger)=open(&state.path)else{self.dismiss(app);return;};
        let server=ledger.active_server().ok().flatten();
        let current_scope=scope(&ledger);
        if setting(&ledger,KEY).ok().flatten().as_deref()==Some("0"){
            self.dismiss(app);
            if let Ok(mut q)=QUEUE.lock(){q.clear();}
            return;
        }
        if self.active.as_ref().is_some_and(|a|Some(&a.server)!=server.as_ref()||a.scope!=current_scope){
            self.dismiss(app);
        }
        if self.active.is_some(){return;}
        let Some(server)=server else{return;};
        let Some(candidate)=QUEUE.lock().ok().and_then(|mut q|{
            q.retain(|n|n.server==server&&n.scope==current_scope);
            q.pop_front()
        })else{return;};
        // A queued achievement may have been corrected before display.
        if !ledger.achievements(&server,super::super::now()).ok().is_some_and(|items|items.iter().any(|a|a.id==candidate.id&&a.completed())){
            return;
        }
        if let Ok(Some(label))=show(app,&candidate){
            self.active=Some(Active{label,server,scope:current_scope,deadline:Instant::now()+TTL});
        }
    }
    fn dismiss(&mut self,app:&AppHandle){
        if let Some(active)=self.active.take(){if let Some(w)=app.get_webview_window(&active.label){let _=w.destroy();}}
    }
}

#[derive(Clone,Copy)]
struct Area{left:i32,top:i32,width:u32,height:u32,scale:f64}
fn geometry(area:Area)->(i32,i32,u32,u32){
    let scale=area.scale.clamp(0.75,4.);
    let gap=(16.*scale).round() as u32;
    let width=((370.*scale).round() as u32).min(area.width.saturating_sub(gap.saturating_mul(2)).max(1));
    let height=((124.*scale).round() as u32).min(area.height.saturating_sub(gap.saturating_mul(2)).max(1));
    (area.left.saturating_add(area.width.saturating_sub(width+gap) as i32),
     area.top.saturating_add(area.height.saturating_sub(height+gap) as i32),width,height)
}
fn fallback_area(app:&AppHandle)->Option<Area>{
    let monitor=app.get_webview_window("main").and_then(|w|w.current_monitor().ok().flatten())
        .or_else(||app.primary_monitor().ok().flatten())?;
    let area=monitor.work_area();
    Some(Area{left:area.position.x,top:area.position.y,width:area.size.width,height:area.size.height,scale:monitor.scale_factor()})
}
#[cfg(windows)]
fn game_area(app:&AppHandle)->Option<Area>{
    use std::collections::HashSet;
    use windows_sys::Win32::{
        Foundation::{CloseHandle,HWND,INVALID_HANDLE_VALUE,RECT,LPARAM},
        Graphics::Gdi::{GetMonitorInfoW,MonitorFromWindow,MONITORINFO,MONITOR_DEFAULTTONEAREST},
        System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot,Process32FirstW,Process32NextW,PROCESSENTRY32W,TH32CS_SNAPPROCESS},
        UI::{HiDpi::GetDpiForWindow,WindowsAndMessaging::{EnumWindows,GetForegroundWindow,GetWindowRect,GetWindowThreadProcessId,IsIconic,IsWindowVisible}},
    };
    struct Search{pids:HashSet<u32>,foreground:HWND,best:HWND,score:u64}
    unsafe extern "system" fn inspect(hwnd:HWND,context:LPARAM)->i32{
        let search=&mut *(context as *mut Search);
        if IsWindowVisible(hwnd)==0||IsIconic(hwnd)!=0{return 1;}
        let mut pid=0;GetWindowThreadProcessId(hwnd,&mut pid);
        if !search.pids.contains(&pid){return 1;}
        let mut rect:RECT=std::mem::zeroed();
        if GetWindowRect(hwnd,&mut rect)==0{return 1;}
        let width=rect.right.saturating_sub(rect.left);
        let height=rect.bottom.saturating_sub(rect.top);
        if width<100||height<100{return 1;}
        let score=if hwnd==search.foreground{u64::MAX}else{width as u64*height as u64};
        if score>search.score{search.score=score;search.best=hwnd;}
        1
    }
    unsafe{
        let snapshot=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0);
        if snapshot==INVALID_HANDLE_VALUE{return None;}
        let mut item=PROCESSENTRY32W{dwSize:std::mem::size_of::<PROCESSENTRY32W>() as u32,..Default::default()};
        let mut pids=HashSet::new();
        let mut next=Process32FirstW(snapshot,&mut item);
        while next!=0{
            let n=item.szExeFile.iter().position(|c|*c==0).unwrap_or(item.szExeFile.len());
            let name=String::from_utf16_lossy(&item.szExeFile[..n]);
            if crate::game_monitor::GAME_PROCESSES.split(',').any(|allowed|allowed.trim().eq_ignore_ascii_case(&name)){pids.insert(item.th32ProcessID);}
            next=Process32NextW(snapshot,&mut item);
        }
        CloseHandle(snapshot);
        if pids.is_empty(){return None;}
        let mut search=Search{pids,foreground:GetForegroundWindow(),best:std::ptr::null_mut(),score:0};
        EnumWindows(Some(inspect),(&mut search as *mut Search) as LPARAM);
        if search.best.is_null(){return None;}
        let monitor=MonitorFromWindow(search.best,MONITOR_DEFAULTTONEAREST);
        let mut info:MONITORINFO=std::mem::zeroed();info.cbSize=std::mem::size_of::<MONITORINFO>() as u32;
        if monitor.is_null()||GetMonitorInfoW(monitor,&mut info)==0{return None;}
        let rect=info.rcWork;
        let width=rect.right.checked_sub(rect.left)?;let height=rect.bottom.checked_sub(rect.top)?;
        if width<=0||height<=0{return None;}
        let dpi=GetDpiForWindow(search.best);
        // The game may be DPI-unaware: prefer the actual Tauri monitor scale
        // at the selected work area's physical center.
        let center=(i64::from(rect.left)+i64::from(width)/2,i64::from(rect.top)+i64::from(height)/2);
        let scale=app.available_monitors().ok().and_then(|monitors|monitors.into_iter().find(|m|{
            let p=m.position();let s=m.size();let (x,y)=(i64::from(p.x),i64::from(p.y));
            center.0>=x&&center.0<x+i64::from(s.width)&&center.1>=y&&center.1<y+i64::from(s.height)
        }).map(|m|m.scale_factor())).unwrap_or(if dpi>0{dpi as f64/96.}else{1.});
        Some(Area{left:rect.left,top:rect.top,width:width as u32,height:height as u32,scale})
    }
}
#[cfg(not(windows))]
fn game_area(_app:&AppHandle)->Option<Area>{None}
fn show(app:&AppHandle,notice:&Notice)->tauri::Result<Option<String>>{
    let Some(area)=game_area(app).or_else(||fallback_area(app))else{return Ok(None);};
    let (x,y,width,height)=geometry(area);
    // IDs and locale are generated by the local achievement catalog, not
    // user content. The notice does not request or expose any private ledger.
    let label=format!("achievement-notice-{}",uuid::Uuid::new_v4());
    let page=format!("index.html?view=achievement&id={}&locale={}",notice.id,notice.locale);
    let window=crate::update_paths::auxiliary(app,&label,page)
        .title("NEXORA · Achievement").inner_size(width as f64/area.scale,height as f64/area.scale)
        .resizable(false).skip_taskbar(true).always_on_top(true).focused(false).build()?;
    if let Err(e)=window.set_position(tauri::PhysicalPosition::new(x,y)).and_then(|_|window.set_size(tauri::PhysicalSize::new(width,height))){
        let _=window.destroy();return Err(e);
    }
    if let Err(e)=show_without_activation(&window){let _=window.destroy();return Err(e);}
    Ok(Some(label))
}
#[cfg(windows)]
fn show_without_activation(window:&WebviewWindow)->tauri::Result<()>{
    let owned=window.clone();
    window.run_on_main_thread(move||{
        use windows_sys::Win32::{
            Foundation::HWND,
            UI::{Shell::{DefSubclassProc,RemoveWindowSubclass,SetWindowSubclass},WindowsAndMessaging::*},
        };
        unsafe extern "system" fn no_activate(hwnd:HWND,message:u32,wparam:usize,lparam:isize,subclass:usize,_:usize)->isize{
            if message==WM_MOUSEACTIVATE{return MA_NOACTIVATE as isize;}
            if message==WM_NCDESTROY{RemoveWindowSubclass(hwnd,Some(no_activate),subclass);}
            DefSubclassProc(hwnd,message,wparam,lparam)
        }
        if let Ok(hwnd)=owned.hwnd(){
            let hwnd=hwnd.0.cast();
            unsafe{
                let style=GetWindowLongPtrW(hwnd,GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd,GWL_EXSTYLE,style|WS_EX_NOACTIVATE as isize|WS_EX_TOOLWINDOW as isize);
                SetWindowSubclass(hwnd,Some(no_activate),2,0);
                crate::update_paths::apply_auxiliary_frame(&owned);
                SetWindowPos(hwnd,HWND_TOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_FRAMECHANGED);
                ShowWindow(hwnd,SW_SHOWNOACTIVATE);
            }
        }
    })
}
#[cfg(not(windows))]
fn show_without_activation(window:&WebviewWindow)->tauri::Result<()>{window.show()}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn positions_in_negative_origin_high_dpi_monitor(){
        let area=Area{left:-2560,top:0,width:2560,height:1400,scale:1.5};
        assert_eq!(geometry(area),(-579,1190,555,186));
    }
    #[test] fn clamps_small_work_area(){
        let (x,y,w,h)=geometry(Area{left:-300,top:100,width:300,height:110,scale:1.25});
        assert!(x>=-300&&y>=100&&x+w as i32<=0&&y+h as i32<=210);
    }
}
