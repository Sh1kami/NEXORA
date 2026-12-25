use std::{cell::RefCell, collections::HashMap};
use windows::{
    Foundation::{IPropertyValue, PropertyValue},
    Graphics::Effects::{
        IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl,
    },
    System::{DispatcherQueue, DispatcherQueueController},
    UI::Composition::{
        CompositionCapabilities, CompositionEffectBrush, CompositionEffectSourceParameter, CompositionGetValueStatus,
        CompositionRoundedRectangleGeometry, Compositor, Desktop::DesktopWindowTarget, SpriteVisual,
    },
    UI::ViewManagement::UISettings,
    Win32::{
        Foundation::{E_INVALIDARG, HWND},
        Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmIsCompositionEnabled, DwmSetWindowAttribute},
        System::WinRT::{
            Composition::ICompositorDesktopInterop,
            CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
            DispatcherQueueOptions,
            Graphics::Direct2D::{
                GRAPHICS_EFFECT_PROPERTY_MAPPING, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
                IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
            },
        },
    },
    core::{Error, GUID, HSTRING, Interface, PCWSTR, implement},
};
use windows_collections::IIterable;
use windows_numerics::Vector2;

// CLSID_D2D1GaussianBlur from d2d1effects.h. Only the effect descriptor is needed here.
const GAUSSIAN_BLUR: GUID = GUID::from_u128(0x1feb6d69_2fe6_4ac9_8c58_1d7f93e7a6a5);

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct GaussianBlur {
    name: std::sync::Mutex<HSTRING>,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for GaussianBlur_Impl {}
impl IGraphicsEffect_Impl for GaussianBlur_Impl {
    fn Name(&self) -> windows::core::Result<HSTRING> {
        Ok(self
            .name
            .lock()
            .map_err(|_| Error::from(E_INVALIDARG))?
            .clone())
    }

    fn SetName(&self, name: &HSTRING) -> windows::core::Result<()> {
        *self.name.lock().map_err(|_| Error::from(E_INVALIDARG))? = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for GaussianBlur_Impl {
    fn GetEffectId(&self) -> windows::core::Result<GUID> {
        Ok(GAUSSIAN_BLUR)
    }

    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> windows::core::Result<()> {
        if name.is_null()
            || index.is_null()
            || mapping.is_null()
            || !unsafe { name.to_string() }.is_ok_and(|value| value == "BlurAmount")
        {
            return Err(Error::from(E_INVALIDARG));
        }
        unsafe {
            index.write(0);
            mapping.write(GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT);
        }
        Ok(())
    }

    fn GetPropertyCount(&self) -> windows::core::Result<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> windows::core::Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(1.0)?,
            1 => PropertyValue::CreateUInt32(1)?, // D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED
            2 => PropertyValue::CreateUInt32(1)?, // D2D1_BORDER_MODE_HARD
            _ => return Err(Error::from(E_INVALIDARG)),
        }
        .cast()
    }

    fn GetSource(&self, index: u32) -> windows::core::Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(Error::from(E_INVALIDARG))
        }
    }

    fn GetSourceCount(&self) -> windows::core::Result<u32> {
        Ok(1)
    }
}

struct Backdrop {
    _compositor: Compositor,
    _target: DesktopWindowTarget,
    brush: CompositionEffectBrush,
    visual: SpriteVisual,
    // The native host brush is behind WebView2; CSS clipping cannot clip it.
    main_clip: Option<CompositionRoundedRectangleGeometry>,
}

// Keep the same DIP radius as --main-window-radius in ui/src/liquid.css.
const MAIN_CORNER_DIP: f32 = 26.0;

#[derive(Clone, Copy, PartialEq)]
struct MainFrame {
    handle: isize,
    width: i32,
    height: i32,
    client_x: i32,
    client_y: i32,
    client_width: i32,
    client_height: i32,
    radius: f32,
    maximized: bool,
}

