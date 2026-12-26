<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { api, message } from './api';
  import { tr, type Locale } from './i18n';
  import type {CloudSession} from './cloud-session';
  import VoiceInput from './VoiceInput.svelte';
  type Setup={ram:number;vram?:number;threads:number;running:boolean;cloud:boolean;cloudAuthenticated:boolean;recommended:string|null;saved:string|null;freeGiB:number|null;cpuOnly:boolean;lowGame:boolean;allowGame:boolean;managedBackend:boolean;backends:Record<string,string>;models:{id:string;gb:number;min:number;installed:boolean;bytes?:number|null}[]};
  type Quota={limit:number;remaining:number;reserved:number;used?:number;cost:number;resetsAt:string;available?:boolean};
  type Answer={answer:string|null;reference?:boolean;definition?:boolean;exemption?:boolean;general?:boolean;guidance?:string|null;verdict?:'yes'|'no'|'uncertain'|null;missingReference?:string;evidenceQuote?:string|null;archiveFreshness?:{archiveStale:boolean;archiveSuccessful:number}|null;sources:{id:number;title:string;section:string;source:string}[]};
  type Turn={question:string;result:Answer};
  type ModelTest={ok:boolean;loadMs:number|null;contextMs:number|null;firstTokenMs:number|null;elapsedMs:number;tokensPerSecond:number|null};
  let {locale,game,compact=false,voiceOnOpen=false,cloudSession='local'}: {locale:Locale;game:boolean;compact?:boolean;voiceOnOpen?:boolean;cloudSession?:CloudSession}=$props();
  const t=(key:string)=>tr(locale,key);
  let setup=$state<Setup|null>(null);
  let setupFailed=$state(false);
  let quota=$state<Quota|null>(null);
  let quotaFailed=$state(false);
  let localSection=$state<HTMLElement>();
  let provider=$state('local');
  let consent=$state(false);
  let question=$state('');
  let model=$state('');
  let answer=$state<Answer|null>(null);
  let history=$state<Turn[]>([]);
  let voiceDraft=$state(false);
  let voiceSuggestion=$state('');
  let phase=$state('');
  let sourceArticle=$state<{title:string;section:string;text:string;source:string;server:string}|null>(null);
  let sourceEdition=$state('');
  let sourceDialog=$state<HTMLDialogElement>();
  let deleteDialog=$state<HTMLDialogElement>();
  let busy=$state(false);
  let voiceBusy=$state(false);
  let calibrating=$state(false);
  type Calibration={backend:string;trial:number;completed:number;total:number};
  let calibration=$state<Calibration|null>(null);
  let cancelPending=$state(false);
  const attemptedCalibration=new Set<string>();
  let error=$state('');
  type DownloadProgress={status:string;total?:number;completed?:number;transferred?:number};
  let progress=$state<DownloadProgress|null>(null);
  let speed=$state<number|null>(null);
  let lastSample:{at:number;bytes:number}|null=null;
  function downloadProgress(next:DownloadProgress){
    progress=next;
    if(!['aiDownloadRuntime','aiDownloadModel'].includes(next.status)){speed=null;lastSample=null;return;}
    const at=performance.now(),bytes=next.transferred??0;
    if(!lastSample||bytes<lastSample.bytes){lastSample={at,bytes};speed=null;return;}
    const seconds=(at-lastSample.at)/1000;
    if(seconds>=.5){const instant=(bytes-lastSample.bytes)/seconds;speed=speed===null?instant:speed*.65+instant*.35;lastSample={at,bytes};}
  }
  const formatNumber=(value:number)=>new Intl.NumberFormat(locale,{maximumFractionDigits:1}).format(value);
  function formatBytes(value:number){return value>=1e9?`${formatNumber(value/1e9)} ${t('downloadGB')}`:`${formatNumber(value/1e6)} ${t('downloadMB')}`;}
  let modelTest=$state<ModelTest|null>(null);
  let selected=$derived(setup?.models.find(entry=>entry.id===model));
  let gameAllowsAnswer=$derived(!game||setup?.allowGame||(setup?.lowGame&&model==='qwen2.5:1.5b'));
  let articleLookup=$derived(/^(?:(?:покажи|прочитай|найди|что такое|что означает|статья|статью|ст\.)\s+)*(?:(?:дк|ук|пк|гк|акш[сs]|ак|ткш[сs]|тк|скш[сs]|кэсп|(?:дорожный|уголовный|процессуальный|гражданский|административный|трудовой|судебный)\s+кодекс)\s*(?:ст\.?\s*)?\d+(?:\.\d+)*|\d+(?:\.\d+)*\s*(?:дк|ук|пк|гк|акш[сs]|ак|ткш[сs]|тк|скш[сs]|кэсп|(?:дорожного|уголовного|процессуального|гражданского|административного|трудового|судебного)\s+кодекса))(?:\s+(?:что\s+это|что\s+означает))?[.?]?$/i.test(question.trim()));
  let detentionLookup=$derived(/кафа|кафн|кефа|кефн|наручник|задерж|арест|посад|затрим|handcuff|detain|arrest|тұтқын|ұста/i.test(question));
  let offlineLookup=$derived(articleLookup||detentionLookup||/^(?:что такое|что означает|объясни|what is|define)\s+(?:нрп|нрд|мг|mg|nrp|nrd|nonrp|metagaming)[.?]?$/i.test(question.trim()));
  let cloudReady=$derived(cloudSession==='online'&&setup?.cloudAuthenticated===true);
  let canAsk=$derived(provider==='local'?!!(offlineLookup||gameAllowsAnswer&&selected?.installed):!!(cloudReady&&consent&&quota?.available&&quota.remaining>=quota.cost));
  let historyGeneration=0;
  let disposed=false;
  async function loadHistory(next=provider){
    const generation=++historyGeneration;
    const previous=await api.assistant<Turn[]>('history',{provider:next});
    if(!disposed&&generation===historyGeneration&&provider===next)history=previous;
  }
  async function changeProvider(next:string){provider=next;consent=false;answer=null;history=[];try{await loadHistory(next);}catch(cause){error=message(cause);}}
  async function clearHistory(){const next=provider,generation=++historyGeneration;try{const previous=await api.assistant<Turn[]>('clear_history',{provider:next});if(!disposed&&generation===historyGeneration&&provider===next){history=previous;answer=null;question='';}}catch(cause){if(!disposed)error=message(cause);}}
  function readable(value:string|null|undefined){
    const cleaned=value?.trim();return cleaned&&!['null','none','n/a'].includes(cleaned.toLowerCase())?cleaned:null;
  }
  function voiceText(text:string,suggestion?:string|null){
    question=Array.from(text).slice(0,1500).join('');
    voiceSuggestion=Array.from(suggestion??'').slice(0,1500).join('');
    voiceDraft=true; // No reliable per-word confidence is exposed by the local engine.
  }
  function applyVoiceSuggestion(){question=voiceSuggestion;voiceSuggestion='';}

  async function refresh(){
    setupFailed=false;
    try{const next=await api.assistant<Setup>('setup');if(!next||!Array.isArray(next.models))throw new Error(t('aiSetupFailed'));setup=next;}
    catch(cause){if(!setup)setupFailed=true;throw cause;}
    if(!model)model=setup.saved||setup.recommended||'';
    if(setup.cloud){
      quotaFailed=false;
      void api.assistant<Quota>('quota').then(value=>quota=value).catch(()=>{quotaFailed=true;quota=null});
    }
  }
  async function command(name:string, options:Record<string,boolean>={}){
    if(voiceBusy)return;
    busy=true;error='';phase='';
    try{
      if(name==='ask'){
        voiceDraft=false;voiceSuggestion='';
        answer=null;
        const next=provider;
        const result=await api.assistant<Answer>(name,{provider,consent,question,model});
        if(disposed||provider!==next)return;
        answer={...result,answer:readable(result.answer),guidance:readable(result.guidance)};
        void loadHistory().catch(cause=>error=message(cause));
        void refresh().catch(cause=>error=message(cause));
        return;
      }else if(name==='model_test'){
        modelTest=null;
        modelTest=await api.assistant<ModelTest>(name,{model});
      }else if(name==='calibrate'){
        calibrating=true;calibration=null;attemptedCalibration.add(model);
        await api.assistant(name,{model});
        calibrating=false;calibration=null;
      }else if(name==='delete_model'){
        await api.assistant(name,{model,confirmed:true});deleteDialog?.close();
      }else if(name!=='refresh'){
        await api.assistant(name,{model,...options});
      }
      await refresh();
      if(provider==='local'&&!compact&&model&&!game&&setup?.managedBackend&&!setup.cpuOnly&&setup.models.some(entry=>entry.id===model&&entry.installed)&&!setup.backends?.[model]&&!attemptedCalibration.has(model)){
        attemptedCalibration.add(model);
        calibrating=true;
        try{await api.assistant('calibrate',{model});await refresh();}finally{calibrating=false;}
      }
    }catch(cause){error=message(cause)}finally{busy=false;phase='';progress=null;speed=null;lastSample=null;calibrating=false;calibration=null;cancelPending=false;}
  }
  onMount(()=>{
    void command('refresh');void loadHistory().catch(cause=>error=message(cause));
    const detach=listen<DownloadProgress>('nexora-ai-download',event=>downloadProgress(event.payload));
    const detachCalibration=listen<Calibration>('nexora-ai-calibration',event=>{calibrating=true;calibration=event.payload;});
    const detachPhase=listen<string>('nexora-ai-phase',event=>phase=event.payload);
    return ()=>{disposed=true;historyGeneration++;void detach.then(fn=>fn()).catch(()=>{});void detachCalibration.then(fn=>fn()).catch(()=>{});void detachPhase.then(fn=>fn()).catch(()=>{});};
  });
  async function cancelCalibration(){if(cancelPending)return;cancelPending=true;try{await api.assistant('cancel_calibration');}catch(cause){error=message(cause);cancelPending=false;}}
  async function source(id:number){try{
    const [article,catalog]=await Promise.all([api.legal<NonNullable<typeof sourceArticle>>('get',{id}),api.legal<{snapshots:{server:string;date:string}[]}>('catalog')]);
    sourceArticle=article;sourceEdition=catalog.snapshots.find(item=>item.server===article.server)?.date??'';sourceDialog?.showModal();
  }catch(cause){error=message(cause)}}
  async function openSource(url:string){try{await api.legal('open',{url})}catch(cause){error=message(cause)}}
