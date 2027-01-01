<script lang="ts">
  import {onMount,tick,untrack} from 'svelte';
  import {CircleHelp,X} from 'lucide-svelte';
  import type {Locale} from './i18n';
  import {friendlyRouteHint} from './friendly-actions';
  import {getHelp,claimHint,helpLabels,claimBetaDay,betaDue,isBetaVersion,betaLabels} from './contextual-help';
  import {api} from './api';
  let {route,title,locale,visit,active,allowAuto,ready}:{route:string,title:string,locale:Locale,visit:number,active:boolean,allowAuto:boolean,ready:boolean}=$props();
  const duration=10000;
  let entry=$derived(getHelp(route,locale));
  let labels=$derived(helpLabels[locale]??helpLabels.ru);
  let button=$state<HTMLButtonElement>();
  let dialog=$state<HTMLDialogElement>();
  let notice=$state<HTMLElement>();
  let betaNotice=$state<HTMLElement>();
  let tip=$state(false),beta=$state(false),paused=$state(false);
  let actualVersion=$state('');
  let reportError=$state(false);
  let lastVisit=0, remaining=duration, started=0, generation=0;
  let clock:ReturnType<typeof setTimeout>|undefined;
  let outside:MutationObserver|undefined;
  let previousRoute='';
  let betaAttempted=false;
  let suppressFocus=false;
  function stopTimer(){if(clock!==undefined){clearTimeout(clock);clock=undefined;}}
  function closeTip(){generation++;stopTimer();outside?.disconnect();outside=undefined;tip=false;paused=false;remaining=duration;}
  function startTimer(){stopTimer();started=performance.now();clock=setTimeout(closeTip,remaining);}
  function pauseTimer(){if(!tip||paused)return;remaining=Math.max(0,remaining-(performance.now()-started));stopTimer();paused=true;}
  function resumeTimer(){if(!tip||!paused||notice?.contains(document.activeElement)||notice?.matches(':hover'))return;paused=false;startTimer();}
  function blocking(){return !active||!allowAuto||document.hidden||!document.hasFocus()||Boolean(document.querySelector('dialog[open]'));}
  function watchDialog(){
    outside?.disconnect();
    outside=new MutationObserver(()=>{if(document.querySelector('dialog[open]')){beta=false;closeTip();}});
    outside.observe(document.body,{subtree:true,attributes:true,attributeFilter:['open'],childList:true});
  }
  async function showTip(){
    if(blocking()||beta||!entry)return;
    const target=route, myGeneration=++generation;
    tip=true;await tick();
    if(myGeneration!==generation||target!==route||blocking()||!notice?.getClientRects().length){closeTip();return;}
    try{if(!claimHint(localStorage,target)){closeTip();return;}}catch{closeTip();return;}
    remaining=duration;startTimer();watchDialog();
  }
  async function showBeta(){
    if(betaAttempted||!isBetaVersion(actualVersion)||!ready||blocking())return;
    betaAttempted=true;try{if(!betaDue(localStorage,new Date()))return;}catch{return;}closeTip();beta=true;await tick();
    if(blocking()||!betaNotice?.getClientRects().length){beta=false;betaAttempted=false;return;}
    try{if(!claimBetaDay(localStorage,new Date()))beta=false;}catch{beta=false;}
  }
  async function readVersion(){try{actualVersion=(await api.appDetails()).version;}catch{actualVersion='';}}
  function dismissBeta(){beta=false;reportError=false;outside?.disconnect();outside=undefined;}
  async function reportBug(){try{await api.projectLink('issues');dismissBeta();}catch{reportError=true;}}
  function openHelp(){
    if(!entry||!active||!dialog||document.querySelector('dialog[open]'))return;
    closeTip();dismissBeta();suppressFocus=false;dialog.showModal();
  }
  function dismissDialog(){dialog?.close();}
  function restoreFocus(){if(!suppressFocus&&active)button?.focus({preventScroll:true});suppressFocus=false;}
  onMount(()=>{void readVersion();return()=>{stopTimer();outside?.disconnect();};});
  $effect(()=>{
    const changed=visit!==lastVisit;
    const onRoute=route, eligible=active&&allowAuto&&ready, newVisit=visit;
    // Read version reactively to permit the once-per-day notice after the
    // local native details call resolves, without polling or waiting loops.
    const v=actualVersion;
    untrack(()=>{
      if(previousRoute!==onRoute||!active){closeTip();beta=false;if(dialog?.open){suppressFocus=true;dialog.close();}previousRoute=onRoute;}
      if(!eligible){closeTip();beta=false;if(dialog?.open&&!active){suppressFocus=true;dialog.close();}}
      if(eligible&&v&&!betaAttempted&&isBetaVersion(v)){
        let due=false;try{due=betaDue(localStorage,new Date());}catch{}
        if(due){lastVisit=newVisit;void showBeta();return;}
        betaAttempted=true;
      }
      if(changed){lastVisit=newVisit;closeTip();if(eligible&&newVisit>0&&!beta)void showTip();}
    });
  });
