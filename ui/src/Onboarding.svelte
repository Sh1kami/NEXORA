<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft, ArrowRight, ChevronDown, KeyRound, Server, ShieldCheck, UserRound } from 'lucide-svelte';
  import { api, message, servers, type Boot } from './api';
  import Logo from './Logo.svelte';
  import { tr, type Locale } from './i18n';
  import { identityText, normalizeStatic, type StaticText } from './static-identity';
  import {parseRestoreSyncReason,type CloudSessionReason} from './cloud-session';
  let { boot, locale, onDone }: {boot:Boot;locale:Locale;onDone:(reason?:CloudSessionReason|null)=>Promise<void>}=$props();
  const t=(key:string)=>tr(locale,key);
  const u=(key:StaticText)=>identityText(locale,key);
  let step=$state<'choose'|'details'|'review'|'existing'|'unknown'|'file'|'recover-key'>('choose');
  let cloudMode=$state(false);
  let backupFailed=$state(false);
  let server=$state('');let nick=$state('');let staticId=$state('');let code=$state('');
  let draft=$state<{server:string;nickname:string;staticId:string;cloud:boolean}|null>(null);
  let busy=$state(false);let waitingGoogle=$state(false);let cancelling=$state(false);
  let loginRequest:string|null=null;let generation=0;let error=$state('');
  let nicknameInput=$state<HTMLInputElement>();let googleAvailable=$state(false);
  onMount(()=>{void api.googleDrive<{available:boolean}>('status').then(result=>googleAvailable=result.available).catch(()=>{});});
  async function connectGoogle(attempt:number,force=false){
    const google=await api.googleDrive<{connected:boolean}>('status');
    if(attempt!==generation)return false;
    if(force||!google.connected){waitingGoogle=true;loginRequest=crypto.randomUUID();await api.googleDrive('signin',loginRequest);}
    if(attempt!==generation)return false;
    waitingGoogle=false;loginRequest=null;return true;
  }
  async function cancelGoogle(){
    if(!waitingGoogle||cancelling||!loginRequest)return;
    const request=loginRequest;generation++;cancelling=true;error='';
    try{await api.googleDrive('cancel',request);}catch(cause){error=message(cause)}
    finally{waitingGoogle=false;loginRequest=null;busy=false;cancelling=false;}
  }
  async function signIn(force=false){
    const attempt=++generation;error='';busy=true;
    try{
      if(!await connectGoogle(attempt,force))return;
      cloudMode=true;
      try{
        const result=await api.cloud<{existing:boolean}>('google-profile-status');
        if(attempt===generation){backupFailed=false;step=result.existing?'existing':'details';}
      }catch{if(attempt===generation)step='unknown';} // Older/unavailable server: do not assume new profile.
    }catch(cause){if(attempt===generation)error=message(cause)}finally{if(attempt===generation){busy=false;waitingGoogle=false;loginRequest=null;}}
  }
  function chooseLocal(){cloudMode=false;draft=null;error='';step='details';}
  function review(event:SubmitEvent){
    event.preventDefault();error='';
    if(!server){error=t('selectServer');return;}
    if(nick.trim().length<3){error=t('shortNick');nicknameInput?.focus();return;}
    const id=normalizeStatic(staticId);
    if(!id){error=u('invalid');return;}
    draft={server,nickname:nick.trim(),staticId:id,cloud:cloudMode};step='review';
  }
  async function createProfile(){
    if(!draft)return;
    const selected={...draft};const attempt=++generation;error='';busy=true;
    try{
      if(selected.cloud&&!await connectGoogle(attempt))return;
      await api.action<{cloud:boolean}>('onboard',{server:selected.server,nickname:selected.nickname,staticId:selected.staticId,staticConfirmed:true,enabled:selected.cloud});
      await onDone();
    }catch(cause){if(attempt===generation)error=message(cause)}finally{if(attempt===generation){busy=false;waitingGoogle=false;loginRequest=null;}}
  }
  async function restoreGoogle(){
    const attempt=++generation;error='';busy=true;backupFailed=false;
    try{if(!await connectGoogle(attempt))return;const receipt=await api.googleDrive('restore');await onDone(parseRestoreSyncReason(receipt));}
    catch(cause){if(attempt===generation){error=message(cause);backupFailed=true;}}finally{if(attempt===generation){busy=false;waitingGoogle=false;loginRequest=null;}}
  }
  async function recoverWithNewKey(){
    if(step!=='recover-key'||!backupFailed||busy)return;
    const attempt=++generation;error='';busy=true;
    try{if(!await connectGoogle(attempt))return;const receipt=await api.googleDrive('recover-identity',undefined,true);await onDone(parseRestoreSyncReason(receipt));}
    catch(cause){if(attempt===generation)error=message(cause)}finally{if(attempt===generation){busy=false;waitingGoogle=false;loginRequest=null;}}
  }
  async function restoreProfile(event:SubmitEvent){
    event.preventDefault();const attempt=++generation;error='';busy=true;
    try{if(!await connectGoogle(attempt))return;await api.cloud('restore',{code});code='';await onDone();}
    catch(cause){if(attempt===generation)error=message(cause)}finally{if(attempt===generation){busy=false;waitingGoogle=false;loginRequest=null;}}
  }
  function back(){error='';draft=null;step='choose';}
