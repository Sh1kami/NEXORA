<script lang="ts">
  import { onMount } from 'svelte';
  import { CircleAlert, LoaderCircle, Play, Radar, RefreshCw, ShieldCheck, Square } from 'lucide-svelte';
  import { api, type VexoraSession, type VexoraStatus } from './api';
  import { tr, type Locale } from './i18n';

  type Phase='checking'|'idle'|'starting'|'connecting'|'active'|'detached'|'stopping'|'not_installed'|'unavailable'|'error';
  type Session=VexoraSession & { origin:string };
  let {locale,onPhaseChange}: {locale:Locale;onPhaseChange:(phase:Phase,key:string)=>void}=$props();
  const t=(key:string)=>tr(locale,key);
  const stateKeys:Record<Phase,string>={
    checking:'vexoraChecking',idle:'vexoraIdle',starting:'vexoraStarting',
    connecting:'vexoraConnecting',active:'vexoraActive',detached:'vexoraDetached',
    stopping:'vexoraStopping',not_installed:'vexoraMissing',
    unavailable:'vexoraUnavailable',error:'vexoraError',
  };
  let phase=$state<Phase>('checking');
  let nativeState=$state<VexoraStatus['state']>('idle');
  let session=$state.raw<Session|null>(null);
  let frame=$state<HTMLIFrameElement>();
  let busy=$state(false);
  let active=false;
  let inspecting=false;
  let serial=0;
  let authSent=false;
  let sentHostFx:boolean|undefined;
  let handshakeTimer:ReturnType<typeof setTimeout>|undefined;
  let pendingLaunch:Promise<VexoraSession>|null=null;
  $effect(()=>onPhaseChange(phase,stateKeys[phase]));

  // A native session is trusted only at its verified, dynamically allocated
  // IPv4 loopback origin. The bearer never enters a URL, DOM or browser storage.
  function validated(raw:VexoraSession):Session|null{
    if(!raw||typeof raw.url!=='string'||typeof raw.token!=='string'||
        typeof raw.generation!=='string'||!raw.generation||raw.generation.length>128)return null;
    const match=/^http:\/\/127\.0\.0\.1:([1-9][0-9]{0,4})\/?$/.exec(raw.url);
    if(!match||Number(match[1])<1024||Number(match[1])>65535||
        !/^[A-Za-z0-9_-]{43,128}$/.test(raw.token))return null;
    const parsed=new URL(raw.url);
    if(parsed.origin===window.location.origin)return null; // cross-origin sandbox boundary
    return {url:parsed.origin+'/',origin:parsed.origin,token:raw.token,generation:raw.generation};
  }

  function resetFrame(){
    if(handshakeTimer)clearTimeout(handshakeTimer);
    handshakeTimer=undefined;
    authSent=false;sentHostFx=undefined;
    session=null;
    frame=undefined;
  }
  function beginHandshake(){
    if(handshakeTimer)clearTimeout(handshakeTimer);
    const expected=session;
    authSent=false;sentHostFx=undefined;
    phase='connecting';
    handshakeTimer=setTimeout(()=>{
      if(active&&session===expected&&phase==='connecting'){
        resetFrame();
        phase='error';
      }
    },20000);
  }
  function sendHostAppearance(){
    const expected=session;
    const target=frame?.contentWindow;
    if(!active||phase!=='active'||!expected||!target)return;
    const visualFx=document.documentElement.dataset.fx==='on';
    if(sentHostFx===visualFx)return;
    // The authenticated child receives only an ephemeral boolean preference,
    // never a persisted VEXORA setting, token, user data or broad origin.
    target.postMessage({type:'vexora:host-appearance',protocol:1,visual_fx:visualFx},expected.origin);
    sentHostFx=visualFx;
  }
  function onChildMessage(event:MessageEvent){
    const expected=session;
    const target=frame?.contentWindow;
    if(!active||!expected||!target||event.origin!==expected.origin||event.source!==target)return;
    const data:unknown=event.data;
    if(!data||typeof data!=='object'||!('protocol' in data)||data.protocol!==1||!('type' in data))return;
    if(data.type==='vexora:ready'){
      if(phase==='active')beginHandshake(); // verified child reloaded
      target.postMessage({type:'vexora:auth',protocol:1,token:expected.token},expected.origin);
      authSent=true;
    }else if(data.type==='vexora:authenticated'&&phase==='connecting'&&authSent){
      if(handshakeTimer)clearTimeout(handshakeTimer);
      handshakeTimer=undefined;
      phase='active';
      sendHostAppearance();
    }
  }

  async function launch(){
    if(!active||busy)return;
    const request=++serial;
    busy=true;
    resetFrame();
    phase='starting';
    nativeState='starting';
    let requested:Promise<VexoraSession>|null=null;
    try{
      requested=api.vexoraStart();pendingLaunch=requested;
      const raw=await requested;
      if(!active||request!==serial)return;
      nativeState='running';
      const checked=validated(raw);
      if(!checked){phase='error';return;}
      session=checked;
      beginHandshake();
    }catch{
      if(active&&request===serial){nativeState='error';phase='error';}
    }finally{
      if(pendingLaunch===requested)pendingLaunch=null;
      if(active&&request===serial)busy=false;
    }
  }

  async function inspect(openExisting=false,manual=false){
    if(!active||busy||inspecting)return;
    inspecting=true;
    const request=serial;
    try{
      const next=await api.vexoraStatus();
      if(!active||request!==serial)return;
      if(!next||!['not_installed','idle','running','starting','error','unavailable'].includes(next.state)){
        resetFrame();nativeState='unavailable';phase='unavailable';return;
      }
      nativeState=next.state;
      if(next.state==='running'){
        if(session)return;
        if(openExisting){await launch();return;}
        if(phase!=='error'||manual)phase='detached';
      }else{
        resetFrame();
        if(phase==='error'&&!manual&&next.state==='idle')return;
        phase=next.state;
      }
    }catch{
      if(!active||request!==serial)return;
      // Never surface raw invoke errors; a defective native component must
      // not reveal a token or interfere with financial navigation.
      resetFrame();nativeState='unavailable';phase='unavailable';
    }finally{
      inspecting=false;
    }
  }

  async function stop():Promise<boolean>{
    // StopGuard cancels unpacking, and a late start response is also drained
    // before the parent is allowed to remove this workspace.
    if(!active||(busy&&phase!=='starting'))return false;
    const request=++serial;
    const starting=pendingLaunch;
    busy=true;
    resetFrame();
    phase='stopping';
    try{
      let result=await api.vexoraStop();
      if(starting){
        await starting.catch(()=>null);
        if(!active||request!==serial)return false;
        const after=await api.vexoraStatus();
        result=['running','starting','error'].includes(after.state)?await api.vexoraStop():after;
      }
      if(!active||request!==serial)return false;
      nativeState=result.state;
      phase=result.state==='running'?'detached':result.state;
      return ['idle','not_installed','unavailable'].includes(result.state);
    }catch{
      if(active&&request===serial){nativeState='error';phase='error';}
      return false;
    }finally{
      if(active&&request===serial)busy=false;
    }
  }
  export async function requestClose():Promise<boolean>{return stop();}

  onMount(()=>{
    active=true;
    window.addEventListener('message',onChildMessage);
    const appearanceObserver=new MutationObserver(sendHostAppearance);
    appearanceObserver.observe(document.documentElement,{attributes:true,attributeFilter:['data-fx']});
    void inspect(true,true);
    const poll=setInterval(()=>{
      if(!document.hidden)void inspect(phase==='starting'&&!busy);
    },5000);
    return()=>{
      active=false;
      serial++;
      clearInterval(poll);
      window.removeEventListener('message',onChildMessage);
      appearanceObserver.disconnect();
      resetFrame(); // the native parent may keep its own core running in background
    };
  });
  let canStop=$derived(phase==='starting'||(!busy&&(nativeState==='running'||nativeState==='error'||nativeState==='starting')));
  let waiting=$derived(phase==='checking'||phase==='starting'||phase==='connecting'||phase==='stopping');
  let hint=$derived(phase==='not_installed'?'vexoraMissingHint':phase==='unavailable'?'vexoraUnsupportedHint':
                    phase==='error'?'vexoraConnectHint':waiting?'vexoraStartWait':'vexoraIntro');