impl MainFrame {
    fn read(window: &tauri::WebviewWindow) -> Option<Self> {
        use windows_sys::Win32::{Foundation::{RECT,POINT}, Graphics::Gdi::ClientToScreen,
            UI::WindowsAndMessaging::{GetClientRect, GetWindowRect, IsIconic, IsZoomed}};
        if window.label() != "main" { return None; }
        let hwnd=window.hwnd().ok()?.0.cast();
        let scale=window.scale_factor().ok().filter(|value|value.is_finite()&&*value>0.0).unwrap_or(1.0) as f32;
        unsafe {
            // A minimized HWND can have off-screen/sentinel dimensions.
            if IsIconic(hwnd)!=0 { return None; }
            let mut outer=RECT{left:0,top:0,right:0,bottom:0};
            let mut client=RECT{left:0,top:0,right:0,bottom:0};
            let mut origin=POINT{x:0,y:0};
            if GetWindowRect(hwnd,&mut outer)==0||GetClientRect(hwnd,&mut client)==0||ClientToScreen(hwnd,&mut origin)==0 {return None;}
            let (client_x,client_y)=(origin.x-outer.left,origin.y-outer.top);
            let (width,height)=(outer.right-outer.left,outer.bottom-outer.top);
            let (client_width,client_height)=(client.right-client.left,client.bottom-client.top);
            if width<2||height<2||client_width<2||client_height<2{return None;}
            let maximized=IsZoomed(hwnd)!=0;
            let radius=if maximized{0.0}else{(MAIN_CORNER_DIP*scale).min(width.min(height).min(client_width).min(client_height) as f32/2.0)};
            Some(Self{handle:hwnd as isize,width,height,client_x,client_y,client_width,client_height,radius,maximized})
        }
    }

    // Main config uses shadow:false: Tao keeps its native resize hit testing
    // but WM_NCCALCSIZE no longer reserves a painted non-client shadow strip.
    // The restored HWND, WebView client and native visual then share one frame.
    // GDI region gives transparent corners without changing window styles.
    fn set_region(self) -> bool {
        use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
        let hwnd=self.handle as windows_sys::Win32::Foundation::HWND;
        unsafe {
            if self.maximized{
                return SetWindowRgn(hwnd,std::ptr::null_mut(),1)!=0;
            }
            let diameter=(2.0*self.radius).round().max(1.0) as i32;
            // External desktop shells can reintroduce a non-client margin
            // even for a shadow-free window. Clip the actual translated
            // client, not that foreign decorative strip.
            let left=self.client_x.max(0);
            let top=self.client_y.max(0);
            let right=(self.client_x+self.client_width).min(self.width);
            let bottom=(self.client_y+self.client_height).min(self.height);
            if right-left<2||bottom-top<2{return false;}
            let region=CreateRoundRectRgn(left,top,right,bottom,diameter,diameter);
            if region.is_null(){return false;}
            if SetWindowRgn(hwnd,region,1)==0{
                DeleteObject(region);return false;
            }
            // Windows owns the region after successful SetWindowRgn.
            true
        }
    }
}

// The WebView owns title and controls. Reject unintended non-client paint
// styles but retain WS_THICKFRAME and the native system/min/max capability.
// USER32 derives WS_EX_WINDOWEDGE from WS_THICKFRAME when no STATICEDGE is
// present. Removing that metadata via SetWindowLongPtr cannot work while
// the window remains resizable; doing so on every focus could trigger a
// needless SWP_FRAMECHANGED and repaint the glass edge.
// The actual client geometry, WM_NCPAINT and DWM policy below suppress the
// frame itself. WS_EX_WINDOWEDGE is only tolerated with WS_THICKFRAME.
const MAIN_CAPTION_STYLE:u32=windows_sys::Win32::UI::WindowsAndMessaging::WS_CAPTION;
const MAIN_FORBIDDEN_EDGE_EX_STYLE:u32={
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    WS_EX_CONTEXTHELP|WS_EX_CLIENTEDGE|WS_EX_STATICEDGE|WS_EX_DLGMODALFRAME
};

