<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { createServiceMonitor, emptyServiceSnapshot } from './service-monitor';
  import { ArrowRight, Check, CircleAlert, CircleUserRound, Minus, PanelLeftClose, PanelLeftOpen, Square, X } from 'lucide-svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { api, message, type Boot, type Workspace, type VexoraAccess } from './api';
  import { entry, reconcile, startFarm, stock, type FormSpec } from './forms';
  import Onboarding from './Onboarding.svelte';
  import Logo from './Logo.svelte';
  import vexoraMark from '../../assets/brand/vexora-mark.svg';
  import Dashboard from './Dashboard.svelte';
  import FinanceDashboard from './FinanceDashboard.svelte';
  import Pages from './Pages.svelte';
  import Settings from './Settings.svelte';
  import Operation from './Operation.svelte';
  import Reconcile from './Reconcile.svelte';
  import Overlay from './Overlay.svelte';
  import LiquidOptics from './LiquidOptics.svelte';
  import PointerGlow from './PointerGlow.svelte';
  import { update, type UpdateResult } from './update';
  import { applyAppearance, backdropStrength, startupBackdropStrength } from './appearance';
  import { applyNativeBackdrop } from './native-backdrop';
  import { moreGroups, routeGroups, routes, simpleRoutes } from './routes';
  import {friendlyRouteHint} from './friendly-actions';
  import { languages, tr, type Locale } from './i18n';
  import { uiText } from './ui-text';
  import LegalCenter from './LegalCenter.svelte';
  import AssistantCenter from './AssistantCenter.svelte';
  import Supporters from './Supporters.svelte';
  import { donationUiEnabled } from '../../assets/release-features';
  import ProfileCenter from './ProfileCenter.svelte';
  import Guide from './Guide.svelte';
  import ContextualHelp from './ContextualHelp.svelte';
  import PrivacyReview from './PrivacyReview.svelte';
  import {ownerId} from './privacy-review';
  import {syncBackupState} from './sync-backup-state';
  import VexoraCenter from './VexoraCenter.svelte';
  import { identityText } from './static-identity';
  import { parseSession, parseSessionReason, restoreSyncLabel, sessionLabel, type CloudSession, type CloudSessionReason } from './cloud-session';
  const params=new URL(location.href).searchParams;
  const view=params.get('view')??'main';
  const widget=params.get('widget')??'balance';
  let boot=$state<Boot|null>(null);
  let locale=$state<Locale>('ru');
  const t=(key:string)=>tr(locale,key);
  const ui=(text:string)=>uiText(locale,text);
  let w=$state<Workspace|null>(null);
  let page=$state('home');
  let contextualVisit=$state(0);
  let cloudSession=$state<CloudSession>('local');
  let privacyOwner=$state<string|null>(null);
  let privacyRequest=$state(0);
  let privacyReviewBlocking=$state(false);
  const openPrivacy=()=>{if(cloudSession==='online'&&privacyOwner)privacyRequest++;};
  let cloudSessionReason=$state<CloudSessionReason|null>(null);
  let restoreSyncReason=$state<CloudSessionReason|null>(null);
  let sessionGeneration=0,sessionChecked=0,sessionPending=false;
  async function checkCloudSession(force=false){
    if(!['main','assistant'].includes(view))return;
    if(!w?.cloudActive){sessionGeneration++;cloudSession='local';privacyOwner=null;cloudSessionReason=null;sessionChecked=0;sessionPending=false;return;}
    if(navigator.onLine===false){sessionGeneration++;cloudSession='offline';privacyOwner=null;cloudSessionReason='cloud_network';sessionChecked=0;sessionPending=false;return;}
    if(!force&&(sessionPending||Date.now()-sessionChecked<300000))return;
    const generation=++sessionGeneration;
    sessionPending=true;cloudSession='checking';cloudSessionReason=null;
    try{
      const receipt=await api.cloud('session');
      if(generation===sessionGeneration){cloudSession=parseSession(receipt);privacyOwner=cloudSession==='online'&&receipt&&typeof receipt==='object'&&'owner' in receipt?ownerId(receipt.owner):null;cloudSessionReason=cloudSession==='online'||cloudSession==='local'?null:parseSessionReason(receipt);}
    }catch{if(generation===sessionGeneration){cloudSession='unconfirmed';privacyOwner=null;cloudSessionReason='cloud_unconfirmed';}}
    finally{if(generation===sessionGeneration){sessionChecked=Date.now();sessionPending=false;}}
  }
  async function refreshSession(){await refresh();await checkCloudSession(true);}

  type AppTab='nexora'|'vexora';
  let activeApp=$state<AppTab>('nexora');
  let vexoraOpen=$state(false);
  let vexoraClosing=$state(false);
  let vexoraPhase=$state('checking');
  let vexoraStatusKey=$state('vexoraChecking');
  let vexoraController=$state<{requestClose:()=>Promise<boolean>}|undefined>();
  let vexoraOpener:HTMLElement|null=null;
  let vexoraAllowed=$state(false);
  let vexoraDeadline=0;
  let vexoraCheckPending=false;
  let vexoraAccessGeneration=0;
  function setVexoraAccess(proof:VexoraAccess){
    const duration=proof?.remaining_ms;
    vexoraAllowed=Boolean(navigator.onLine!==false&&w?.cloudActive&&proof?.authorized===true&&Number.isFinite(duration)&&duration>0&&duration<=60_000);
    vexoraDeadline=vexoraAllowed?performance.now()+duration:0;
    if(!vexoraAllowed&&vexoraOpen){
      activeApp='nexora';vexoraOpen=false;vexoraOpener=null;
      vexoraPhase='checking';vexoraStatusKey='vexoraChecking';
      // Native revocation already terminates an open or starting core.
      // Also request close on local sign-out before the next native heartbeat.
      void api.vexoraStop().catch(()=>{});
    }
  }
  async function checkVexoraAccess(){
    if(view!=='main')return;
    if(document.hidden&&!vexoraOpen)return;
    if(navigator.onLine===false||!w?.cloudActive){
      vexoraAccessGeneration++;setVexoraAccess({authorized:false,remaining_ms:0});return;
    }
    if(vexoraCheckPending)return;
    vexoraCheckPending=true;
    const generation=++vexoraAccessGeneration;
    try{
      const result=await api.vexoraAccess();
      if(generation===vexoraAccessGeneration)setVexoraAccess(result);
    }catch{
      if(generation===vexoraAccessGeneration)setVexoraAccess({authorized:false,remaining_ms:0});
    }finally{vexoraCheckPending=false;}
  }

  function switchApplication(next:AppTab,focus=false){
    if(next==='vexora'&&(!vexoraOpen||!vexoraAllowed||performance.now()>=vexoraDeadline))return;
    activeApp=next;
    if(focus)void tick().then(()=>document.getElementById('app-tab-'+next)?.focus({preventScroll:true}));
  }
  function openVexora(){
    if(!vexoraAllowed||performance.now()>=vexoraDeadline){void checkVexoraAccess();return;}
    if(document.querySelector('dialog[open]'))return;
    if(!vexoraOpen){vexoraOpener=document.activeElement instanceof HTMLElement?document.activeElement:null;vexoraOpen=true;}
    switchApplication('vexora',true);
  }
  function applicationTabKeys(event:KeyboardEvent){
    let next:AppTab|undefined;
    if(event.key==='Home')next='nexora';
    else if(event.key==='End')next='vexora';
    else if(event.key==='ArrowLeft'||event.key==='ArrowRight')next=activeApp==='nexora'?'vexora':'nexora';
    if(!next)return;
    event.preventDefault();switchApplication(next,true);
  }
  function vexoraPhaseChanged(phase:string,key:string){vexoraPhase=phase;vexoraStatusKey=key;}
  async function closeVexoraTab(){
    if(!vexoraOpen||vexoraClosing||vexoraPhase==='stopping')return;
    vexoraClosing=true;
    try{
      await tick();
      if(!await vexoraController?.requestClose()){
        switchApplication('vexora',true);return;
      }
      activeApp='nexora';vexoraOpen=false;
      vexoraPhase='checking';vexoraStatusKey='vexoraChecking';
      await tick();
      const target=vexoraOpener?.isConnected?vexoraOpener:document.querySelector<HTMLElement>('.sidebar nav button[aria-current="page"],.bottom-nav button.active');
      target?.focus({preventScroll:true});vexoraOpener=null;
    }finally{vexoraClosing=false;}
  }
  $effect(()=>{if(view==='main')document.documentElement.dataset.activeApp=activeApp;});
  let tabHistory=['home'];
  let tabIndex=0;
  function trackWorkspaceFade(node:HTMLElement){
    const update=()=>{
      const top=Math.max(0,Math.min(26,node.scrollTop));
      const bottom=Math.max(0,Math.min(26,node.scrollHeight-node.clientHeight-node.scrollTop));
      node.style.setProperty('--workspace-fade-top',`${top}px`);
      node.style.setProperty('--workspace-fade-bottom',`${bottom}px`);
      node.classList.toggle('scroll-fade',top>0||bottom>0);
    };
    const observer=new ResizeObserver(update);
    observer.observe(node);
    if(node.firstElementChild)observer.observe(node.firstElementChild);
    node.addEventListener('scroll',update,{passive:true});
    update();
    return {destroy(){observer.disconnect();node.removeEventListener('scroll',update);}};
  }
  let form=$state<FormSpec|null>(null);
  let multiReconcile=$state(false);
  let revision=$state(0);
  let changingMode=$state(false);
  let sidebarCollapsed=$state(false);
  let offer=$state<UpdateResult|null>(null);
  let successOffer=$state<UpdateResult|null>(null);
  let showReleaseNotes=$state(false);
  let updatesNotifications=$state(true);
  let updatesQuietGame=$state(true);
  let focused=$state(document.hasFocus());
  let visible=$state(!document.hidden);
  let introPlayed=false;
  let introMotion=$state(false);
  let introPlacement=$state<'sidebar'|'title'|null>(null);
  $effect(()=>{
    const eligible=view==='main'&&Boolean(w&&boot?.server&&boot.locale&&!boot.recovery)&&activeApp==='nexora'&&!vexoraOpen&&visible&&focused;
    if(!eligible){introMotion=false;return;}
    if(!introPlayed){
      introPlayed=true;
      introPlacement=w?.advanced?'sidebar':'title';
      introMotion=true;
      const timer=setTimeout(()=>{introMotion=false;},460);
      return ()=>{clearTimeout(timer);introMotion=false;};
    }
  });
  let cloudPrompt=$state<HTMLDialogElement>();
  let cloudPromptBusy=$state(false);
  let cloudPromptError=$state('');
  let cloudLoginRequest=$state<string|null>(null);
  let cloudCancelling=$state(false);
  let cloudGeneration=0;
  let cloudAttempted=false;
  let dismissed='';
  let selectedMode: boolean | undefined;
  let error=$state('');
  let toast=$state('');
  let sharedPending=$state(0);
  let serviceReport=$state(emptyServiceSnapshot());
  let services=$derived(serviceReport.values);
  let servicesState=$derived(serviceReport.state);
  const serviceText=(value:boolean|null)=>t(value===true?'serviceReady':value===false?'serviceError':'serviceUnknown');
  let serviceSummary=$derived(servicesState==='stale'?t('serviceStale'):servicesState==='unknown'&&serviceReport.checking?t('serviceChecking'):serviceText(servicesState==='ready'?true:servicesState==='error'?false:null));
  const serviceMonitor=createServiceMonitor({
    read:()=>api.assistant<unknown>('services'),
    onStatus:value=>serviceReport=value,
    visible:()=>!document.hidden,
    online:()=>navigator.onLine!==false,
  });
  const checkServices=(force=false)=>serviceMonitor.check(force);
  // Hydrate on initial valid bootstrap or server switch, not only a click or
  // a later periodic tick. untrack avoids dependencies on monitor state.
  $effect(()=>{
    const server=view==='main'&&!boot?.recovery&&boot?.locale?(w?.server??boot.server??''):'';
    untrack(()=>serviceMonitor.setServer(server));
  });
  let guide=$state(false);
  let starPrompt=$state(false);
  let sharedPollActive=false;
  async function pollShared(){
    if(view!=='main'||document.hidden||sharedPollActive||page==='goals'||!w?.cloudActive){
      if(!w?.cloudActive)sharedPending=0;
      return;
    }
    sharedPollActive=true;
    try{const result=await api.cloud<{pending:unknown[]}>('shared-notifications');sharedPending=result.pending.length;}
    catch{/* Older cloud deployments and offline mode remain usable. */}
    finally{sharedPollActive=false;}
  }
  let confirmed=$state(false);
  let toastTimer:ReturnType<typeof setTimeout>;
  let failedRequest=false;
  let pending=false;
  let refreshAgain=false;
  async function refresh(){
    // A visibility event or a global refresh broadcast (including locale
    // saves and Google sign-in) may arrive before a profile/server exists.
    // Bootstrap/onboarding initializes the first server-bound workspace;
    // never turn an expected pre-profile state into a workspace error.
    if(!boot?.server||boot.recovery)return;
    if(pending){refreshAgain=true;return;}
    pending=true;
    try{
      const next=await api.workspace();
      w={...next,advanced:selectedMode??(changingMode?w?.advanced:undefined)??next.advanced};
      void checkCloudSession();
      void checkVexoraAccess();
      if(failedRequest){error='';failedRequest=false}
    }catch(cause){failedRequest=true;error=message(cause)}
    finally{
      pending=false;
      if(refreshAgain){refreshAgain=false;void refresh()}
    }
  }
  async function initialize(){
    selectedMode=undefined;
    boot=await api.boot();
    locale=boot.locale??'ru';
    document.documentElement.lang=locale;
    if(boot.server&&!boot.recovery)await refresh();
  }
  async function saveLocale(next:Locale){
    try{
      if(!boot)return;
      await api.action('locale',{locale:next});
      boot={...boot,locale:next};
      locale=next;
      document.documentElement.lang=next;
      error='';
      void showPreferences().catch(cause=>error=message(cause));
      offerCloud();
      void checkServices();
    }catch(cause){error=message(cause)}
  }
  $effect(()=>{document.documentElement.lang=locale});
  $effect(()=>{
    if(view==='main')document.documentElement.dataset.mainStage=w&&boot?.server&&boot.locale&&!boot.recovery?'workspace':'startup';
  });
  let appearanceRequest=0;
  async function showPreferences(){
    const request=++appearanceRequest;
    if(!boot||boot.recovery){
      if(view==='main')void applyNativeBackdrop(0).catch(()=>{});
      return;
    }
    const startup=view==='main'&&(!boot.server||!boot.locale||!w);
    if(!startup&&!boot.server)return;
    let options:Awaited<ReturnType<typeof api.preferences>>;
    try{options=await api.preferences();}catch(cause){if(startup)return;throw cause;}
    if(request!==appearanceRequest)return;
    applyAppearance(options);
    if(startup){
      document.documentElement.dataset.fx='off';
      // Startup tint is stronger regardless of compositor capability.
      // This optional native effect is cosmetic, not a login dependency.
      void applyNativeBackdrop(startupBackdropStrength(options)).catch(()=>{});
      return;
    }
    document.documentElement.dataset.liquid=options.ui_experimental_glass==='0'?'off':'on';
    document.documentElement.dataset.glassAdaptive=options.ui_glass_adaptive==='1'?'1':'0';
    updatesNotifications=options.updates_notifications!=='0';
    updatesQuietGame=options.updates_quiet_game!=='0';
    dismissed=String(options.updates_skipped??'');
    document.documentElement.dataset.effects=String(options.ui_effects??'balanced');
    document.documentElement.classList.toggle('reduce-motion',options.ui_reduced_motion==='1');
    if(view!=='widget'){
      // Automatic main-window appearance is optional, never an auth or
      // finance error. Settings exposes the genuine native failure status.
      void applyNativeBackdrop(backdropStrength(options)).catch(cause=>{if(view!=='main')error=message(cause)});
    }
    if(view==='main'){
      document.documentElement.style.setProperty('--ui-scale',String(options.ui_zoom??'1'));
      sidebarCollapsed=options.ui_sidebar_collapsed==='1';
      starPrompt=options.ui_star_dismissed!=='1'&&Boolean(w&&!w.game&&(w.farm.filter(item=>item.state==='Finished').length>=3||w.trade.sales>=3));
    }
  }
  $effect(()=>{
    document.documentElement.dataset.glassGame=w?.game?'1':'0';
    document.documentElement.dataset.glassIdle=!visible||!focused?'1':'0';
  });
  onMount(()=>{
    void initialize().then(showPreferences).then(async()=>{
      if(view!=='main')return;
      offerCloud();
      void pollShared();
      await update('ready');
      successOffer=await update('success')??null;
    }).catch(cause=>error=message(cause));
    const teardown:UnlistenFn[]=[];
    let disposed=false;
    function keep(unlisten:UnlistenFn){if(disposed)unlisten();else teardown.push(unlisten)}
    void listen('nexora-refresh',()=>void refresh()).then(keep).catch(()=>{});
    void listen('nexora-cloud-session-invalid',()=>{if(!sessionPending)void checkCloudSession(true);}).then(keep).catch(()=>{});
    if(view==='main')void listen<VexoraAccess>('nexora-vexora-access',event=>{
      vexoraAccessGeneration++;setVexoraAccess(event.payload);
    }).then(keep).catch(()=>{});
    if(view==='main')void listen<boolean>('nexora-window-state',event=>{
      if(typeof event.payload==='boolean')document.documentElement.dataset.windowMaximized=event.payload?'1':'0';
    }).then(stop=>{
      keep(stop);
      if(!disposed)void api.native('window-state').catch(()=>{});
    }).catch(()=>{});
    void listen('nexora-appearance-changed',()=>void showPreferences().catch(cause=>error=message(cause))).then(keep).catch(()=>{});
    if(view==='main')void listen<UpdateResult>('nexora-update-result',event=>{
      if(event.payload.status==='update_available'&&event.payload.latest_version!==dismissed)offer=event.payload;
    }).then(keep).catch(()=>{});
    void listen<string>('nexora-navigate',event=>navigate(event.payload)).then(keep).catch(()=>{});
    void listen('nexora-hotkey-error',()=>{if(view==='main')error='Не удалось зарегистрировать горячую клавишу. Измени её в настройках.'}).then(keep).catch(()=>{});
    const ticker=setInterval(()=>{
      if(document.hidden)return;
      if(w?.farm.some(s=>s.state==='Running'&&!s.needsConfirmation)&&(view==='widget'||page==='farm'||page==='home')){
        w={...w,farm:w.farm.map(item=>item.state==='Running'&&!item.needsConfirmation?{...item,active_seconds:item.active_seconds+1}:item)};
      }
    },1000);
    const vexoraTicker=view==='main'?setInterval(()=>{
      if(vexoraAllowed&&performance.now()>=vexoraDeadline)setVexoraAccess({authorized:false,remaining_ms:0});
    },500):null;
    const vexoraRefreshTicker=view==='main'?setInterval(()=>void checkVexoraAccess(),15_000):null;
    const sharedTicker=view==='main'?setInterval(()=>void pollShared(),60000):null;
    // Cheap state/expiry heartbeat: native requests stay throttled to two minutes.
    const serviceTicker=view==='main'?setInterval(()=>void checkServices(),30_000):null;
    const sessionTicker=['main','assistant'].includes(view)?setInterval(()=>{if(!document.hidden)void checkCloudSession();},30_000):null;
    const autoClose=view==='notice'?setTimeout(()=>api.native('close'),8500):null;
    return()=>{disposed=true;sessionGeneration++;if(sessionTicker)clearInterval(sessionTicker);teardown.forEach(fn=>fn());clearInterval(ticker);if(sharedTicker)clearInterval(sharedTicker);if(vexoraTicker)clearInterval(vexoraTicker);if(vexoraRefreshTicker)clearInterval(vexoraRefreshTicker);if(serviceTicker)clearInterval(serviceTicker);serviceMonitor.dispose();if(autoClose)clearTimeout(autoClose);clearTimeout(toastTimer)};
  });
  function notify(text:string){
    clearTimeout(toastTimer);toast=ui(text);toastTimer=setTimeout(()=>toast='',2800);
  }
  function offerCloud(){
    if(view==='main'&&boot?.server&&boot.locale&&boot.cloudAvailable&&!boot.cloudActive&&!boot.recovery&&!boot.cloudPromptDismissed&&!cloudPrompt?.open){
      cloudPrompt?.showModal();
    }
  }
  async function decideCloud(connect:boolean){
    if(cloudPromptBusy){
      if(connect||!cloudLoginRequest||cloudCancelling)return;
      const request=cloudLoginRequest;cloudGeneration++;cloudCancelling=true;
      try{await api.googleDrive('cancel',request);}
      catch(cause){cloudPromptError=message(cause);cloudPromptBusy=false;cloudLoginRequest=null;cloudCancelling=false;return;}
      cloudPromptBusy=false;cloudLoginRequest=null;cloudCancelling=false;
    }
    const attempt=++cloudGeneration;
    cloudPromptBusy=true;cloudPromptError='';
    try{
      if(connect){
        cloudAttempted=true;
        const google=await api.googleDrive<{connected:boolean}>('status');
        if(!google.connected){cloudLoginRequest=crypto.randomUUID();await api.googleDrive('signin',cloudLoginRequest);}
        if(attempt!==cloudGeneration)return;
        cloudLoginRequest=null;
        await api.cloud('enable');
      }
      else if(cloudAttempted){await api.cloud('disable');}
      await api.action('preference',{key:'cloud_prompt_dismissed',value:'1'});
      if(boot)boot={...boot,cloudPromptDismissed:true};
      cloudPrompt?.close();
      if(connect)await refresh();
    }catch(cause){if(attempt===cloudGeneration)cloudPromptError=message(cause)}finally{if(attempt===cloudGeneration){cloudPromptBusy=false;cloudLoginRequest=null;}}
  }
  async function updateNow(){
    try{await update('install');offer=null;}catch(cause){error=message(cause);}
  }
  function dismissOffer(skip=false){
    const version=offer?.latest_version;
    dismissed=version??'';
    if(skip&&version)void update('skip',version).catch(cause=>error=message(cause));
    offer=null;showReleaseNotes=false;
  }
  async function dismissStar(openProject=false){
    try{if(openProject)await api.projectLink('project');await api.action('preference',{key:'ui_star_dismissed',value:'1'});starPrompt=false;}
    catch(cause){error=message(cause);}
  }
  function go(next:string,remember=true){
    // Old native shortcuts/links must not open a disabled feature or leave a
    // blank workspace. The About screen still provides issue/feedback links.
    if(next==='supporters'&&!donationUiEnabled)next='about';
    if(next==='vexora'){openVexora();return;}
    switchApplication('nexora');
    if(remember&&next!==page){tabHistory=tabHistory.slice(0,tabIndex+1);tabHistory.push(next);tabIndex=tabHistory.length-1;}
    if(next!==page&&!guide)contextualVisit++;
    page=next;error='';form=null;if(['profile','settings'].includes(next)&&!sessionPending)void checkCloudSession(true);if(next==='goals')sharedPending=0;document.querySelector('.workspace')?.scrollTo(0,0);
  }
  function mouseHistory(event:PointerEvent){
    if(view!=='main'||!w||activeApp!=='nexora'||![3,4].includes(event.button))return;
    event.preventDefault();
    if(event.type!=='pointerup'||document.querySelector('dialog[open]'))return;
    const next=tabIndex+(event.button===3?-1:1);
    if(next>=0&&next<tabHistory.length){tabIndex=next;go(tabHistory[next],false);}
  }
  async function toggleSidebar(){
    const collapsed=!sidebarCollapsed;
    try{
      await api.action('preference',{key:'ui_sidebar_collapsed',value:collapsed?'1':'0'});
      sidebarCollapsed=collapsed;
    }catch(cause){error=message(cause)}
  }
  async function changeMode(enabled:boolean){
    if(!w||w.advanced===enabled||changingMode)return;
    changingMode=true;
    try{
      await api.action('advanced',{enabled});
      const apply=async()=>{
        selectedMode=enabled;
        if(w)w={...w,advanced:enabled};
        if(page==='more'&&enabled)go('home');
        await tick();
        if(page==='home')document.querySelector('.workspace')?.scrollTo(0,0);
      };
      const visual=document.documentElement;
      if(visual.dataset.fx==='on'&&visual.dataset.effects!=='minimal'&&
          !(visual.dataset.glassAdaptive==='1'&&visual.dataset.glassGame==='1')&&
          document.startViewTransition&&!visual.classList.contains('reduce-motion')&&
          !matchMedia('(prefers-reduced-motion: reduce)').matches){
        await document.startViewTransition(apply).finished;
      }else{
        await apply();
      }
    }catch(cause){error=message(cause)}
    finally{changingMode=false}
  }
  function navigate(next:string){
    if(!w)return;
    if(next==='purchase'||next==='sale'){go('trade');form=stock(w,next==='sale')}
    else if(next==='reconcile'){go('home');form=reconcile(w)}
    else if(next==='farm-start'){go('farm');form=startFarm(w)}
    else if(next==='income'||next==='expense'){go(next);form=entry(w,next)}
    else go(next||'home');
  }
  async function run(name:string,data:Record<string,unknown>={}){
    try{error='';await api.action(name,data);await refresh();revision++;notify('Сохранено')}
    catch(cause){error=message(cause)}
  }
  async function saved(announce=true){ await refresh();revision++;if(announce)notify('Операция сохранена') }
  async function recover(name:string,backup?:string){
    try{error='';await api.storage(name,{confirmed,backup});confirmed=false;await initialize();void showPreferences().catch(cause=>error=message(cause));}
    catch(cause){error=message(cause)}
  }
