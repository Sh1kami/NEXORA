<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { Mic, Square, X, RefreshCw } from 'lucide-svelte';
  import { api, message } from './api';
  import { tr, type Locale } from './i18n';
  import { MAX_RECORDING_SECONDS, recordVoice } from './voice-recording';
  let {locale,disabled,game,autoStart=false,onText,onBusy}:{locale:Locale;disabled:boolean;game:boolean;autoStart?:boolean;onText:(text:string,suggestion?:string|null)=>void;onBusy:(busy:boolean)=>void}=$props();
  const t=(key:string)=>tr(locale,key);
  let installed=$state<boolean|null>(null);
  let microphones=$state<MediaDeviceInfo[]>([]);
  let deviceId=$state('');
  let savedDeviceId=localStorage.getItem('nexora-microphone')??'';
  let devicesState=$state<'loading'|'ready'|'hidden'|'empty'|'error'>('loading');
  let enumeration=0;
  let phase=$state<'idle'|'install'|'opening'|'recording'|'recognizing'>('idle');
  let error=$state('');
  let progress=$state<{completed:number;total:number}|null>(null);
  let elapsed=$state(0);
  let disposed=false;
  let abort:AbortController|undefined;
  let recorder:Awaited<ReturnType<typeof recordVoice>>|undefined;
  let ticker:ReturnType<typeof setInterval>|undefined;
  function updatePhase(next:typeof phase){phase=next;onBusy(next!=='idle');}
  async function refreshMicrophones(){
    const request=++enumeration;
    devicesState='loading';
    try{
      if(!navigator.mediaDevices?.enumerateDevices)throw new Error('enumerateDevices unavailable');
      const inputs=(await navigator.mediaDevices.enumerateDevices()).filter(device=>device.kind==='audioinput');
      if(disposed||request!==enumeration)return;
      microphones=inputs.filter(device=>device.deviceId&&device.deviceId!=='default'&&device.deviceId!=='communications'&&device.label);
      devicesState=!inputs.length?'empty':inputs.some(device=>!device.label||!device.deviceId)?'hidden':'ready';
      deviceId=microphones.some(device=>device.deviceId===savedDeviceId)?savedDeviceId:'';
    }catch{
      if(!disposed&&request===enumeration){devicesState='error';microphones=[];deviceId='';}
    }
  }
  function rememberMicrophone(){savedDeviceId=deviceId;localStorage.setItem('nexora-microphone',deviceId);}
  async function refresh(){const status=await api.speech<{installed:boolean}>('status');installed=status.installed;}
  function cancel(){
    if(ticker)clearInterval(ticker);ticker=undefined;
    abort?.abort();recorder?.cancel();recorder=undefined;elapsed=0;updatePhase('idle');
  }
  async function install(){
    if(game||disabled||phase!=='idle')return false;
    updatePhase('install');error='';progress=null;
    try{await api.speech('install');await refresh();return installed===true;}
    catch(cause){if(!disposed)error=message(cause);return false;}finally{if(!disposed){progress=null;updatePhase('idle');}}
  }
  async function start(){
    if(disabled||phase!=='idle'||devicesState==='empty')return;
    error='';if(!installed){if(game){error=t('voiceInstallGame');return;}if(!await install()||disposed)return;}
    const request=new AbortController();abort=request;updatePhase('opening');
    try{
      const active=await recordVoice(request.signal,deviceId);
      if(disposed||request.signal.aborted){active.cancel();return;}
      recorder=active;elapsed=0;updatePhase('recording');
      void refreshMicrophones();
      ticker=setInterval(()=>{elapsed++;if(elapsed>=MAX_RECORDING_SECONDS)void stop();},1000);
    }catch(cause){if(!disposed&&!request.signal.aborted){error=cause instanceof DOMException&&cause.name==='NotAllowedError'?t('voicePermission'):message(cause);updatePhase('idle');}}
  }
  async function stop(){
    if(phase!=='recording'||!recorder)return;
    if(ticker)clearInterval(ticker);ticker=undefined;
    const active=recorder;recorder=undefined;updatePhase('recognizing');
    const request=abort;
    try{
      const wav=await active.stop();
      const result=await api.speech<{text:string;suggestion?:string|null}>('transcribe',{wav,locale});
      if(!disposed&&!request?.signal.aborted){updatePhase('idle');onText(result.text,result.suggestion);}
    }catch(cause){if(!disposed)error=message(cause)}finally{if(!disposed)updatePhase('idle');}
  }
  onMount(()=>{
    void refreshMicrophones();
    navigator.mediaDevices?.addEventListener?.('devicechange',refreshMicrophones);
    void refresh().then(async()=>{if(autoStart){while(disabled&&!disposed)await new Promise(resolve=>setTimeout(resolve,100));if(!disposed)await start();}}).catch(cause=>{error=message(cause)});
    const detach=listen<{completed:number;total:number}>('nexora-voice-download',event=>progress=event.payload);
    const trigger=listen('nexora-voice-start',()=>{if(phase==='recording')void stop();else void start();});
    return()=>{disposed=true;navigator.mediaDevices?.removeEventListener?.('devicechange',refreshMicrophones);cancel();void detach.then(stop=>stop()).catch(()=>{});void trigger.then(stop=>stop()).catch(()=>{});};
  });