fn main_edge_ex_mask(style:u32)->u32{
    use windows_sys::Win32::UI::WindowsAndMessaging::{WS_THICKFRAME,WS_EX_WINDOWEDGE};
    MAIN_FORBIDDEN_EDGE_EX_STYLE|if style&WS_THICKFRAME==0{WS_EX_WINDOWEDGE}else{0}
}

fn strip_main_caption_styles(hwnd:windows_sys::Win32::Foundation::HWND)->bool{
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe{
        let mut changed=false;
        for index in [GWL_STYLE,GWL_EXSTYLE]{
            let mask=if index==GWL_STYLE{MAIN_CAPTION_STYLE}else{
                main_edge_ex_mask(GetWindowLongPtrW(hwnd,GWL_STYLE) as u32)
            };
            let before=GetWindowLongPtrW(hwnd,index);
            if before&mask as isize!=0{
                SetWindowLongPtrW(hwnd,index,before&!(mask as isize));
                // SetWindowLongPtr returns the prior value, not the effective
                // style. Re-read; a failed/no-op change must not recalc frame.
                changed|=GetWindowLongPtrW(hwnd,index)!=before;
            }
        }
        changed
    }
}

// Tao already uses a documented frameless WM_NCCALCSIZE contract. Reassert
// it without permitting a second native title/control layer behind the
// transparent WebView. WM_NCACTIVATE's -1 lParam prevents frame repaint.
unsafe extern "system" fn main_frame_subclass(
    hwnd:windows_sys::Win32::Foundation::HWND,msg:u32,wparam:usize,lparam:isize,id:usize,_:usize
)->isize{
    use windows_sys::Win32::{Foundation::{POINT,RECT},Graphics::Gdi::ClientToScreen,
        UI::{Shell::{DefSubclassProc,RemoveWindowSubclass},
            HiDpi::{GetDpiForWindow,GetSystemMetricsForDpi},
            WindowsAndMessaging::*}};
    if msg==WM_STYLECHANGING&&lparam!=0{
        let mask=match wparam as i32{
            GWL_STYLE=>MAIN_CAPTION_STYLE,
            GWL_EXSTYLE=>main_edge_ex_mask(GetWindowLongPtrW(hwnd,GWL_STYLE) as u32),
            _=>0
        };
        if mask!=0{
            (*(lparam as *mut STYLESTRUCT)).styleNew&=!mask;
            let result=DefSubclassProc(hwnd,msg,wparam,lparam);
            // The remainder of the chain can normalize styles as well.
            (*(lparam as *mut STYLESTRUCT)).styleNew&=!mask;
            return result;
        }
    }
    if msg==WM_NCDESTROY{
        RemoveWindowSubclass(hwnd,Some(main_frame_subclass),id);
    }
    if msg==WM_NCPAINT{return 0;}
    if msg==WM_NCACTIVATE{return DefSubclassProc(hwnd,msg,wparam,-1);}
    if IsZoomed(hwnd)==0&&IsIconic(hwnd)==0{
        // Leave maximized/snap work-area calculation with Tao/Windows.
        if msg==WM_NCCALCSIZE{return 0;}
        if msg==WM_NCHITTEST&&GetWindowLongPtrW(hwnd,GWL_STYLE)&WS_THICKFRAME as isize!=0{
            let mut client=std::mem::zeroed::<RECT>();
            let mut origin=POINT{x:0,y:0};
            if GetClientRect(hwnd,&mut client)!=0&&ClientToScreen(hwnd,&mut origin)!=0{
                let right=origin.x+client.right-client.left;
                let bottom=origin.y+client.bottom-client.top;
                // The custom aligned client owns all restored resize edges,
                // including when a foreign shell has inset the client.
                let x=(lparam as u16 as i16) as i32;
                let y=((lparam>>16) as u16 as i16) as i32;
                let dpi=GetDpiForWindow(hwnd).max(96);
                let bx=GetSystemMetricsForDpi(SM_CXFRAME,dpi).max(4);
                let by=GetSystemMetricsForDpi(SM_CYFRAME,dpi).max(4);
                if x>=origin.x&&x<right&&y>=origin.y&&y<bottom{
                    let (l,r,t,b)=(x-origin.x<bx,right-x<=bx,y-origin.y<by,bottom-y<=by);
                    let hit=match(l,r,t,b){
                        (true,_,true,_)=>HTTOPLEFT,(_,true,true,_)=>HTTOPRIGHT,
                        (true,_,_,true)=>HTBOTTOMLEFT,(_,true,_,true)=>HTBOTTOMRIGHT,
                        (true,_,_,_)=>HTLEFT,(_,true,_,_)=>HTRIGHT,
                        (_,_,true,_)=>HTTOP,(_,_,_,true)=>HTBOTTOM,_=>HTCLIENT,
                    };
                    if hit!=HTCLIENT{return hit as isize;}
                }
            }
        }
    }
    DefSubclassProc(hwnd,msg,wparam,lparam)
}

