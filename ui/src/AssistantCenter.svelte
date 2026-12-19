<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { api, message } from './api';
  import { tr, type Locale } from './i18n';
  import { uiText } from './ui-text';
  type Setup={ram:number;vram?:number;threads:number;running:boolean;cloud:boolean;recommended:string|null;saved:string|null;freeGiB:number|null;cpuOnly:boolean;lowGame:boolean;managedBackend:boolean;backends:Record<string,string>;models:{id:string;gb:number;min:number;installed:boolean}[]};
  type Quota={limit:number;remaining:number;reserved:number;used?:number;cost:number;resetsAt:string;available?:boolean};
  type Answer={answer:string|null;sources:{id:number;title:string;section:string;source:string}[]};
  type ModelTest={ok:boolean;loadMs:number|null;contextMs:number|null;firstTokenMs:number|null;elapsedMs:number;tokensPerSecond:number|null};
  let {locale,game}: {locale:Locale;game:boolean}=$props();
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
  let busy=$state(false);
  let calibrating=$state(false);
  const attemptedCalibration=new Set<string>();
  let error=$state('');
  let progress=$state<{status:string;total?:number;completed?:number}|null>(null);
  let modelTest=$state<ModelTest|null>(null);
  let selected=$derived(setup?.models.find(entry=>entry.id===model));
  let gameAllowsAnswer=$derived(!game||(setup?.lowGame&&model==='qwen2.5:1.5b'));
  async function refresh(){
    setup=await api.assistant<Setup>('setup');
    if(!model)model=setup.saved??setup.recommended??'';
    if(setup.cloud){
      quotaFailed=false;
      quota=await api.assistant<Quota>('quota').catch(()=>{quotaFailed=true;return null});
    }
  }
  async function command(name:string, options:Record<string,boolean>={}){
    busy=true;error='';
    try{
      if(name==='ask'){
        answer=null;
        answer=await api.assistant<Answer>(name,{provider,consent,question,model});
      }else if(name==='model_test'){
        modelTest=null;
        modelTest=await api.assistant<ModelTest>(name,{model});
      }else if(name!=='refresh'){
        await api.assistant(name,{model,...options});
      }
      await refresh();
      if(model&&!game&&setup?.managedBackend&&!setup.cpuOnly&&setup.models.some(entry=>entry.id===model&&entry.installed)&&!setup.backends?.[model]&&!attemptedCalibration.has(model)){
        attemptedCalibration.add(model);
        calibrating=true;
        try{await api.assistant('calibrate',{model});await refresh();}finally{calibrating=false;}
      }
    }catch(cause){error=message(cause)}finally{busy=false;progress=null}
  }
  onMount(()=>{
    void command('refresh');
    const detach=listen<{status:string;total?:number;completed?:number}>('nexora-ai-download',event=>progress=event.payload);
    return ()=>{void detach.then(fn=>fn()).catch(()=>{})};
  });
  async function source(url:string){try{await api.legal('open',{url})}catch(cause){error=message(cause)}}
</script>
<header class="page-heading"><h1>NEXORA AI</h1><p>{t('legal')} · Majestic RP</p></header>
<div class="more-grid legal-grid">
  <section class="glass card" bind:this={localSection} tabindex="-1">
    <h2>{t('local')} · Ollama</h2>
    {#if setup}
      <p class="muted">RAM {setup.ram} GiB · VRAM {setup.vram??'—'} GiB · CPU {setup.threads}{#if setup.freeGiB!==null} · {t('freeDisk')} {setup.freeGiB} GiB{/if}</p>
      {#if !setup.running}<p class="muted">{t('runtimeSize')}</p><button class="secondary" disabled={busy||game} onclick={()=>command('install_runtime')}>{t('runtime')}</button>{/if}
      <label>Qwen2.5
        <select bind:value={model} disabled={busy} onchange={()=>{modelTest=null;void command('select_model')}}>
          {#each setup.models as item (item.id)}
            <option value={item.id} disabled={item.min>setup.ram}>{item.id} · ~{item.gb} GB{item.installed?' · '+t('installed'):''}{item.id===setup.recommended?' · '+t('recommended'):''}</option>
          {/each}
        </select>
      </label>
      <label class="check"><input type="checkbox" checked={setup.cpuOnly} disabled={busy} onchange={event=>command('load_options',{cpuOnly:event.currentTarget.checked})}/> {t('cpuOnly')}</label>
      <label class="check"><input type="checkbox" checked={setup.lowGame} disabled={busy} onchange={event=>command('load_options',{lowGame:event.currentTarget.checked})}/> {t('gameLow')}</label>
      {#if game&&!gameAllowsAnswer}<p class="muted">{t('pause')}</p>{/if}
      {#if setup.managedBackend&&!setup.cpuOnly&&setup.backends?.[model]}<p class="muted">{t('backendSelected')} · {setup.backends[model]}</p>{/if}
      {#if calibrating}<p role="status">{t('backendCalibrating')}</p><progress aria-label={t('backendCalibrating')}></progress>{/if}
      {#if model==='qwen2.5:1.5b'}<p class="muted">{t('extractiveModel')}</p>{/if}
      <div class="actions">
        <button class="secondary" disabled={busy} onclick={()=>command('refresh')}>{t('refresh')}</button>
        <button class="primary" disabled={busy||game||!setup.running||!selected||selected.installed||(setup.freeGiB!==null&&setup.freeGiB<selected.gb)} onclick={()=>command('pull')}>{t('download')}</button>
        <button class="secondary" disabled={busy||game||!selected?.installed} onclick={()=>command('model_test')}>{t('testModel')}</button>
        {#if setup.managedBackend}<button class="secondary" disabled={busy||game||setup.cpuOnly||!selected?.installed} onclick={()=>command('calibrate')}>{t('backendTest')}</button>{/if}
      </div>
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
        <p role="status">{uiText(locale,progress.status)}</p>
        {#if progress.total&&progress.completed!==undefined}<progress max={progress.total} value={progress.completed}></progress>{:else}<progress></progress>{/if}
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
<form class="glass card" onsubmit={event=>{event.preventDefault();void command('ask')}}>
  <div class="segment" role="group" aria-label="NEXORA AI">
    <button type="button" class:active={provider==='local'} disabled={busy} onclick={()=>{provider='local';consent=false}}>{t('local')}</button>
    <button type="button" class:active={provider==='cloud'} disabled={busy||quota?.available!==true} onclick={()=>provider='cloud'}>{t('cloud')}</button>
  </div>
  <label>{t('ask')}<textarea bind:value={question} minlength="3" maxlength="650" required></textarea></label>
  {#if provider==='cloud'}<label class="check"><input type="checkbox" bind:checked={consent}/> {t('consent')}</label>{/if}
  <button class="primary" disabled={busy||(provider==='local'?(!gameAllowsAnswer||!selected?.installed):(!consent||!quota||quota.available!==true||quota.remaining<quota.cost))}>{busy?t('loading'):t('ask')}</button>
</form>
{#if error}<p class="notice error" role="alert">{error}</p>{/if}
{#if answer}
  <section class="glass card legal-article" aria-live="polite"><p>{answer.answer??t('noEvidence')}</p>
    {#each answer.sources as item (item.id)}<button class="text-button" onclick={()=>source(item.source)}>{item.title} {item.section}</button>{/each}
  </section>
{/if}