</script>

<main class="welcome">
  <section class="welcome-shell" aria-labelledby="welcome-title">
    <header class="welcome-brand"><Logo/><div class="wordmark">NEXORA</div><div class="tagline">Every step counts</div></header>
    <div class="welcome-intro">
      <h1 id="welcome-title">{step==='existing'?u('existing'):step==='recover-key'?u('recoverKey'):step==='file'?t('restore'):step==='review'?u('review'):step==='details'?u('create'):t('welcome')}</h1>
      <p>{step==='choose'?u('signInHint'):step==='existing'?u('recoverHint'):step==='recover-key'?u('recoverKeyHint'):step==='review'?u('hint'):step==='unknown'?u('unknown'):step==='file'?t('restoreHint'):t('subtitle')}</p>
    </div>
    {#if step==='choose'}
      <section class="welcome-card glass">
        <button class="primary full" disabled={busy||!googleAvailable||!boot.cloudAvailable} onclick={()=>signIn()}>{busy?t('loading'):u('signIn')} <ArrowRight size={17}/></button>
        <button class="secondary full" disabled={busy} onclick={chooseLocal}>{u('localCreate')}</button>
        <button class="text-button recovery-link" disabled={busy} onclick={()=>{step='file';error=''}}>{t('restoreLink')}</button>
      </section>
    {:else if step==='unknown'}
      <section class="welcome-card glass">
        <button class="primary full" disabled={busy} onclick={()=>{cloudMode=true;step='details'}}>{u('create')}</button>
        <button class="secondary full" disabled={busy} onclick={()=>step='existing'}>{t('restore')}</button>
        <button class="text-button" disabled={busy} onclick={()=>signIn(true)}>{u('googleRetry')}</button>
        <button class="text-button back" disabled={busy} onclick={back}><ArrowLeft size={16}/> {t('back')}</button>
      </section>
    {:else if step==='existing'}
      <section class="welcome-card glass">
        <button class="primary full" disabled={busy} onclick={restoreGoogle}>{busy?t('restoring'):t('restore')} <ArrowRight size={17}/></button>
        {#if backupFailed}<button class="secondary full" disabled={busy} onclick={()=>{step='recover-key';error=''}}>{u('recoverKey')}</button>{/if}
        <button class="text-button recovery-link" disabled={busy} onclick={()=>step='file'}>{t('file')}</button>
        <button class="text-button" disabled={busy} onclick={()=>signIn(true)}>{u('googleRetry')}</button>
        <button class="text-button back" disabled={busy} onclick={back}><ArrowLeft size={16}/> {t('back')}</button>
      </section>
    {:else if step==='recover-key'}
      <section class="welcome-card glass">
        <button class="primary full" disabled={busy} onclick={recoverWithNewKey}>{busy?t('restoring'):u('recoverKeyConfirm')} <ArrowRight size={17}/></button>
        <button class="secondary full" disabled={busy} onclick={()=>{step='existing';error=''}}>{t('cancel')}</button>
      </section>
    {:else if step==='file'}
      <form class="welcome-card glass" onsubmit={restoreProfile}>
        <p class="muted">{t('restoreHint')}</p><label for="recovery-code">{t('code')}</label>
        <div class="input-wrap"><KeyRound size={17}/><input id="recovery-code" type="password" autocomplete="off" bind:value={code} maxlength="32" required/></div>
        <button class="secondary full" type="submit" disabled={busy}>{busy?t('restoring'):t('file')} <ArrowRight size={17}/></button>
        <button class="text-button back" type="button" disabled={busy} onclick={back}><ArrowLeft size={16}/> {t('back')}</button>
      </form>
    {:else if step==='details'}
      <form class="welcome-card glass" onsubmit={review}>
        {#if cloudMode}<p class="muted">{u('googleLinked')}</p>{/if}
        <label for="server-select">{t('server')}</label>
        <div class="input-wrap select-wrap"><Server size={17}/><select id="server-select" bind:value={server} required>
          <option value="" disabled>{t('selectServer')}</option>{#each servers as option}<option value={option}>Majestic RP · {option}</option>{/each}
        </select><ChevronDown size={16} class="chevron"/></div>
        <label for="nickname">{t('nickname')}</label><div class="input-wrap"><UserRound size={17}/><input id="nickname" bind:this={nicknameInput} bind:value={nick} autocomplete="nickname" maxlength="32" placeholder={t('name')} required/></div>
        <label for="static-id">{u('static')}</label><div class="input-wrap"><KeyRound size={17}/><input id="static-id" inputmode="numeric" maxlength="12" bind:value={staticId} placeholder="12345" required/></div>
        <p class="muted">{u('hint')}</p>
        <button class="primary full" type="submit" disabled={busy}>{t('continue')} <ArrowRight size={17}/></button>
        <button class="text-button back" type="button" disabled={busy} onclick={back}><ArrowLeft size={16}/> {t('back')}</button>
      </form>
    {:else if step==='review'&&draft}
      <section class="welcome-card glass" aria-label={u('review')}>
        <p>{t('server')} · <strong>Majestic RP · {draft.server}</strong></p>
        <p>{t('nickname')} · <strong>{draft.nickname}</strong></p>
        <p class="static-review">{u('static')} · <strong>#{draft.staticId}</strong></p>
        <p class="muted">{u('verification')}</p>
        <button class="primary full" disabled={busy} onclick={createProfile}>{busy?t('setup'):u('confirmIdentity')} <ArrowRight size={17}/></button>
        <button class="text-button back" disabled={busy} onclick={()=>{step='details';draft=null;error=''}}><ArrowLeft size={16}/> {t('back')}</button>
      </section>
    {/if}
    {#if error}<p class="notice error" role="alert">{error}</p>{/if}
    <footer class="welcome-footer">
      {#if waitingGoogle}<p role="status">{t('googleWaiting')}</p><button type="button" class="secondary" disabled={cancelling} onclick={cancelGoogle}>{t(cancelling?'googleCancelling':'cancel')}</button>{/if}
      <p><ShieldCheck size={16}/>{boot.cloudAvailable?t('storage'):t('onDevice')}</p>
    </footer>
  </section>
</main>
<style>.static-review strong{font-size:1.35rem}.welcome-card p{margin:.2rem 0}.welcome-card .muted{line-height:1.4}</style>