fn suppress_system_frame(handle:isize){
    use windows::Win32::Graphics::Dwm::{DWMWA_ALLOW_NCPAINT,DWMWA_BORDER_COLOR,DWMWA_NCRENDERING_POLICY,
        DWMWA_WINDOW_CORNER_PREFERENCE,DWMNCRP_DISABLED,DWMWCP_DONOTROUND};
    let none:u32=0xfffffffe;
    let ncpaint:i32=0;
    let policy=DWMNCRP_DISABLED;
    let hwnd=HWND(handle as *mut _);
    unsafe{
        // Border color NONE alone only removes the thin system border.
        // A translucent fully client-owned window can still expose a tinted
        // non-client resize-frame behind the WebView on some Windows shells.
        // Disable DWM's non-client rendering for this HWND, not composition
        // or the independent client HostBackdropBrush. Keep WS_THICKFRAME
        // and Tao's native hit-testing/maximize behavior intact.
        let _=DwmSetWindowAttribute(hwnd,DWMWA_NCRENDERING_POLICY,(&raw const policy).cast(),4);
        let _=DwmSetWindowAttribute(hwnd,DWMWA_ALLOW_NCPAINT,(&raw const ncpaint).cast(),4);
        let _=DwmSetWindowAttribute(hwnd,DWMWA_BORDER_COLOR,(&raw const none).cast(),4);
        // Our explicit 26 DIP region is the sole outer corner shape.
        let corner=DWMWCP_DONOTROUND;
        let _=DwmSetWindowAttribute(hwnd,DWMWA_WINDOW_CORNER_PREFERENCE,(&raw const corner).cast(),4);
    }
}

// The pinned Wry WebView2 container resizes using ASYNCWINDOWPOS. If a
// desktop shell or DPI transition leaves that *actual child* inset, correct
// only the verified direct child and its documented controller bounds.
fn align_main_webview(window:&tauri::WebviewWindow){
    let Ok(hwnd)=window.hwnd() else{return;};
    let main=hwnd.0 as isize;
    let _=window.with_webview(move|webview|{
        use windows_sys::Win32::{Foundation::{POINT,RECT as SysRect},Graphics::Gdi::ClientToScreen,
            UI::WindowsAndMessaging::*};
        use windows::Win32::Foundation::RECT;
        let parent=main as windows_sys::Win32::Foundation::HWND;
        let controller=webview.controller();
        let mut container=HWND::default();
        unsafe{
            if IsIconic(parent)!=0||controller.ParentWindow(&mut container).is_err(){return;}
            let child:windows_sys::Win32::Foundation::HWND=container.0.cast();
            if child.is_null()||GetParent(child)!=parent||GetWindowLongPtrW(child,GWL_STYLE)&WS_CHILD as isize==0{return;}
            let(mut client,mut actual)=(std::mem::zeroed::<SysRect>(),std::mem::zeroed::<SysRect>());
            let mut origin=POINT{x:0,y:0};
            if GetClientRect(parent,&mut client)==0||GetWindowRect(child,&mut actual)==0||ClientToScreen(parent,&mut origin)==0{return;}
            let(w,h)=(client.right-client.left,client.bottom-client.top);
            if w<2||h<2{return;}
            let inset=(actual.left,actual.top,actual.right,actual.bottom)!=(origin.x,origin.y,origin.x+w,origin.y+h);
            let mut bounds=RECT::default();
            let wrong_bounds=controller.Bounds(&mut bounds).is_err()||(bounds.left,bounds.top,bounds.right,bounds.bottom)!=(0,0,w,h);
            if inset||wrong_bounds{
                let _=controller.SetBounds(RECT{left:0,top:0,right:w,bottom:h});
                if inset{
                    let _=SetWindowPos(child,std::ptr::null_mut(),0,0,w,h,SWP_NOACTIVATE|SWP_NOZORDER);
                }
                let _=controller.NotifyParentWindowPositionChanged();
            }
        }
    });
}