</script>
<svelte:window onfocus={()=>{focused=true;void checkCloudSession();if(view==='main')void checkServices()}} onblur={()=>focused=false} ononline={()=>{void checkCloudSession(true);if(view==='main'){serviceMonitor.connectionChanged();void checkVexoraAccess();}}} onoffline={()=>{void checkCloudSession(true);if(view==='main'){serviceMonitor.connectionChanged();vexoraAccessGeneration++;setVexoraAccess({authorized:false,remaining_ms:0});}}} onpointerdown={mouseHistory} onpointerup={mouseHistory} onkeydown={event=>{if(view==='assistant'&&event.key==='Escape'&&!document.querySelector('dialog[open]'))void api.native('close');}} onauxclick={event=>{if([3,4].includes(event.button))event.preventDefault();}}/>
<svelte:document onvisibilitychange={()=>{visible=!document.hidden;if(visible){void refresh();void pollShared()}if(view==='main')void checkServices()}}/>
<LiquidOptics/>
{#if view==='main'}<PointerGlow/><div class="main-glass-frame" aria-hidden="true"></div>{/if}
{#if view==='main'}
  <dialog class="dialog glass" bind:this={cloudPrompt} oncancel={(event)=>{event.preventDefault();void decideCloud(false)}}>
    <header class="dialog-header"><div><h2>{t('cloudPrompt')}</h2><p>{t('cloudPromptText')}</p></div></header>
    {#if cloudPromptError}<p class="notice error" role="alert">{cloudPromptError}</p>{/if}
    {#if cloudLoginRequest}<p class="muted" role="status">{t('googleWaiting')}</p>{/if}
    <footer class="dialog-actions"><button class="secondary" disabled={cloudCancelling||(cloudPromptBusy&&!cloudLoginRequest)} onclick={()=>decideCloud(false)}>{t(cloudCancelling?'googleCancelling':'later')}</button>
      <button class="primary" disabled={cloudPromptBusy} onclick={()=>decideCloud(true)}>{t(cloudPromptBusy?'connectingCloud':'connectCloud')}</button></footer>
  </dialog>
{/if}

{#if view!=='main'}
  {#if w&&view==='assistant'}
    <section class="overlay glass assistant-overlay"><header class="overlay-header"><strong class="overlay-title" onpointerdown={(event)=>{if(event.button===0)void api.native('drag')}}>NEXORA AI</strong><button class="icon-button" aria-label={t('close')} onclick={()=>api.native('close')}><X size={18}/></button></header><div class="assistant-overlay-content"><AssistantCenter {locale} {cloudSession} game={w.game} compact voiceOnOpen={params.get('voice')==='1'}/></div></section>
  {:else if w}<Overlay {view} {widget} {w} {refresh} {locale}/>{:else}<section class="overlay glass"><Logo size={33}/><p>{error||ui("Загрузка…")}</p><button class="secondary" onclick={()=>api.native('close')}>{ui("Закрыть")}</button></section>{/if}
{:else}
  <header class="titlebar" class:app-tabs-open={vexoraOpen} class:market-active={activeApp==='vexora'}>
    {#if vexoraOpen}
      <div class="app-tabstrip">
        <div class="app-tabs" role="tablist" aria-label={t('appTabs')}>
          <button type="button" id="app-tab-nexora" role="tab" onkeydown={applicationTabKeys} aria-selected={activeApp==='nexora'} aria-controls="app-panel-nexora" tabindex={activeApp==='nexora'?0:-1} class:active={activeApp==='nexora'} onclick={()=>switchApplication('nexora')}><Logo size={20}/><span>NEXORA</span></button>
          <button type="button" id="app-tab-vexora" role="tab" onkeydown={applicationTabKeys} aria-label="VEXORA" aria-describedby="app-vexora-status" aria-selected={activeApp==='vexora'} aria-controls="app-panel-vexora" tabindex={activeApp==='vexora'?0:-1} class="app-tab-vexora" class:active={activeApp==='vexora'} onclick={()=>switchApplication('vexora')}><img src={vexoraMark} width={19} height={19} alt="" draggable="false"/><span>VEXORA</span><i class="app-tab-status" data-phase={vexoraPhase} aria-hidden="true"></i></button>
        </div>
        <span id="app-vexora-status" class="app-tab-announcement" aria-live={activeApp==='nexora'||vexoraPhase==='active'?'polite':'off'}>{t(vexoraStatusKey)}</span>
        <button type="button" class="app-tab-close" title={t('vexoraCloseTab')} aria-label={t('vexoraCloseTab')} disabled={vexoraClosing||vexoraPhase==='stopping'} onclick={()=>void closeVexoraTab()}><X size={15}/></button>
      </div>
    {/if}
    <div class="title-drag" role="presentation" onpointerdown={(event)=>{if(event.button===0)void api.native('drag')}}
      ondblclick={()=>api.native('maximize')}>{#if !vexoraOpen}{#if w?.advanced&&boot?.server&&boot.locale&&!boot.recovery}<span class="title-server" title={'NEXORA · '+w.server}>{w.server}</span>{:else}<Logo size={21} animate={introMotion&&introPlacement==='title'}/><span>NEXORA</span>{/if}{/if}</div>
    {#if w&&!boot?.recovery&&activeApp==='nexora'}
      <div class="segment mode-switch" class:glass-toggle={page==='home'} role="group" aria-label={ui("Режим интерфейса")}>
        <button class:active={!w.advanced} aria-pressed={!w.advanced} onclick={()=>void changeMode(false)}>{t('simple')}</button>
        <button class:active={w.advanced} aria-pressed={w.advanced} onclick={()=>void changeMode(true)}>{t('advanced')}</button>
      </div>
    {/if}
    <div class="window-controls">
      {#if w&&boot?.server&&boot.locale&&!boot.recovery}<ContextualHelp route={activeApp==='vexora'&&vexoraAllowed?'vexora':page} title={activeApp==='vexora'?'VEXORA':page==='assistant'?'NEXORA AI':t(page)} {locale} visit={contextualVisit} active={visible&&focused&&(activeApp==='nexora'||vexoraAllowed)} ready={!guide&&!boot.recovery} allowAuto={!privacyReviewBlocking&&activeApp==='nexora'&&!w.game&&!guide&&!form&&!multiReconcile&&!offer&&!successOffer&&!error&&!toast&&!cloudPrompt?.open&&!restoreSyncReason&&!starPrompt&&sharedPending===0}/>{/if}
      {#if boot?.server&&boot.locale&&activeApp==='nexora'}<button class="icon-button service-indicator" aria-label={t('services')+' · '+serviceSummary} aria-busy={serviceReport.checking} title={'Apps Script · '+serviceText(services.storage)+'\nCloudflare AI · '+serviceText(services.ai)+'\n'+serviceSummary} onclick={()=>void checkServices(true)}><span class="server-dot" data-state={servicesState}></span></button>{/if}
      {#if boot?.server&&boot.locale&&activeApp==='nexora'}<button class="icon-button window-profile" title={sessionLabel(locale,cloudSession)+' · '+t('profile')} aria-label={t('profile')} onclick={()=>go('profile')}><CircleUserRound size={17}/></button>{/if}
      <button class="icon-button" aria-label={t('minimize')} onclick={()=>api.native('minimize')}><Minus size={16}/></button>
      <button class="icon-button" aria-label={t('maximize')} onclick={()=>api.native('maximize')}><Square size={15}/></button>
      <button class="icon-button window-close" aria-label={t('close')} onclick={()=>api.native('close')}><X size={17}/></button></div>
  </header>
  {#if boot?.recovery}
    <main class="welcome"><section class="welcome-shell recovery-screen">
      <Logo/><h1>{ui("Восстановление данных")}</h1><p class="muted">{boot.recovery}</p>
      <div class="glass card"><h2>{ui("Выберите резервную копию")}</h2>
        {#each boot.backups??[] as backup}
          <button class="secondary" disabled={!confirmed||!boot.recoveryWritable} onclick={()=>recover('restore',backup)}>{backup.split(/[\\/]/).at(-1)}</button>
        {:else}<p class="muted">{ui("В папке приложения копий пока нет.")}</p>{/each}
        <label class="check"><input type="checkbox" bind:checked={confirmed}/> {ui("Подтверждаю замену рабочей базы. Исходный файл будет сохранён.")}</label>
        <div class="actions"><button class="primary" disabled={!confirmed||!boot.recoveryWritable} onclick={()=>recover('restore')}>{ui("Выбрать файл")}</button>
          <button class="secondary" disabled={!confirmed||!boot.recoveryWritable} onclick={()=>recover('reset')}>{ui("Создать новую базу")}</button>
          <button class="text-button" onclick={()=>api.storage('folder')}>{ui("Открыть папку данных")}</button></div>
      </div>
      {#if error}<p class="notice error" role="alert">{error}</p>{/if}
    </section></main>
  {:else if boot&&!boot.locale}
    <main class="welcome"><section class="welcome-shell">
      <header class="welcome-brand"><Logo/><div class="wordmark">NEXORA</div></header>
      <form class="welcome-card glass" onsubmit={event=>{event.preventDefault();void saveLocale(locale)}}>
        <label for="startup-language">{t('language')}</label>
        <select id="startup-language" bind:value={locale}>
          {#each Object.entries(languages) as [code,name] (code)}<option value={code}>{name}</option>{/each}
        </select>
        <button class="primary full">{t('continue')}</button>
        {#if error}<p class="notice error" role="alert">{error}</p>{/if}
      </form>
    </section></main>
  {:else if boot&&!boot.server}
    <Onboarding {boot} {locale} onDone={async(reason)=>{await initialize();await showPreferences();guide=true;restoreSyncReason=reason??null;}}/>
  {:else if w}
    <div id="app-panel-nexora" class="nexora-workspace" role={vexoraOpen?'tabpanel':undefined} aria-labelledby={vexoraOpen?'app-tab-nexora':undefined} hidden={activeApp==='vexora'} inert={activeApp==='vexora'}>
    <div class="shell" class:glass-home={page==='home'} class:simple-shell={!w.advanced} class:sidebar-collapsed={w.advanced&&sidebarCollapsed}>
      {#if w.advanced}
      <aside class="sidebar glass">
        <div class="sidebar-brand"><Logo size={32} animate={introMotion&&introPlacement==='sidebar'}/><div><strong>NEXORA</strong><small>{t('finance')}</small></div></div>
        <button class="icon-button collapse-sidebar" title={sidebarCollapsed?ui("Развернуть панель"):ui("Свернуть панель")}
          aria-label={sidebarCollapsed?ui("Развернуть панель"):ui("Свернуть панель")} aria-expanded={!sidebarCollapsed}
          onclick={()=>void toggleSidebar()}>{#if sidebarCollapsed}<PanelLeftOpen size={17}/>{:else}<PanelLeftClose size={17}/>{/if}</button>
        <nav aria-label={ui("Разделы NEXORA")}>
          {#each routeGroups as group (group.title)}
            <div class="nav-group" role="group" aria-label={t(group.id)}>
              <small>{t(group.id)}</small>
              {#each group.items.filter(item=>item.id!=='vexora'||vexoraAllowed) as route (route.id)}
                {@const routeName=route.id==='assistant'?'NEXORA AI':t(route.id)}
                {@const hint=friendlyRouteHint(locale,route.id)}
                <button class:active={route.id===page} aria-current={route.id===page?'page':undefined} aria-label={routeName}
                  title={hint?routeName+' · '+hint:routeName} onclick={()=>go(route.id)}>
                  <route.icon size={16} aria-hidden="true"/><span>{routeName}</span>
                </button>
              {/each}
            </div>
          {/each}
        </nav>
        <button class="sidebar-profile" title={`${w.nickname||w.server} · ${w.server} · ${sessionLabel(locale,cloudSession)} · ${t('profile')}`} onclick={()=>go('profile')}>
          <strong>{w.nickname||w.server}</strong>
          <small><span class="server-dot" aria-hidden="true" data-state={cloudSession==='online'?'ready':cloudSession==='signin'?'error':'unknown'}></span><span class="sidebar-status-text">{w.server} · {sessionLabel(locale,cloudSession)}</span></small>
        </button>
      </aside>
      {/if}
      <PrivacyReview {locale} owner={privacyOwner} online={cloudSession==='online'} request={privacyRequest} onBlocking={value=>privacyReviewBlocking=value}
        safe={activeApp==='nexora'&&visible&&focused&&!guide&&!form&&!multiReconcile&&!offer&&!successOffer&&!error&&!toast&&!cloudPrompt?.open&&!cloudPromptBusy&&!restoreSyncReason&&!$syncBackupState.busy}/>
      <main class="workspace" data-page={page} use:trackWorkspaceFade aria-label={page==='assistant'?'NEXORA AI':t(page)}>
        {#if guide}<Guide {locale} {go} close={()=>guide=false}/>{/if}
        <div class="workspace-content" class:finance-home={w.advanced&&page==='home'} class:simple-home={!w.advanced&&page==='home'}>
          {#if restoreSyncReason&&(page==='home'||page==='profile'||page==='settings')}
            <div class="notice" role="status"><span>{restoreSyncLabel(locale,restoreSyncReason)}</span><button class="secondary" onclick={()=>restoreSyncReason=null}>{t('close')}</button></div>
          {/if}
          {#if page==='home'&&w.cloudActive&&cloudSession!=='online'}
            <div class="notice" role="status"><span>{sessionLabel(locale,cloudSession)}</span> {#if cloudSession!=='checking'}<button class="secondary" onclick={()=>go('profile')}>{identityText(locale,'signIn')}</button>{/if}</div>
          {/if}
          {#if page==='home'&&w.staticIdentity&&['unconfirmed','conflict'].includes(w.staticIdentity.state)}
            <div class="notice" role="status"><span>{identityText(locale,'checkProfile')}</span> <button class="secondary" onclick={()=>go('profile')}>{t('profile')}</button></div>
          {/if}
          {#if page==='home'}
            {#if w.advanced}<FinanceDashboard {w} {locale} open={(spec)=>form=spec} {go}/>
            {:else}<Dashboard {w} {locale} open={(spec)=>form=spec} {go} {run}/>{/if}
          {:else if page==='more'}
            <header class="page-heading"><h1>{t('more')}</h1><p>{t('simpleMoreHint')}</p></header>
            <div class="more-grid">
              {#each moreGroups as group (group.title)}
                <section class="glass card" class:simple-priority-group={group.id==='simpleEssentials'}>
                  <h2>{t(group.id)}</h2>
                  {#each group.items.filter(item=>item.id!=='vexora'||vexoraAllowed) as route (route.id)}
                    {@const routeName=route.id==='assistant'?'NEXORA AI':t(route.id)}
                    {@const hint=friendlyRouteHint(locale,route.id)}
                    <button class="more-link friendly-more-link" aria-label={routeName} aria-describedby={hint?'more-hint-'+route.id:undefined}
                      title={hint?routeName+' · '+hint:routeName} onclick={()=>go(route.id)}>
                      <route.icon size={17} aria-hidden="true"/>
                      <span class="more-link-copy"><strong>{routeName}</strong>{#if hint}<small id={'more-hint-'+route.id}>{hint}</small>{/if}</span>
                      <ArrowRight size={15} aria-hidden="true"/>
                    </button>
                  {/each}
                </section>
              {/each}
            </div>
            <button class="text-button dashboard-shortcut" onclick={()=>api.native('quick')}><kbd>Alt + N</kbd> {ui("Быстрое меню поверх игры")}</button>
          {:else if page==='legal'}{#key w.server}<div class="page-enter"><LegalCenter {locale} server={w.server}/></div>{/key}
          {:else if page==='assistant'}<div class="page-enter"><AssistantCenter {locale} {cloudSession} game={w.game}/></div>
          {:else if donationUiEnabled&&page==='supporters'}<div class="page-enter"><Supporters {locale}/></div>
          {:else if page==='profile'||page==='about'}{#key page}<div class="page-enter"><ProfileCenter {page} {w} {locale} {cloudSession} {cloudSessionReason} {saveLocale} refresh={refreshSession} openSettings={()=>go('settings')} {openPrivacy} privacyReady={cloudSession==='online'&&!!privacyOwner}/></div>{/key}
          {:else if page==='settings'||page==='widgets'}{#key page}<div class="page-enter">
            <Settings {page} {w} {cloudSession} {cloudSessionReason} refresh={refreshSession} {locale} {saveLocale} openProfile={()=>go('profile')} {openPrivacy} privacyReady={cloudSession==='online'&&!!privacyOwner}/></div>{/key}
          {:else}{#key page}<div class="page-enter"><Pages {page} {w} {locale} open={(spec)=>form=spec} {run} {revision}/></div>{/key}{/if}
        </div>
      </main>
      {#if !w.advanced}
        <nav class="bottom-nav glass" aria-label={ui("Разделы NEXORA")} style:--tab={Math.max(0,simpleRoutes.findIndex(item=>item.id===page||item.id==='more'&&!simpleRoutes.some(route=>route.id===page)))}>
          {#each simpleRoutes as route (route.id)}
            {@const selected=route.id===page||(route.id==='more'&&!simpleRoutes.some(item=>item.id===page))}
            <button class:active={selected} aria-current={route.id===page?'page':undefined} aria-label={t(route.id)} title={t(route.id)+' · '+friendlyRouteHint(locale,route.id)} onclick={()=>go(route.id)}>
              <route.icon size={19} aria-hidden="true"/><span>{t(route.id)}</span>
            </button>
          {/each}
        </nav>
      {/if}
    </div>
    </div>
    {#if vexoraOpen}
      <div id="app-panel-vexora" class="vexora-workspace" role="tabpanel" aria-labelledby="app-tab-vexora" hidden={activeApp!=='vexora'} inert={activeApp!=='vexora'}>
        <VexoraCenter {locale} bind:this={vexoraController} onPhaseChange={vexoraPhaseChanged}/>
      </div>
    {/if}
    {#if form}<Operation spec={form} workspace={w} {locale} onClose={()=>form=null} onSaved={saved}
      onMulti={()=>{form=null;multiReconcile=true}} onHistory={()=>go('history')}/>{/if}
    {#if multiReconcile}<Reconcile {w} {locale} close={()=>multiReconcile=false} {saved}/>{/if}
  {:else}
    <main class="welcome"><section class="welcome-shell loading"><Logo/><h1>NEXORA</h1><p>{error||ui("Загружаем рабочее пространство…")}</p>
      {#if error}<button class="secondary" onclick={()=>void initialize()}>{ui("Повторить")}</button>{/if}
    </section></main>
  {/if}
{/if}

{#if view==='main'}
<div class="notification-stack">
{#if activeApp==='nexora'&&starPrompt&&!w?.game&&!guide&&!form&&!successOffer&&!offer}
  <aside class="toast glass" role="status"><span>{t('starPrompt')}</span><button class="secondary" onclick={()=>dismissStar(true)}>{t('starAction')}</button><button class="icon-button" aria-label={t('close')} onclick={()=>dismissStar()}><X size={17}/></button></aside>
{/if}
{#if activeApp==='nexora'&&sharedPending>0&&page!=='goals'}
  <aside class="toast glass" role="status">
    <span>{t('sharedInvitations')} · {sharedPending}</span>
    <button class="secondary" onclick={()=>go('goals')}>{t('sharedGoals')}</button>
  </aside>
{/if}
{#if activeApp==='nexora'&&w&&boot?.locale&&!boot.recovery}
  {#if error}<div class="toast glass error" role="alert"><CircleAlert size={17}/><span>{error}</span><button class="icon-button" aria-label={ui("Закрыть предупреждение")} onclick={()=>error=''}><X size={18}/></button></div>
  {:else if toast}<div class="toast glass" role="status"><Check size={17}/><span>{toast}</span><button class="icon-button" aria-label={ui("Закрыть уведомление")} onclick={()=>toast=''}><X size={17}/></button></div>{/if}
{/if}
{#if successOffer?.version}
  <aside class="update-banner liquid-surface glass" aria-label={t('updateInstalled')}>
    <header class="update-banner-header">
      <h2 class="update-summary positive"><Check size={18}/><span>{t('updateInstalledVersion')} {successOffer.version}</span></h2>
      <button class="icon-button update-dismiss" aria-label={t('close')} onclick={()=>successOffer=null}><X size={17}/></button>
    </header>
    {#if successOffer.notes}<details><summary>{t('whatsNew')}</summary><p class="update-notes">{successOffer.notes}</p></details>{/if}
  </aside>
{:else if offer&&updatesNotifications&&!(updatesQuietGame&&w?.game&&!focused)}
  <aside class="update-banner liquid-surface glass" aria-label={t('updateAvailableTitle')}>
    <header class="update-banner-header">
      <div class="update-summary"><Logo size={33}/><div><h2>{t('updateAvailableTitle')}</h2><p class="muted">{offer.current_version} → {offer.latest_version}
        {offer.download_size?' · '+(offer.download_size/1048576).toFixed(1)+(" "+ui("МБ")):''}{offer.release_date?' · '+offer.release_date.slice(0,10):''}</p></div></div>
      <button class="icon-button update-dismiss" aria-label={t('close')} onclick={()=>dismissOffer()}><X size={17}/></button>
    </header>
    {#if showReleaseNotes}<p class="update-notes">{offer.release_notes||t('noReleaseNotes')}</p>{/if}
    <div class="actions"><button class="primary" onclick={updateNow}>{t('updateNow')}</button>
      <button class="secondary" onclick={()=>dismissOffer()}>{t('later')}</button>
      <button class="text-button" aria-expanded={showReleaseNotes} onclick={()=>showReleaseNotes=!showReleaseNotes}>{t('whatsNew')}</button>
      <button class="text-button" onclick={()=>dismissOffer(true)}>{t('skipVersion')}</button></div>
  </aside>
{/if}
</div>
{/if}


<style>
  .title-server{min-width:0;max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .friendly-more-link{align-items:center;gap:9px;padding-block:8px;min-height:46px}
  .more-link-copy{display:grid;gap:3px;min-width:0;line-height:1.25}
  .more-link-copy strong{font-weight:610;overflow-wrap:anywhere}
  .more-link-copy small{font-size:.76rem;color:var(--muted);font-weight:400;overflow-wrap:anywhere}
</style>
