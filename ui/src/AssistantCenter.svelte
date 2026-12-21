<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { api, message } from './api';
  import { tr, type Locale } from './i18n';
  import VoiceInput from './VoiceInput.svelte';
  type Setup={ram:number;vram?:number;threads:number;running:boolean;cloud:boolean;cloudAuthenticated:boolean;recommended:string|null;saved:string|null;freeGiB:number|null;cpuOnly:boolean;lowGame:boolean;managedBackend:boolean;backends:Record<string,string>;models:{id:string;gb:number;min:number;installed:boolean;bytes?:number|null}[]};
  type Quota={limit:number;remaining:number;reserved:number;used?:number;cost:number;resetsAt:string;available?:boolean};
  type Answer={answer:string|null;reference?:boolean;definition?:boolean;exemption?:boolean;general?:boolean;guidance?:string|null;verdict?:'yes'|'no'|'uncertain'|null;missingReference?:string;evidenceQuote?:string|null;sources:{id:number;title:string;section:string;source:string}[]};
  type Turn={question:string;result:Answer};
  type ModelTest={ok:boolean;loadMs:number|null;contextMs:number|null;firstTokenMs:number|null;elapsedMs:number;tokensPerSecond:number|null};
  let {locale,game,compact=false,voiceOnOpen=false}: {locale:Locale;game:boolean;compact?:boolean;voiceOnOpen?:boolean}=$props();
  const t=(key:string)=>tr(locale,key);
  let setup=$state<Setup|null>(null);
  let quota=$state<Quota|null>(null);
  let quotaFailed=$state(false);
  let localSection=$state<HTMLElement>();
  let provider=$state('local');
  let consent=$state(false);
  let question=$state('');
  let model=$state('');
  let answer=$state<Answer|null>(null);
  let history=$state<Turn[]>([]);
  let autoVoice=$state(localStorage.getItem('nexora-auto-voice')==='1');
  let voiceAnswers=$state(localStorage.getItem('nexora-speak-answer')==='1');
  let voiceAvailable=$state<boolean|null>(null);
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
  let gameAllowsAnswer=$derived(!game||(setup?.lowGame&&model==='qwen2.5:1.5b'));
  let articleLookup=$derived(/^(?:(?:дк|ук|пк|гк|акш[сs]|ткш[сs])\s*\d+(?:\.\d+)*|\d+(?:\.\d+)*\s*(?:дк|ук|пк|гк|акш[сs]|ткш[сs]))(?:\s+что\s+это)?[.?]?$/i.test(question.trim()));
  let detentionLookup=$derived(/кафа|кафн|кефа|кафе|задерж|арест|посад|затрим|handcuff|detain|arrest|тұтқын|ұста/i.test(question));
  let offlineLookup=$derived(articleLookup||detentionLookup||/^(?:что такое|что означает|объясни|what is|define)\s+(?:нрп|нрд|мг|mg|nrp|nrd|nonrp|metagaming)[.?]?$/i.test(question.trim()));
  let canAsk=$derived(provider==='local'?!!(offlineLookup||gameAllowsAnswer&&selected?.installed):!!(setup?.cloudAuthenticated&&consent&&quota?.available&&quota.remaining>=quota.cost));
  async function loadHistory(next=provider){const previous=await api.assistant<Turn[]>('history',{provider:next});if(provider===next){history=previous;const last=previous.at(-1)?.result;answer=last?{...last,answer:readable(last.answer),guidance:readable(last.guidance)}:null;}}
  async function changeProvider(next:string){provider=next;consent=false;answer=null;history=[];try{await loadHistory(next);}catch(cause){error=message(cause);}}
  async function clearHistory(){try{history=await api.assistant<Turn[]>('clear_history',{provider});answer=null;question='';}catch(cause){error=message(cause);}}
  async function permitLightModel(){
    busy=true;error='';
    try{model='qwen2.5:1.5b';await api.assistant('select_model',{model});await api.assistant('load_options',{lowGame:true});await refresh();}
    catch(cause){error=message(cause)}finally{busy=false;}
  }
  function readable(value:string|null|undefined){
    const cleaned=value?.trim();return cleaned&&!['null','none','n/a'].includes(cleaned.toLowerCase())?cleaned:null;
  }
  async function checkVoice(){
    try{voiceAvailable=(await api.speech<{available:boolean}>('voice_status',{locale})).available;}
    catch{voiceAvailable=false;}
  }
  function speak(text:string){
    if(!voiceAnswers||voiceAvailable!==true)return;
    void api.speech('speak',{locale,text:Array.from(text).slice(0,3000).join('')}).catch(cause=>error=message(cause));
  }
  function voiceText(text:string){question=Array.from(text).slice(0,1500).join('');if(autoVoice&&canAsk&&!busy&&question.trim().length>=3)void command('ask');}
  async function refresh(){
    setup=await api.assistant<Setup>('setup');
    if(!model)model=setup.saved||setup.recommended||'';
    if(setup.cloud){
      quotaFailed=false;
      quota=await api.assistant<Quota>('quota').catch(()=>{quotaFailed=true;return null});
    }
  }
  async function command(name:string, options:Record<string,boolean>={}){
    if(voiceBusy)return;
    busy=true;error='';phase='';
    try{
      if(name==='ask'){
        answer=null;
        answer=await api.assistant<Answer>(name,{provider,consent,question,model});
        answer={...answer,answer:readable(answer.answer),guidance:readable(answer.guidance)};
        speak([answer.guidance,answer.answer].filter(Boolean).join('\n')||t('noEvidence'));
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
        await api.assistant(name,{model,confirmed:true});model='';deleteDialog?.close();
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
    void checkVoice();
    const detach=listen<DownloadProgress>('nexora-ai-download',event=>downloadProgress(event.payload));
    const detachCalibration=listen<Calibration>('nexora-ai-calibration',event=>{calibrating=true;calibration=event.payload;});
    const detachPhase=listen<string>('nexora-ai-phase',event=>phase=event.payload);
    return ()=>{void detach.then(fn=>fn()).catch(()=>{});void detachCalibration.then(fn=>fn()).catch(()=>{});void detachPhase.then(fn=>fn()).catch(()=>{});void api.speech('cancel_speak').catch(()=>{});};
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
  <section class="glass card" bind:this={localSection} tabindex="-1">
    <h2>{t('local')} · Ollama</h2>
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
      <label class="check"><input type="checkbox" checked={setup.lowGame} disabled={busy} onchange={event=>command('load_options',{lowGame:event.currentTarget.checked})}/> {t('gameLow')}</label>
      {#if game&&!gameAllowsAnswer}<p class="muted">{t('pause')}</p>{/if}
      {#if setup.managedBackend&&!setup.cpuOnly&&setup.backends?.[model]}<p class="muted">{t('backendSelected')} · {setup.backends[model]}</p>{/if}
      {#if calibrating}<div class="ai-download-progress" role="status"><p>{t('backendCalibrating')}</p>
        {#if calibration}<div class="between"><strong>{calibration.backend} · {t(calibration.trial?'backendTrial':'backendStarting')} {calibration.trial?`${calibration.trial}/3`:''}</strong><span>{Math.floor(100*calibration.completed/calibration.total)}%</span></div><progress max={calibration.total} value={calibration.completed}></progress>{:else}<progress></progress>{/if}
        <button class="secondary" disabled={cancelPending||!calibration} onclick={cancelCalibration}>{t(cancelPending?'backendCancelling':'cancel')}</button></div>{/if}
      {#if model==='qwen2.5:1.5b'}<p class="muted">{t('extractiveModel')}</p>{/if}
      <div class="actions">
        <button class="secondary" disabled={busy} onclick={()=>command('refresh')}>{t('refresh')}</button>
        <button class="primary" disabled={busy||game||!selected||selected.installed||(setup.freeGiB!==null&&setup.freeGiB<selected.gb)} onclick={()=>command('pull')}>{t(setup.running?'download':'aiDownloadAll')}</button>
        <button class="secondary" disabled={busy||game||!selected?.installed} onclick={()=>command('model_test')}>{t('testModel')}</button>
        <button class="secondary" disabled={busy||game||!selected?.installed} onclick={()=>deleteDialog?.showModal()}>{t('aiDeleteModel')}</button>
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
    {/if}
  </section>
  <section class="glass card">
    <h2>{t('quota')}</h2>
    {#if quota}
      <p>{t('quotaTotal')} · {quota.limit.toLocaleString(locale)}</p>
      {#if quota.used!==undefined}<p>{t('quotaUsed')} · {quota.used.toLocaleString(locale)}</p>{/if}
      <p>{t('quotaReserved')} · {quota.reserved.toLocaleString(locale)}</p>
      <p>{t('quotaRemaining')} · {quota.remaining.toLocaleString(locale)}</p>
      <progress aria-label={t('quota')} max={quota.limit} value={quota.limit-quota.remaining}></progress>
      <p>{new Intl.NumberFormat(locale,{style:'percent',maximumFractionDigits:1}).format((quota.limit-quota.remaining)/quota.limit)}</p>
      <p class="muted">{t('quotaReset')} · {new Date(quota.resetsAt).toLocaleString(locale,{dateStyle:'short',timeStyle:'short'})}</p>
      <p role="status">{t(quota.available!==true?'quotaUnavailable':quota.remaining<quota.cost?'quotaExhausted':'quotaReady')}</p>
    {:else}<p class="muted">{setup?.cloud&&!quotaFailed?t('loading'):t('quotaUnavailable')}</p>{/if}
    <p class="muted">{t('freeProject')}</p>
    <button class="secondary" onclick={()=>{localSection?.scrollIntoView({block:'start'});localSection?.focus({preventScroll:true})}}>{t('downloadAssistant')}</button>
  </section>
</div>
{/if}
<form class="glass card" onsubmit={event=>{event.preventDefault();void command('ask')}}>
  <div class="segment" role="group" aria-label="NEXORA AI">
    <button type="button" class:active={provider==='local'} disabled={busy||voiceBusy} onclick={()=>changeProvider('local')}>{t('local')}</button>
    <button type="button" class:active={provider==='cloud'} disabled={busy||voiceBusy||!setup?.cloudAuthenticated||quota?.available!==true} onclick={()=>changeProvider('cloud')}>{t('cloud')}</button>
  </div>
  {#if history.length}<details class="ai-conversation"><summary>{t('aiConversation')} · {history.length}</summary>
    {#each history as turn,index (index)}<div class="ai-turn"><strong>{turn.question}</strong><p>{readable(turn.result.answer)??readable(turn.result.guidance)??t('noEvidence')}</p></div>{/each}
    </details><button type="button" class="text-button" disabled={busy||voiceBusy} onclick={clearHistory}>{t('aiClearConversation')}</button>{/if}
  {#if setup?.cloud&&!setup.cloudAuthenticated}<p class="muted">{t('aiGoogleRequired')}</p>{/if}
  {#if setup&&provider==='local'&&!selected?.installed&&!offlineLookup}<p class="muted">{t('aiModelRequired')}</p>{/if}
  {#if provider==='local'&&game&&!gameAllowsAnswer&&!offlineLookup}<div class="notice"><p>{t('aiGamePaused')}</p>{#if setup?.models.some(item=>item.id==='qwen2.5:1.5b'&&item.installed)}<button type="button" class="secondary" disabled={busy} onclick={permitLightModel}>{t('aiPermitLight')}</button>{/if}</div>{/if}
  <label>{t('ask')}<textarea bind:value={question} placeholder={t('aiQuestionExample')} minlength="3" maxlength="1500" required></textarea></label>
  <VoiceInput {locale} {game} disabled={busy} autoStart={voiceOnOpen} onBusy={value=>voiceBusy=value} onText={voiceText}/>
  <label class="switch-row"><span>{t('voiceAutoSend')}</span><input type="checkbox" role="switch" bind:checked={autoVoice} onchange={()=>localStorage.setItem('nexora-auto-voice',autoVoice?'1':'0')}/></label>
  {#if voiceAvailable===true}
    <label class="switch-row"><span>{t('voiceSpeakAnswers')}</span><input type="checkbox" role="switch" bind:checked={voiceAnswers} onchange={()=>{localStorage.setItem('nexora-speak-answer',voiceAnswers?'1':'0');if(!voiceAnswers)void api.speech('cancel_speak').catch(()=>{});}}/></label>
  {:else if voiceAvailable===false}
    <p class="muted">{t('voiceUnavailable')}</p><div class="actions"><button type="button" class="secondary" onclick={()=>api.speech('voice_settings').catch(cause=>error=message(cause))}>{t('voiceInstallWindows')}</button><button type="button" class="text-button" onclick={checkVoice}>{t('refresh')}</button></div>
  {/if}
  {#if provider==='cloud'}<label class="switch-row ai-consent"><span>{t('consent')}</span><input type="checkbox" role="switch" bind:checked={consent}/></label>{/if}
  <button class="primary" disabled={busy||voiceBusy||!canAsk}>{busy?t('loading'):t('ask')}</button>
  {#if busy&&phase}<p class="muted" role="status">{t(phase)}</p>{/if}
</form>
{#if error}<p class="notice error" role="alert">{error}</p>{/if}
{#if answer}
  <section class="glass card legal-article" aria-label={t('aiAnswer')} aria-live="polite">
    {#if answer.verdict}<h2 class:positive={answer.verdict==='yes'} class:negative={answer.verdict==='no'}>{t(answer.verdict==='yes'?'aiVerdictYes':answer.verdict==='no'?'aiVerdictNo':'aiVerdictUncertain')}</h2>{/if}
    {#if answer.guidance}<h3>{t('aiPracticalGuidance')}</h3><p>{answer.guidance}</p>{/if}
    {#if answer.reference}<h2>{t('aiDirectArticle')}</h2>{/if}
    {#if answer.general}<p class="muted">{t('aiGeneralAnswer')}</p>{/if}
    {#if answer.answer}<p>{answer.answer}</p>{:else if !answer.guidance}<p>{t('noEvidence')}</p>{/if}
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