</script>
<div class="voice-device-row" data-testid="voice-device-row">
  <label class="voice-device">{t('voiceMicrophone')}
    <select bind:value={deviceId} disabled={disabled||phase!=='idle'||devicesState==='loading'||devicesState==='empty'} onchange={rememberMicrophone}>
      <option value="">{t(devicesState==='loading'?'voiceDevicesLoading':devicesState==='empty'?'voiceDevicesEmpty':devicesState==='hidden'?'voiceDevicesHidden':devicesState==='error'?'voiceDevicesFailed':'voiceDefaultMicrophone')}</option>
      {#each microphones as mic (mic.deviceId)}<option value={mic.deviceId}>{mic.label}</option>{/each}
    </select>
  </label>
  <button type="button" class="icon-button voice-refresh" disabled={phase!=='idle'||devicesState==='loading'} aria-label={t('voiceRefreshDevices')} title={t('voiceRefreshDevices')} onclick={refreshMicrophones}><RefreshCw size={17}/></button>
</div>
<div class="voice-controls">
  {#if phase==='recording'}
    <span class="voice-recording" role="status"><span class="status-dot"></span>{t('voiceRecording')} · {elapsed}/{MAX_RECORDING_SECONDS} s</span>
    <button type="button" class="primary" onclick={stop}><Square size={15}/>{t('voiceStop')}</button>
    <button type="button" class="icon-button" aria-label={t('cancel')} onclick={cancel}><X size={17}/></button>
  {:else if phase==='opening'}
    <span class="muted" role="status">{t('voiceOpening')}</span><button type="button" class="secondary" onclick={cancel}>{t('cancel')}</button>
  {:else if phase==='recognizing'}
    <span role="status">{t('voiceRecognizing')}</span><progress aria-label={t('voiceRecognizing')}></progress>
  {:else if phase==='install'}
    <progress max={progress?.total} value={progress?.completed}></progress><span role="status">{t('voiceInstalling')}</span>
  {:else}
    <button type="button" class="secondary voice-mic" disabled={disabled||devicesState==='empty'} onclick={start}><Mic size={18}/>{t('voiceStart')}</button>
  {/if}
</div>
{#if error}<p class="notice error" role="alert">{error}</p>{/if}

<style>
  .voice-device-row{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:8px;align-items:end;min-width:0}
  .voice-device-row .voice-device{display:grid;gap:8px;min-width:0;margin:0}
  .voice-device select{width:100%;max-width:100%;min-width:0}
  .voice-refresh{margin:0 0 12px;min-height:38px;align-self:end}
</style>
