<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { Download, Mic, Square, X } from 'lucide-svelte';
  import { api, message } from './api';
  import { tr, type Locale } from './i18n';
  import { MAX_RECORDING_SECONDS, recordVoice } from './voice-recording';
  let {locale,disabled,game,onText,onBusy}:{locale:Locale;disabled:boolean;game:boolean;onText:(text:string)=>void;onBusy:(busy:boolean)=>void}=$props();
  const t=(key:string)=>tr(locale,key);
  let installed=$state<boolean|null>(null);
  let offer=$state(false);
  let phase=$state<'idle'|'install'|'opening'|'recording'|'recognizing'>('idle');
  let error=$state('');
  let progress=$state<{completed:number;total:number}|null>(null);
  let elapsed=$state(0);
  let disposed=false;
  let abort:AbortController|undefined;
  let recorder:Awaited<ReturnType<typeof recordVoice>>|undefined;
  let ticker:ReturnType<typeof setInterval>|undefined;
  function updatePhase(next:typeof phase){phase=next;onBusy(next!=='idle');}
  async function refresh(){const status=await api.speech<{installed:boolean}>('status');installed=status.installed;}
  function cancel(){
    if(ticker)clearInterval(ticker);ticker=undefined;
    abort?.abort();recorder?.cancel();recorder=undefined;elapsed=0;updatePhase('idle');
  }
  async function install(){
    if(game||disabled||phase!=='idle')return;
    updatePhase('install');error='';progress=null;
    try{await api.speech('install');await refresh();if(!disposed)offer=false;}
    catch(cause){if(!disposed)error=message(cause)}finally{if(!disposed){progress=null;updatePhase('idle');}}
  }
  async function start(){
    if(disabled||phase!=='idle')return;
    error='';if(!installed){offer=true;return;}
    const request=new AbortController();abort=request;updatePhase('opening');
    try{
      const active=await recordVoice(request.signal);
      if(disposed||request.signal.aborted){active.cancel();return;}
      recorder=active;elapsed=0;updatePhase('recording');
      ticker=setInterval(()=>{elapsed++;if(elapsed>=MAX_RECORDING_SECONDS)void stop();},1000);
    }catch(cause){if(!disposed&&!request.signal.aborted){error=cause instanceof DOMException&&cause.name==='NotAllowedError'?t('voicePermission'):message(cause);updatePhase('idle');}}
  }
  async function stop(){
    if(phase!=='recording'||!recorder)return;
    if(ticker)clearInterval(ticker);ticker=undefined;
    const active=recorder;recorder=undefined;updatePhase('recognizing');
    try{
      const wav=await active.stop();
      const result=await api.speech<{text:string}>('transcribe',{wav});
      if(!disposed)onText(result.text);
    }catch(cause){if(!disposed)error=message(cause)}finally{if(!disposed)updatePhase('idle');}
  }
  onMount(()=>{
    void refresh().catch(cause=>{error=message(cause)});
    const detach=listen<{completed:number;total:number}>('nexora-voice-download',event=>progress=event.payload);
    return()=>{disposed=true;cancel();void detach.then(stop=>stop()).catch(()=>{});};
  });
</script>
<div class="voice-controls">
  {#if phase==='recording'}
    <span class="voice-recording" role="status"><span class="status-dot"></span>{t('voiceRecording')} · {elapsed}/{MAX_RECORDING_SECONDS} s</span>
    <button type="button" class="primary" onclick={stop}><Square size={15}/>{t('voiceStop')}</button>
    <button type="button" class="icon-button" aria-label={t('cancel')} onclick={cancel}><X size={17}/></button>
  {:else if phase==='opening'}
    <span class="muted" role="status">{t('voiceOpening')}</span><button type="button" class="secondary" onclick={cancel}>{t('cancel')}</button>
  {:else if phase==='recognizing'}
    <span role="status">{t('voiceRecognizing')}</span><progress aria-label={t('voiceRecognizing')}></progress>
  {:else}
    <button type="button" class="secondary voice-mic" disabled={disabled||phase==='install'} onclick={start}><Mic size={18}/>{t('voiceStart')}</button>
  {/if}
</div>
{#if offer}
  <div class="voice-install glass">
    <p>{t('voiceLocal')}</p>
    {#if phase==='install'}<progress max={progress?.total} value={progress?.completed}></progress><span role="status">{t('voiceInstalling')}</span>
    {:else}<button type="button" class="secondary" disabled={disabled||game} onclick={install}><Download size={16}/>{t('voiceInstall')}</button><button type="button" class="text-button" onclick={()=>offer=false}>{t('cancel')}</button>{#if game}<p class="muted">{t('voiceInstallGame')}</p>{/if}{/if}
  </div>
{/if}
{#if error}<p class="notice error" role="alert">{error}</p>{/if}