pub fn sync_main_frame(window:&tauri::WebviewWindow,notify:bool) {
    use tauri::Emitter;
    if window.label()!="main"{return;}
    let chrome_changed=if let Ok(hwnd)=window.hwnd(){
        use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos,SWP_FRAMECHANGED,SWP_NOMOVE,SWP_NOSIZE,SWP_NOACTIVATE,SWP_NOZORDER};
        let raw=hwnd.0.cast();
        let changed=strip_main_caption_styles(raw);
        // Only a real forbidden style change forces a frame recalculation.
        if changed{unsafe{let _=SetWindowPos(raw,std::ptr::null_mut(),0,0,0,0,SWP_FRAMECHANGED|SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_NOZORDER);}}
        changed
    }else{false};
    let Some(frame)=MainFrame::read(window) else{return;};
    // Set the cache before SetWindowRgn, which can synchronously deliver
    // another window-position notification for the same size.
    let (changed,maximized_changed)=MAIN_FRAME.with(|entry|{
        let mut stored=entry.borrow_mut();
        let changed=stored.as_ref()!=Some(&frame);
        let maximized_changed=stored.is_none_or(|previous|previous.maximized!=frame.maximized||previous.handle!=frame.handle);
        if changed{*stored=Some(frame);}
        (changed,maximized_changed)
    });
    if changed {
        if !frame.set_region(){ MAIN_FRAME.with(|entry|{*entry.borrow_mut()=None;}); }
        WINDOWS.with(|slot|{
            if let Ok(windows)=slot.try_borrow(){
                if let Some((handle,backdrop))=windows.get("main"){
                    if *handle==frame.handle{let _=backdrop.clip_frame(frame);}
                }
            }
        });
    }
    if changed||notify||chrome_changed{
        align_main_webview(window);
        // SetWindowRgn/child bounds updates can repopulate the thin system
        // border on customized shells; always finish by suppressing it.
        suppress_system_frame(frame.handle);
    }
    if notify||maximized_changed {
        let _=window.emit("nexora-window-state",frame.maximized);
    }
}

pub fn install_main_frame(window:&tauri::WebviewWindow){
    use windows_sys::Win32::UI::{Shell::SetWindowSubclass,WindowsAndMessaging::{
        SetWindowPos,SWP_FRAMECHANGED,SWP_NOMOVE,SWP_NOSIZE,SWP_NOACTIVATE,SWP_NOZORDER}};
    // The config also specifies shadow:false. Apply it at runtime before
    // showing the WebView and recalculate the native frame.
    let _=window.set_shadow(false);
    if let Ok(hwnd)=window.hwnd(){
        let raw=hwnd.0.cast();
        unsafe{
            if SetWindowSubclass(raw,Some(main_frame_subclass),0x4e5801,0)!=0{
                strip_main_caption_styles(raw);
                let _=SetWindowPos(raw,std::ptr::null_mut(),0,0,0,0,
                    SWP_FRAMECHANGED|SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_NOZORDER);
            }
        }
    }
    let owned=window.clone();
    window.on_window_event(move|event|{
        if matches!(event,tauri::WindowEvent::Focused(true)){
            // Some desktop customizers repaint the edge on activation.
            sync_main_frame(&owned,true);
        }else if matches!(event,tauri::WindowEvent::Resized(_)|tauri::WindowEvent::ScaleFactorChanged{..}){
            sync_main_frame(&owned,false);
        }
    });
    sync_main_frame(window,true);
}

