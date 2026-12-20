<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft, ArrowRight, ChevronDown, KeyRound, Server, ShieldCheck, UserRound } from 'lucide-svelte';
  import { api, message, servers, type Boot } from './api';
  import Logo from './Logo.svelte';
  import { tr, type Locale } from './i18n';
  let { boot, locale, onDone }: {boot:Boot;locale:Locale;onDone:()=>Promise<void>}=$props();
  const t=(key:string)=>tr(locale,key);
  let server=$state('');
  let nick=$state('');
  let code=$state('');
  let restore=$state(false);
  let busy=$state(false);
  let waitingGoogle=$state(false);
  let cancelling=$state(false);
  let loginRequest:string|null=null;
  let generation=0;
  let error=$state('');
  let nicknameInput=$state<HTMLInputElement>();
  let googleAvailable=$state(false);
  onMount(()=>{void api.googleDrive<{available:boolean}>('status').then(result=>googleAvailable=result.available).catch(()=>{});});
  async function connectGoogle(attempt:number){
    const google=await api.googleDrive<{connected:boolean}>('status');
    if(attempt!==generation)return false;
    if(!google.connected){
      waitingGoogle=true;loginRequest=crypto.randomUUID();
      await api.googleDrive('connect',loginRequest);
    }
    if(attempt!==generation)return false;
    waitingGoogle=false;loginRequest=null;return true;
  }
  async function cancelGoogle(offline=false){
    if(!waitingGoogle||cancelling||!loginRequest)return;
    const request=loginRequest;generation++;cancelling=true;error='';
    try{await api.googleDrive('cancel',request);await api.googleDrive('disconnect');}
    catch(cause){error=message(cause)}
    finally{waitingGoogle=false;loginRequest=null;busy=false;cancelling=false;}
    if(offline&&!error)await start(false);
  }
  async function restoreGoogle(){
    const attempt=++generation;error='';busy=true;
    try{if(!await connectGoogle(attempt))return;await api.googleDrive('restore');await onDone();}
    catch(cause){if(attempt===generation)error=message(cause)}finally{if(attempt===generation){busy=false;waitingGoogle=false;loginRequest=null;}}
  }
  async function start(cloud:boolean) {
    if (!server) { error=t('selectServer'); return; }
    if (nick.trim().length<3) {
      error=t('shortNick');
      nicknameInput?.focus();
      return;
    }
    const attempt=++generation;error='';busy=true;
    try {
      if(cloud){
        if(!await connectGoogle(attempt))return;
      }
      const result=await api.action<{cloud:boolean}>('onboard',{server,nickname:nick,enabled:cloud});
      await onDone();
      if(result.cloud) {
        void api.cloud('sync').then(()=>api.googleDrive('backup-linked')).catch(()=>{});
      }
    } catch (cause) {if(attempt===generation)error=message(cause)} finally {if(attempt===generation){busy=false;waitingGoogle=false;loginRequest=null;}}
  }
  async function restoreProfile(event:SubmitEvent) {
    event.preventDefault();
    const attempt=++generation;error='';busy=true;
    try {
      if(!await connectGoogle(attempt))return;
      await api.cloud('restore',{code});code='';await onDone();
    }
    catch(cause){if(attempt===generation)error=message(cause)} finally{if(attempt===generation){busy=false;waitingGoogle=false;loginRequest=null;}}
  }
</script>

<main class="welcome">
  <section class="welcome-shell" aria-labelledby="welcome-title">
    <header class="welcome-brand">
      <Logo />
      <div class="wordmark">NEXORA</div>
      <div class="tagline">Every step counts</div>
    </header>
    <div class="welcome-intro">
      <h1 id="welcome-title">{restore?t('restore'):t('welcome')}</h1>
      <p>{restore?t('restoreGoogleHint'):t('subtitle')}</p>
    </div>
    {#if restore}
      <form class="welcome-card glass" onsubmit={restoreProfile}>
        {#if googleAvailable}<button class="primary full" type="button" disabled={busy} onclick={restoreGoogle}>{busy?t('restoring'):t('google')}</button>{/if}
        <p class="muted">{t('restoreHint')}</p>
        <label for="recovery-code">{t('code')}</label>
        <div class="input-wrap"><KeyRound size={17}/><input id="recovery-code" type="password" autocomplete="off" bind:value={code} maxlength="32" required /></div>
        {#if error}<p class="notice error" role="alert">{error}</p>{/if}
        <button class="secondary full" type="submit" disabled={busy}>{busy?t('restoring'):t('file')} <ArrowRight size={17}/></button>
        <button class="text-button back" type="button" onclick={()=>{restore=false;error=''}}><ArrowLeft size={16}/> {t('back')}</button>
      </form>
    {:else}
      <form class="welcome-card glass" onsubmit={(event)=>{event.preventDefault();void start(true)}}>
        <label for="server-select">{t('server')}</label>
        <div class="input-wrap select-wrap"><Server size={17}/><select id="server-select" bind:value={server} required>
          <option value="" disabled>{t('selectServer')}</option>
          {#each servers as option}<option value={option}>Majestic RP · {option}</option>{/each}
        </select><ChevronDown size={16} class="chevron"/></div>
        <label for="nickname">{t('nickname')}</label>
        <div class="input-wrap"><UserRound size={17}/><input id="nickname" bind:this={nicknameInput} bind:value={nick}
          autocomplete="nickname" maxlength="32" placeholder={t('name')} required /></div>
        {#if error}<p class="notice error" role="alert">{error}</p>{/if}
        <button class="primary full" type="submit" disabled={busy||!googleAvailable}>{busy?t('setup'):t('startWithGoogle')}</button>
        <button class="text-button recovery-link" type="button" onclick={()=>{restore=true;error=''}} disabled={busy}>{t('restoreLink')}</button>
      </form>
    {/if}
    <footer class="welcome-footer">
      {#if waitingGoogle}<p role="status">{t('googleWaiting')}</p><button type="button" class="secondary" disabled={cancelling} onclick={()=>cancelGoogle()}>{t(cancelling?'googleCancelling':'cancel')}</button>{/if}
      <p><ShieldCheck size={16}/>{boot.cloudAvailable?t('storage'):t('onDevice')}</p>
      {#if !restore}<button class="text-button local-link" type="button" disabled={cancelling||(busy&&!waitingGoogle)} onclick={()=>waitingGoogle?cancelGoogle(true):start(false)}>{t('offline')}</button>{/if}
    </footer>
  </section>
</main>