</script>
{#if entry&&active}
  <button bind:this={button} class="icon-button context-help-button" type="button"
    aria-label={labels[3]+': '+title} title={labels[0]+': '+title} onclick={openHelp}><CircleHelp size={18} aria-hidden="true"/></button>
{/if}
{#if tip&&entry}
  <aside bind:this={notice} class="context-tip glass" aria-label={labels[0]+': '+title}
    onpointerenter={pauseTimer} onpointerleave={resumeTimer} onfocusin={pauseTimer} onfocusout={()=>void tick().then(resumeTimer)}>
    <div class="tip-copy"><strong>{title}</strong><p role="status">{friendlyRouteHint(locale,route)}</p></div>
    <button class="secondary" type="button" onclick={openHelp}>{labels[1]}</button>
    <button class="icon-button" type="button" aria-label={labels[2]} onclick={closeTip}><X size={16}/></button>
    <div class="tip-time" aria-hidden="true" class:paused><span></span></div>
  </aside>
{/if}
{#if beta}
  <aside bind:this={betaNotice} class="context-tip beta-notice glass" aria-label={betaLabels[locale][0]}>
    <div class="tip-copy"><strong>{betaLabels[locale][0]} · {actualVersion}</strong><p role="status">{betaLabels[locale][1]}</p>
      <button class="secondary" type="button" onclick={reportBug}>{betaLabels[locale][2]}</button>
      {#if reportError}<p role="alert">{{ru:'Не удалось открыть Issues. Попробуйте снова.',uk:'Не вдалося відкрити Issues. Спробуйте знову.',en:'Could not open Issues. Try again.',kk:'Issues ашылмады. Қайта көр.'}[locale]}</p>{/if}
    </div>
    <button class="icon-button" type="button" aria-label={labels[2]} onclick={dismissBeta}><X size={16}/></button>
  </aside>
{/if}
<dialog bind:this={dialog} class="dialog glass context-help-dialog" aria-labelledby="context-help-heading" onclose={restoreFocus}>
  {#if entry}
    <header class="dialog-header"><div><h2 id="context-help-heading">{title}</h2><p>{friendlyRouteHint(locale,route)}</p></div>
      <button class="icon-button" type="button" aria-label={labels[2]} onclick={dismissDialog}><X size={18}/></button></header>
    <p>{entry.detail}</p>
  {/if}
</dialog>
<style>
  .context-help-button{flex:none}
  .context-tip{position:fixed;z-index:70;inset-block-start:52px;inset-inline-end:12px;width:min(410px,calc(100vw - 24px));padding:12px;display:flex;align-items:flex-start;gap:9px;overflow:hidden;border-radius:14px;background:var(--surface, #211d2b);color:var(--text, #f5effa);box-sizing:border-box}
  .tip-copy{flex:1;min-width:0;overflow-wrap:anywhere}.tip-copy p{margin:4px 0 6px}
  .context-tip>.icon-button{flex:none}.context-tip button{min-height:36px}
  .tip-time{height:3px;background:transparent;position:absolute;inset-inline:0;bottom:0;overflow:hidden}
  .tip-time span{display:block;height:100%;background:currentColor;transform-origin:left;animation:context-countdown 10s linear forwards}
  .tip-time.paused span{animation-play-state:paused}
  @keyframes context-countdown{from{transform:scaleX(1)}to{transform:scaleX(0)}}
  .beta-notice{border:2px solid #e45b69}
  .context-help-dialog{max-inline-size:min(520px,calc(100vw - 24px));overflow-wrap:anywhere}
  @media(prefers-reduced-motion:reduce){.tip-time span{animation:none}}
  :global(.reduce-motion) .tip-time span{animation:none}
</style>