fn blur_curve(strength: u8) -> (f32, f32) {
    let normalized = f32::from(strength.min(100)) / 100.0;
    let ramp = (normalized / 0.20).min(1.0);
    // A host backdrop can have a visible baseline when activated. Fade its
    // native contribution over the low end while increasing the real radius.
    (
        60.0 * normalized.powf(1.5),
        ramp * ramp * (3.0 - 2.0 * ramp),
    )
}

// The host brush can silently return black even after successful API
// calls. Never give that optional main-window visual the entire backdrop.
fn visual_opacity(opacity:f32,main:bool)->f32{
    if main{opacity*0.55}else{opacity}
}

#[derive(serde::Serialize)]
#[serde(tag="state",rename_all="kebab-case")]
pub enum BackdropOutcome{
    Clear,
    Active,
    Fallback{reason:&'static str},
}

fn server_edition()->bool{
    use windows_sys::Win32::System::SystemInformation::{GetVersionExW,OSVERSIONINFOEXW};
    let mut version=unsafe{std::mem::zeroed::<OSVERSIONINFOEXW>()};
    version.dwOSVersionInfoSize=std::mem::size_of::<OSVERSIONINFOEXW>() as u32;
    // Real product type: server (3) or domain controller (2).
    (unsafe{GetVersionExW((&mut version as *mut OSVERSIONINFOEXW).cast())})!=0
        && matches!(version.wProductType,2|3)
}

fn remote_session()->bool{
    use windows_sys::Win32::{System::RemoteDesktop::{
        WTSQuerySessionInformationW,WTSFreeMemory,WTSClientProtocolType,
        WTS_CURRENT_SERVER_HANDLE,WTS_CURRENT_SESSION},
        UI::WindowsAndMessaging::{GetSystemMetrics,SM_REMOTESESSION}};
    if unsafe{GetSystemMetrics(SM_REMOTESESSION)}!=0{return true;}
    let mut buffer=std::ptr::null_mut::<u16>();
    let mut bytes=0u32;
    let ok=unsafe{WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE,WTS_CURRENT_SESSION,
        WTSClientProtocolType,&mut buffer,&mut bytes)};
    let remote=ok!=0&&!buffer.is_null()&&bytes>=2&&matches!(unsafe{*buffer},1|2);
    if !buffer.is_null(){unsafe{WTSFreeMemory(buffer.cast());}}
    remote
}

fn clear_only_reason()->Option<&'static str>{
    // Explicit NEXORA support policy: real hosted Server pixels returned
    // opaque black despite API success. Do not claim Windows disables all
    // effects there; choose usable transparent glass on that product type.
    if server_edition(){return Some("server-policy");}
    if remote_session(){return Some("remote-session");}
    if unsafe{DwmIsCompositionEnabled()}.is_ok_and(|enabled|!enabled.as_bool()){
        return Some("compositor-disabled");
    }
    if UISettings::new().and_then(|settings|settings.AdvancedEffectsEnabled()).is_ok_and(|enabled|!enabled){
        return Some("policy-disabled");
    }
    // GetForCurrentView can be unavailable in Win32. API errors are not
    // evidence of unsupported hardware; only explicit false qualifies.
    if let Ok(capabilities)=CompositionCapabilities::GetForCurrentView(){
        if capabilities.AreEffectsSupported().is_ok_and(|supported|!supported){return Some("effects-unsupported");}
        if capabilities.AreEffectsFast().is_ok_and(|fast|!fast){return Some("effects-slow");}
    }
    None
}

thread_local! {
    static QUEUE: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) };
    static MAIN_FRAME: RefCell<Option<MainFrame>> = const { RefCell::new(None) };
    static WINDOWS: RefCell<HashMap<String, (isize, Backdrop)>> = RefCell::new(HashMap::new());
}

fn enable_host_brush(hwnd: HWND, enable: bool) -> windows::core::Result<()> {
    let flag = i32::from(enable);
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            (&raw const flag).cast(),
            4,
        )
    }
}