</script>

<main class="vexora-center" class:connected={Boolean(session)} aria-label="VEXORA">
  {#if !session}<header class="module-heading">
    <div class="brand">
      <div class="brand-icon" aria-hidden="true"><Radar size={25} strokeWidth={1.7}/></div>
      <div><h1>VEXORA</h1><p>{t('vexoraSubtitle')}</p></div>
    </div>
    <div class="module-actions">
      <span class="module-status" class:online={phase==='active'} class:failed={phase==='error'||phase==='not_installed'||phase==='unavailable'} role="status">
        {#if waiting}<LoaderCircle size={14} class="spin" aria-hidden="true"/>{:else}<i aria-hidden="true"></i>{/if}
        {t(stateKeys[phase])}
      </span>
      {#if canStop}
        <button class="secondary stop-button" onclick={()=>void stop()}><Square size={14} aria-hidden="true"/>{t('vexoraStop')}</button>
      {/if}
    </div>
  </header>{/if}

  {#if session}
    {#key session.generation}
      <div class="frame-shell" aria-busy={phase!=='active'}>
        <iframe bind:this={frame} src={session.url} title="VEXORA"
          sandbox="allow-scripts allow-same-origin allow-forms allow-downloads"
          referrerpolicy="no-referrer"
          class:frame-hidden={phase!=='active'}></iframe>
        {#if phase!=='active'}
          <div class="frame-wait" role="status"><LoaderCircle size={28} class="spin" aria-hidden="true"/><strong>{t('vexoraConnecting')}</strong></div>
        {/if}
      </div>
    {/key}
  {:else}
    <div class="glass launcher">
      <div class="launcher-mark" aria-hidden="true">
        {#if waiting}<LoaderCircle size={48} class="spin" strokeWidth={1.3}/>
        {:else if phase==='error'||phase==='not_installed'||phase==='unavailable'}<CircleAlert size={44} strokeWidth={1.4}/>
        {:else}<Radar size={56} strokeWidth={1.35}/>{/if}
      </div>
      <h2>{phase==='idle'||phase==='detached'?t('vexoraLaunchTitle'):t(stateKeys[phase])}</h2>
      <p class="launch-description">{t(hint)}</p>
      {#if phase==='idle'||phase==='detached'}
        <button class="primary launch-button" onclick={()=>void launch()} disabled={busy}><Play size={17} aria-hidden="true"/>{t('vexoraLaunch')}</button>
      {:else if phase==='error'}
        <button class="primary launch-button" onclick={()=>void launch()} disabled={busy}><RefreshCw size={17} aria-hidden="true"/>{t('vexoraRetry')}</button>
      {:else if phase==='not_installed'||phase==='unavailable'}
        <button class="secondary" onclick={()=>void inspect(true,true)}><RefreshCw size={16} aria-hidden="true"/>{t('vexoraRefresh')}</button>
      {/if}
      {#if phase==='idle'||phase==='detached'}
        <div class="launcher-notes">
          <span><ShieldCheck size={15} aria-hidden="true"/>{t('vexoraVirtualOnly')}</span>
          <span>{t('vexoraIndependent')}</span><span>{t('vexoraLocalOnly')}</span>
        </div>
      {/if}
    </div>
  {/if}
  {#if phase==='detached'}<p class="background-hint">{t('vexoraBackground')}</p>{/if}
</main>

<style>
  .vexora-center{min-width:0;height:100%;min-height:0;display:grid;grid-template-rows:auto minmax(min-content,1fr);gap:12px;padding:clamp(12px,2vw,26px);overflow-y:auto;overflow-x:hidden;scrollbar-width:none;--vexora-accent:#72d9fa}
  .vexora-center::-webkit-scrollbar{display:none}
  .vexora-center.connected{display:block;padding:0;overflow:hidden}
  .module-heading{display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap;margin-bottom:3px}
  .brand{display:flex;align-items:center;gap:11px;min-width:0}
  .brand-icon{display:grid;place-items:center;width:48px;height:48px;flex:none;color:var(--vexora-accent);border:1px solid #7bd4fb40;border-radius:15px;background:radial-gradient(circle at 45% 0%,#56c6ff39,transparent 75%),#142838;box-shadow:inset 0 1px #ffffff12}
  .brand h1{font-size:1.65rem;letter-spacing:.025em}
  .brand p{color:var(--muted);font-size:.86rem;margin-top:2px}
  .module-actions{display:flex;align-items:center;gap:8px;flex-wrap:wrap}
  .module-status{display:inline-flex;align-items:center;gap:7px;font-size:.82rem;color:var(--muted);border:1px solid var(--line);border-radius:999px;padding:7px 10px;white-space:nowrap}
  .module-status i{width:7px;height:7px;border-radius:50%;background:#8292a8}
  .module-status.online{color:var(--positive)}
  .module-status.online i{background:var(--positive);box-shadow:0 0 8px var(--positive)}
  .module-status.failed{color:var(--negative)}
  .module-status.failed i{background:var(--negative)}
  .stop-button{font-size:.82rem;padding:7px 10px;min-height:32px}
  .launcher{min-height:clamp(320px,56vh,470px);border-radius:22px;display:flex;flex-direction:column;justify-content:center;align-items:center;gap:14px;padding:30px 20px;text-align:center;background:radial-gradient(ellipse at 50% 0%,#38bdf81c,transparent 55%),linear-gradient(145deg,rgb(var(--material) / .30),rgb(var(--canvas) / .20));border-color:#8bdcfa38;box-shadow:inset 0 1px #ffffff0d}
  .launcher-mark{display:grid;place-items:center;width:104px;height:104px;border-radius:30px;color:var(--vexora-accent);background:linear-gradient(155deg,#30a7d832,#17324499);border:1px solid #90d5ff2b;box-shadow:0 10px 42px #0d0e1740,inset 0 1px #ffffff10}
  .launcher h2{font-size:clamp(1.2rem,2.5vw,1.65rem);line-height:1.25}
  .launch-description{color:var(--muted);max-width:480px;font-size:.94rem}
  .launch-button{margin-top:5px;min-height:43px;background:#86dafe;color:#0d2635;border-color:#c2f0ff60;box-shadow:0 5px 22px #31a9ef25}
  button.launch-button:hover:not(:disabled){background:#b9eaff;box-shadow:0 5px 24px #31a9ef45}
  .launcher-notes{display:flex;flex-wrap:wrap;justify-content:center;gap:7px;margin-top:10px}
  .launcher-notes span{display:inline-flex;align-items:center;gap:5px;padding:6px 10px;border:1px solid var(--line);border-radius:100px;color:var(--muted);font-size:.8rem}
  .launcher-notes span:first-child{color:var(--positive)}
  .frame-shell{position:relative;min-width:0;width:100%;height:100%;border:0;border-radius:0;overflow:hidden;background:transparent}
  .frame-shell iframe{display:block;width:100%;height:100%;border:0;background:transparent}
  .frame-hidden{visibility:hidden}
  .frame-wait{position:absolute;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:13px;color:var(--vexora-accent);text-align:center}
  .background-hint{font-size:.78rem;color:var(--muted);margin-inline:2px}
  :global(.vexora-center .spin){animation:vexora-spin 1s linear infinite;color:var(--vexora-accent)}
  @keyframes vexora-spin{to{transform:rotate(360deg)}}
  @media(prefers-reduced-motion:reduce){:global(.vexora-center .spin){animation:none}}
  @media(max-width:720px){.module-heading{gap:8px}.module-actions{gap:6px}.brand-icon{width:40px;height:40px;border-radius:12px}.brand h1{font-size:1.36rem}.module-status{font-size:.76rem;padding:6px 8px}.stop-button{font-size:.76rem}.launcher{padding:20px 12px}.launcher-mark{width:86px;height:86px}}
</style>