</script>
{#if compact}<div class="between"><span class="muted">{t('aiAssistantIntro')}</span><button class="text-button" onclick={()=>api.native('navigate',{mode:'assistant'})}>{t('settings')}</button></div>{:else}
<header class="page-heading"><h1>NEXORA AI</h1><p>{t('aiAssistantIntro')}</p></header>
<div class="more-grid legal-grid">
  <section class="glass card ai-setup-card" bind:this={localSection} tabindex="-1" data-testid="ai-local-setup">
    <h2>{t('local')} · Ollama</h2>
    <div class="ai-setup-body" aria-busy={!setup&&!setupFailed}>
    {#if setup}
      <p class="muted">RAM {setup.ram} GiB · VRAM {setup.vram??'—'} GiB · CPU {setup.threads}{#if setup.freeGiB!==null} · {t('freeDisk')} {setup.freeGiB} GiB{/if}</p>
      {#if !setup.running}<p class="muted">{t('runtimeSize')}</p>{/if}
      <label>Qwen2.5
        <select bind:value={model} disabled={busy} onchange={()=>{modelTest=null;void command('select_model')}}>
          {#each setup.models as item (item.id)}
            <option value={item.id} disabled={item.min>setup.ram&&!item.installed}>{item.id} · {item.bytes?formatBytes(item.bytes):`~${item.gb} GB`}{item.installed?' · '+t('installed'):''}{item.id===setup.recommended?' · '+t('recommended'):''}</option>
          {/each}
        </select>
      </label>
      <label class="check"><input type="checkbox" checked={setup.cpuOnly} disabled={busy} onchange={event=>command('load_options',{cpuOnly:event.currentTarget.checked})}/> {t('cpuOnly')}</label>
      <label class="switch-row"><span>{t('gameAllow')}</span><input type="checkbox" role="switch" checked={setup.allowGame} disabled={busy} onchange={event=>command('load_options',{allowGame:event.currentTarget.checked})}/></label>
      {#if game&&!gameAllowsAnswer}<p class="muted">{t('pause')}</p>{/if}
      {#if setup.managedBackend&&!setup.cpuOnly&&setup.backends?.[model]}<p class="muted">{t('backendSelected')} · {setup.backends[model]}</p>{/if}
      {#if calibrating}<div class="ai-download-progress" role="status"><p>{t('backendCalibrating')}</p>
        {#if calibration}<div class="between"><strong>{calibration.backend} · {t(calibration.trial?'backendTrial':'backendStarting')} {calibration.trial?`${calibration.trial}/3`:''}</strong><span>{Math.floor(100*calibration.completed/calibration.total)}%</span></div><progress max={calibration.total} value={calibration.completed}></progress>{:else}<progress></progress>{/if}
        <button class="secondary" disabled={cancelPending||!calibration} onclick={cancelCalibration}>{t(cancelPending?'backendCancelling':'cancel')}</button></div>{/if}
      {#if model==='qwen2.5:1.5b'}<p class="muted">{t('extractiveModel')}</p>{/if}
      <div class="actions">
        <button class="secondary" disabled={busy} onclick={()=>command('refresh')}>{t('refresh')}</button>
        <button class="primary" disabled={busy||!selected||selected.installed||(setup.freeGiB!==null&&setup.freeGiB<selected.gb)} onclick={()=>command('pull')}>{t(setup.running?'download':'aiDownloadAll')}</button>
        <button class="secondary" disabled={busy||!gameAllowsAnswer||!selected?.installed} onclick={()=>command('model_test')}>{t('testModel')}</button>
        <button class="secondary" disabled={busy||!selected?.installed} onclick={()=>deleteDialog?.showModal()}>{t('aiDeleteModel')}</button>
        {#if selected&&!selected.installed&&setup.freeGiB!==null&&setup.freeGiB<selected.gb}<p class="muted">{t('aiInsufficientDisk')}</p>{/if}
        {#if setup.managedBackend}<button class="secondary" disabled={busy||game||setup.cpuOnly||!selected?.installed} onclick={()=>command('calibrate')}>{t('backendTest')}</button>{/if}
      </div>
      {#if setup.managedBackend}<p class="muted">{t('backendExplanation')}</p>{/if}
      {#if modelTest}
        <p role="status" class:positive={modelTest.ok} class:negative={!modelTest.ok}>{t(modelTest.ok?'testPassed':'testFailed')}</p>
        <ul class="muted">
          {#if modelTest.loadMs!==null}<li>{t('modelLoadTime')} · {Math.round(modelTest.loadMs)} ms</li>{/if}
          {#if modelTest.contextMs!==null}<li>{t('modelContextTime')} · {Math.round(modelTest.contextMs)} ms</li>{/if}
          {#if modelTest.firstTokenMs!==null}<li>{t('modelFirstToken')} · {modelTest.firstTokenMs} ms</li>{/if}
          <li>{t('modelTotalTime')} · {modelTest.elapsedMs} ms</li>
          {#if modelTest.tokensPerSecond!==null}<li>{t('modelGenerationSpeed')} · {modelTest.tokensPerSecond.toFixed(1)}</li>{/if}
        </ul>
      {/if}
      {#if progress}
        <div class="ai-download-progress" role="status">
          <div class="between"><strong>{t(progress.status)}</strong>{#if progress.total&&progress.completed!==undefined}<strong>{formatNumber(100*progress.completed/progress.total)}%</strong>{/if}</div>
          {#if progress.total&&progress.completed!==undefined}
            <progress aria-label={t(progress.status)} max={progress.total} value={progress.completed}></progress>
            <p class="muted">{formatBytes(progress.completed)} / {formatBytes(progress.total)}{#if speed!==null} · {formatNumber(speed/1e6)} {t('downloadMBps')}{/if}</p>
          {:else}<progress aria-label={t(progress.status)}></progress>{/if}
        </div>
      {/if}
    {:else if setupFailed}
      <p class="muted" role="status">{t('aiSetupFailed')}</p>
      <button class="secondary" disabled={busy} onclick={()=>command('refresh')}>{t('refresh')}</button>
    {:else}
      <p class="muted" role="status">{t('aiSetupLoading')}</p>
      <div class="ai-setup-placeholder" aria-hidden="true">
        <span class="ai-skeleton short"></span><span class="ai-skeleton field"></span>
        <span class="ai-skeleton"></span><span class="ai-skeleton"></span>
        <div class="ai-skeleton-buttons"><span></span><span></span><span></span><span></span></div>
      </div>
    {/if}
    </div>
  </section>
  <section class="glass card ai-setup-card ai-quota-card" data-testid="ai-quota-setup">
    <h2>{t('quota')}</h2>
    <div class="ai-setup-body" aria-busy={!setup&&!setupFailed||!!setup?.cloud&&!quota&&!quotaFailed}>
    {#if quota}
      <p>{t('quotaTotal')} · {quota.limit.toLocaleString(locale)}</p>
      {#if quota.used!==undefined}<p>{t('quotaUsed')} · {quota.used.toLocaleString(locale)}</p>{/if}
      <p>{t('quotaReserved')} · {quota.reserved.toLocaleString(locale)}</p>
      <p>{t('quotaRemaining')} · {quota.remaining.toLocaleString(locale)}</p>
      <progress aria-label={t('quota')} max={quota.limit} value={quota.limit-quota.remaining}></progress>
      <p>{new Intl.NumberFormat(locale,{style:'percent',maximumFractionDigits:1}).format((quota.limit-quota.remaining)/quota.limit)}</p>
      <p class="muted">{t('quotaReset')} · {new Date(quota.resetsAt).toLocaleString(locale,{dateStyle:'short',timeStyle:'short'})}</p>
      <p role="status">{t(quota.available!==true?'quotaUnavailable':quota.remaining<quota.cost?'quotaExhausted':'quotaReady')}</p>
    {:else}<p class="muted">{(!setup&&!setupFailed||setup?.cloud&&!quotaFailed)?t('loading'):t('quotaUnavailable')}</p>{/if}
    <p class="muted">{t('freeProject')}</p>
    <button class="secondary" onclick={()=>{localSection?.scrollIntoView({block:'start'});localSection?.focus({preventScroll:true})}}>{t('downloadAssistant')}</button>
    </div>
  </section>
</div>
{/if}
<form class="glass card" onsubmit={event=>{event.preventDefault();void command('ask')}}>
  <div class="segment" role="group" aria-label="NEXORA AI">
    <button type="button" class:active={provider==='local'} disabled={busy||voiceBusy} onclick={()=>changeProvider('local')}>{t('local')}</button>
    <button type="button" class:active={provider==='cloud'} disabled={busy||voiceBusy||!cloudReady||quota?.available!==true} onclick={()=>changeProvider('cloud')}>{t('cloud')}</button>
  </div>
  {#if history.length}<details class="ai-conversation"><summary>{t('aiConversation')} · {history.length}</summary>
    {#each history as turn,index (index)}<div class="ai-turn"><strong>{turn.question}</strong><p>{readable(turn.result.answer)??readable(turn.result.guidance)??t('noEvidence')}</p></div>{/each}
    </details><button type="button" class="text-button" disabled={busy||voiceBusy} onclick={clearHistory}>{t('aiClearConversation')}</button>{/if}
  {#if setup?.cloud&&!cloudReady}<p class="muted">{t('aiGoogleRequired')}</p>{/if}
  {#if setup&&provider==='local'&&!selected?.installed&&!offlineLookup}<p class="muted">{t('aiModelRequired')}</p>{/if}
  {#if provider==='local'&&game&&!gameAllowsAnswer&&!offlineLookup}<div class="notice"><p>{t('aiGamePaused')}</p><button type="button" class="secondary" disabled={busy} onclick={()=>command('load_options',{allowGame:true})}>{t('aiPermitSelected')}</button></div>{/if}
  <label>{t('ask')}<textarea bind:value={question} oninput={()=>voiceSuggestion=''} placeholder={t('aiQuestionExample')} minlength="3" maxlength="1500" required></textarea></label>
  <VoiceInput {locale} {game} disabled={busy} autoStart={voiceOnOpen} onBusy={value=>voiceBusy=value} onText={voiceText}/>
  {#if voiceDraft}
    <p class="muted" role="status">{t('voiceReview')}</p>
    {#if voiceSuggestion}
      <div class="notice voice-suggestion"><strong>{t('voiceSuggestion')}</strong><p>{voiceSuggestion}</p>
        <button type="button" class="secondary" disabled={busy||voiceBusy} onclick={applyVoiceSuggestion}>{t('voiceApplySuggestion')}</button>
      </div>
    {/if}
  {/if}
  {#if provider==='cloud'}<label class="switch-row ai-consent"><span>{t('consent')}</span><input type="checkbox" role="switch" bind:checked={consent}/></label>{/if}
  <button class="primary" disabled={busy||voiceBusy||!canAsk}>{busy?t('loading'):t('ask')}</button>
  {#if busy&&phase}<p class="muted" role="status">{t(phase)}</p>{/if}
</form>
{#if error}<p class="notice error" role="alert">{error}</p>{/if}
{#if answer}
  <section class="glass card legal-article" aria-label={t('aiAnswer')} aria-live="polite">
    {#if answer.missingReference&&!answer.guidance&&!answer.answer}<h2>{t('aiArticleNotFound')}</h2>
    {:else if answer.verdict}<h2 class:positive={answer.verdict==='yes'} class:negative={answer.verdict==='no'}>{t(answer.verdict==='yes'?'aiVerdictYes':answer.verdict==='no'?'aiVerdictNo':'aiVerdictUncertain')}</h2>{/if}
    {#if answer.guidance}<h3>{t('aiPracticalGuidance')}</h3><p>{answer.guidance}</p>{/if}
    {#if answer.reference}<h2>{t('aiDirectArticle')}</h2>{/if}
    {#if answer.general}<p class="muted">{t('aiGeneralAnswer')}</p>{/if}
    {#if answer.answer}<p>{answer.answer}</p>{:else if !answer.guidance&&!answer.missingReference}<p>{t('noEvidence')}</p>{/if}
    {#if answer.sources.some(item=>item.source==='https://forum.majestic-rp.ru/')}
      <p class="muted">{t('aiMirrorNotice')}</p>
      {#if answer.archiveFreshness?.archiveSuccessful}<p class="muted">{t('rulesArchiveSuccess')} · {new Date(answer.archiveFreshness.archiveSuccessful*1000).toLocaleString(locale)}</p>{/if}
      {#if answer.archiveFreshness?.archiveStale!==false}<p class="notice">{t('aiMirrorStale')}</p>{/if}
    {/if}
    {#if answer.evidenceQuote}<p class="muted"><strong>{t('aiEvidencePassage')}</strong></p><blockquote>{answer.evidenceQuote}</blockquote>{/if}
    {#if answer.missingReference}<p class="muted">{t('aiMissingArticle')} · {answer.missingReference}</p>{/if}
    {#if answer.definition}<p class="muted">{t('aiDefinitionNote')}</p>{/if}
    {#if answer.exemption}<p class="muted">{t('aiExemptionNote')}</p>{/if}
    {#if !answer.answer&&answer.sources.length}<p class="muted">{t('aiRelatedRules')}</p>{/if}
    {#each answer.sources as item (item.id)}<button class="text-button" onclick={()=>source(item.id)}>{item.title} {item.section}</button>{/each}
  </section>
{/if}
<dialog class="dialog glass legal-article" bind:this={sourceDialog} onclose={()=>sourceArticle=null}>
  {#if sourceArticle}<article><header class="dialog-header"><h2>{sourceArticle.title} {sourceArticle.section}</h2><button class="secondary" onclick={()=>sourceDialog?.close()}>{t('close')}</button></header>
    <p class="muted">{sourceArticle.server||t('rulesOoc')}{#if sourceEdition&&sourceArticle.source==='https://forum.majestic-rp.ru/'} · {t('rulesSnapshot')} {sourceEdition}{/if}</p>
    <p>{sourceArticle.text}</p>
    {#if sourceArticle.source==='https://forum.majestic-rp.ru/'}<p class="muted">{t('aiArchiveOrigin')}</p>{/if}
    <button class="text-button" onclick={()=>sourceArticle&&openSource(sourceArticle.source)}>{t(sourceArticle.source==='https://forum.majestic-rp.ru/'?'aiForumHome':'aiOriginalSource')}</button></article>{/if}
</dialog>
<dialog class="dialog glass" bind:this={deleteDialog}>
  <h2>{t('aiDeleteModel')}?</h2><p>{model} · {t('aiDeleteModelConfirm')}</p>
  <div class="dialog-actions"><button class="secondary" disabled={busy} onclick={()=>deleteDialog?.close()}>{t('cancel')}</button><button class="danger" disabled={busy} onclick={()=>command('delete_model')}>{t('aiDeleteModel')}</button></div>
</dialog>

<style>
  /* Keep the question composer anchored when the native setup and quota arrive.
     The model controls can scroll if extra diagnostics or long translations are shown. */
  .ai-setup-card{height:34rem;display:flex;flex-direction:column;min-width:0}
  .ai-setup-card>h2{flex:none}
  .ai-setup-body{min-width:0;min-height:0;flex:1;overflow-y:auto;overflow-x:hidden;scrollbar-width:thin;scrollbar-gutter:stable;padding:0 4px 4px 1px;overflow-wrap:anywhere}
  .ai-setup-body :global(select){max-width:100%;min-width:0}
  .ai-setup-body :global(button){max-width:100%;white-space:normal}
  .voice-suggestion p{overflow-wrap:anywhere}
  .ai-setup-placeholder{display:grid;gap:12px;margin-top:16px}
  .ai-skeleton,.ai-skeleton-buttons span{display:block;background:var(--surface-raised);border:1px solid var(--line);height:1.35rem;border-radius:8px;width:72%}
  .ai-skeleton.short{width:36%}
  .ai-skeleton.field{height:2.55rem;width:100%}
  .ai-skeleton-buttons{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:8px}
  .ai-skeleton-buttons span{height:2.4rem;width:100%}
  @media(max-width:765px){.ai-setup-card{height:32rem}.ai-quota-card{height:25rem}}
</style>