impl Backdrop {
    fn new(hwnd: HWND, main:bool) -> windows::core::Result<Self> {
        if DispatcherQueue::GetForCurrentThread().is_err() {
            let dispatcher = unsafe {
                CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                })?
            };
            QUEUE.with(|queue| queue.replace(Some(dispatcher)));
        }
        let compositor = Compositor::new()?;
        let source = HSTRING::from("HostBackdrop");
        let descriptor: IGraphicsEffect = GaussianBlur {
            name: std::sync::Mutex::new(HSTRING::from("Blur")),
            source: CompositionEffectSourceParameter::Create(&source)?.cast()?,
        }
        .into();
        let properties: IIterable<HSTRING> = vec![HSTRING::from("Blur.BlurAmount")].into();
        let factory = compositor.CreateEffectFactoryWithProperties(&descriptor, &properties)?;
        factory.ExtendedError()?.ok()?;
        let brush = factory.CreateBrush()?;
        brush.SetSourceParameter(&source, &compositor.CreateHostBackdropBrush()?)?;
        let visual = compositor.CreateSpriteVisual()?;
        visual.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        visual.SetIsVisible(false)?;
        visual.SetBrush(&brush)?;
        // Geometry clips are optional on older Windows. The HWND region
        // still clips the actual window; never disable ordinary backdrop
        // support solely because a newer composition API is unavailable.
        let main_clip=if main {
            (|| -> windows::core::Result<CompositionRoundedRectangleGeometry> {
                let shape=compositor.CreateRoundedRectangleGeometry()?;
                let clip=compositor.CreateGeometricClipWithGeometry(&shape)?;
                visual.SetClip(&clip)?;
                Ok(shape)
            })().ok()
        }else{None};
        // A non-topmost target composites underneath the windowed WebView2 child.
        let target = unsafe {
            compositor
                .cast::<ICompositorDesktopInterop>()?
                .CreateDesktopWindowTarget(hwnd, false)?
        };
        target.SetRoot(&visual)?;
        Ok(Self {
            _compositor: compositor,
            _target: target,
            brush,
            visual,
            main_clip,
        })
    }

    fn clip_frame(&self,frame:MainFrame)->windows::core::Result<()>{
        if let Some(shape)=&self.main_clip{
            shape.SetSize(Vector2{X:frame.client_width as f32,Y:frame.client_height as f32})?;
            shape.SetCornerRadius(Vector2{X:frame.radius,Y:frame.radius})?;
        }
        Ok(())
    }

    fn radius(&self, strength: u8, main:bool) -> windows::core::Result<()> {
        if strength == 0 {
            self.visual.SetOpacity(0.0)?;
            self.visual.SetIsVisible(false)?;
            return if self.visual.IsVisible()? {
                Err(Error::from(E_INVALIDARG))
            } else {
                Ok(())
            };
        }
        let property = HSTRING::from("Blur.BlurAmount");
        let (radius, opacity) = blur_curve(strength);
        let opacity=visual_opacity(opacity,main);
        let properties = self.brush.Properties()?;
        properties.InsertScalar(&property, radius)?;
        let mut actual = 0.0;
        if properties.TryGetScalar(&property, &mut actual)? != CompositionGetValueStatus::Succeeded
            || (actual - radius).abs() > 0.01
        {
            return Err(Error::from(E_INVALIDARG));
        }
        self.visual.SetOpacity(opacity)?;
        if (self.visual.Opacity()? - opacity).abs() > 0.001 {
            return Err(Error::from(E_INVALIDARG));
        }
        self.visual.SetIsVisible(true)
    }
}

#[cfg(test)]
mod tests {
    use super::{blur_curve,visual_opacity};
    #[test]
    fn native_blur_starts_gently_and_increases_monotonically() {
        assert_eq!(blur_curve(0), (0.0, 0.0));
        assert_eq!(blur_curve(100), (60.0, 1.0));
        assert!(blur_curve(1).0 < 0.1 && blur_curve(1).1 < 0.01);
        for strength in 1..=100 {
            let (previous_radius, previous_opacity) = blur_curve(strength - 1);
            let (radius, opacity) = blur_curve(strength);
            assert!(radius > previous_radius && opacity >= previous_opacity && opacity <= 1.0);
            assert!(visual_opacity(opacity,true)<=0.55);
            assert!(visual_opacity(opacity,true)>=visual_opacity(previous_opacity,true));
            assert_eq!(visual_opacity(opacity,false),opacity);
        }
    }
}

fn clear(layer: &mut HashMap<String,(isize,Backdrop)>,label:&str,hwnd:HWND)->Result<(),String>{
    if let Some((_,backdrop))=layer.remove(label){
        let _=backdrop.radius(0,label=="main");
        // Drop the target even if hiding its visual failed.
        drop(backdrop);
        enable_host_brush(hwnd,false).map_err(|error|error.to_string())?;
        if label=="main"{suppress_system_frame(hwnd.0 as isize);}
    }
    Ok(())
}

pub fn set(window: &tauri::WebviewWindow, strength: u8) -> Result<BackdropOutcome, String> {
    let hwnd = HWND(window.hwnd().map_err(|error| error.to_string())?.0.cast());
    let main_frame=MainFrame::read(window);
    WINDOWS.with(|slot| {
        let mut windows = slot.borrow_mut();
        let label = window.label();
        let handle = hwnd.0 as isize;
        if windows
            .get(label)
            .is_some_and(|(stored, _)| *stored != handle)
        {
            windows.remove(label);
        }
        if strength==0{
            clear(&mut windows,label,hwnd)?;
            return Ok(BackdropOutcome::Clear);
        }
        if let Some(reason)=clear_only_reason(){
            clear(&mut windows,label,hwnd)?;
            return Ok(BackdropOutcome::Fallback{reason});
        }
        if !windows.contains_key(label) {
            if let Err(error)=enable_host_brush(hwnd,true){
                let _=enable_host_brush(hwnd,false);
                return Err(error.to_string());
            }
            match Backdrop::new(hwnd,label=="main") {
                Ok(backdrop) => {
                    windows.insert(label.to_owned(), (handle, backdrop));
                }
                Err(error) => {
                    enable_host_brush(hwnd,false).map_err(|cleanup|cleanup.to_string())?;
                    return Err(error.to_string());
                }
            }
        }
        let (_, backdrop) = windows.get(label).expect("initialized backdrop");
        if let Some(frame)=main_frame{let _=backdrop.clip_frame(frame);}
        let result=backdrop.radius(strength,label=="main");
        if let Err(error)=result{
            clear(&mut windows,label,hwnd)?;
            return Err(error.to_string());
        }
        // Activating the host backdrop changes DWM attributes. Reassert
        // our client-only frame afterwards so there is no tinted system rim.
        if label=="main"{suppress_system_frame(handle);}
        Ok(BackdropOutcome::Active)
    })
}

pub fn remove(label: &str) {
    if label=="main"{MAIN_FRAME.with(|entry|{*entry.borrow_mut()=None;});}
    WINDOWS.with(|slot| {
        slot.borrow_mut().remove(label);
    });
}


#[cfg(test)]
mod main_frame_style_tests {
    #[test]
    fn resizable_main_accepts_only_the_derived_windowedge_bit(){
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        assert_eq!(super::main_edge_ex_mask(WS_THICKFRAME),WS_EX_CONTEXTHELP|WS_EX_CLIENTEDGE|WS_EX_STATICEDGE|WS_EX_DLGMODALFRAME);
        assert_eq!(super::main_edge_ex_mask(0),WS_EX_CONTEXTHELP|WS_EX_CLIENTEDGE|WS_EX_STATICEDGE|WS_EX_DLGMODALFRAME|WS_EX_WINDOWEDGE);
        assert_eq!(super::main_edge_ex_mask(WS_THICKFRAME)&(WS_EX_APPWINDOW|WS_EX_ACCEPTFILES|WS_EX_WINDOWEDGE),0);
    }
}
