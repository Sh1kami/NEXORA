<script lang="ts">
  import { getVersion } from '@tauri-apps/api/app';
  import { onMount } from 'svelte';
  import { CircleUserRound, Github, Globe2 } from 'lucide-svelte';
  import Logo from './Logo.svelte';
  import StaticIdentityEditor from './StaticIdentityEditor.svelte';
  import SyncBackupPanel from './SyncBackupPanel.svelte';
  import {syncBackupState} from './sync-backup-state';
  import IdentityCosmeticsEditor from './IdentityCosmeticsEditor.svelte';
  import OwnerAdminPanel from './OwnerAdminPanel.svelte';
  import { identityText, type StaticText } from './static-identity';
  import { api, message, type Workspace } from './api';
  import { languages, tr, type Locale } from './i18n';
  import { update, messages, type UpdateResult } from './update';
  import { sessionLabel, sessionReasonLabel, type CloudSession, type CloudSessionReason } from './cloud-session';
  import { uiText } from './ui-text';
  import {privacyText} from './privacy-review';
  let {page,w,locale,cloudSession,cloudSessionReason,saveLocale,refresh,openSettings,openPrivacy,privacyReady}:{page:string;w:Workspace;locale:Locale;cloudSession:CloudSession;cloudSessionReason?:CloudSessionReason|null;saveLocale:(next:Locale)=>Promise<void>;refresh:()=>Promise<void>;openSettings:()=>void;openPrivacy:()=>void;privacyReady:boolean}=$props();
  const t=(key:string)=>tr(locale,key);
  const ui=(label:string)=>uiText(locale,label);
  const idText=(key:StaticText)=>identityText(locale,key);
  let google=$state<{available:boolean;connected:boolean}|null>(null);
  let syncCloud=$state<unknown>(null);
  let syncBusy=$derived($syncBackupState.busy);
  let loginRequest=$state<string|null>(null);
  let nickname=$state('');
  let editing=$state(false);
  let confirming=$state(false);
  let profile=$state<{id:string;createdAt:number|null}|null>(null);
  let busy=$state(false);
  let toast=$state('');
  let error=$state('');
  let version=$state('');
  let details=$state<Awaited<ReturnType<typeof api.appDetails>>>();
  let updateResult=$state<UpdateResult>();
  onMount(()=>{
    void getVersion().then(value=>version=value).catch(()=>{});
    if(page==='about')void api.appDetails().then(value=>details=value).catch(cause=>error=message(cause));
    if(page==='profile'){
      void api.action<{id:string;createdAt:number|null}>('profile_summary').then(value=>profile=value).catch(cause=>error=message(cause));
      void api.googleDrive<{available:boolean;connected:boolean}>('status').then(value=>google=value).catch(()=>{});
      void api.cloud('status').then(value=>syncCloud=value).catch(()=>{});
    }
  });
  async function syncDone(){await Promise.allSettled([refresh(),api.cloud('status').then(value=>syncCloud=value),api.googleDrive<{available:boolean;connected:boolean}>('status').then(value=>google=value)]);}
  async function checkUpdate(){
    busy=true;error='';
    try{updateResult=await update('check')}catch(cause){error=message(cause)}finally{busy=false}
  }
  async function rename(){
    if(busy||syncBusy)return;
    busy=true; error='';toast='';
    try{
      await api.cloud('rename',{nickname});
      await refresh();
      editing=false;confirming=false;toast=t('saved');
    }catch(cause){error=message(cause)}finally{busy=false}
  }
  async function signIn(){
    if(busy||syncBusy)return;
    busy=true;error='';toast='';
    const request=crypto.randomUUID();loginRequest=request;
    try{
      await api.googleDrive('signin',request);
      if(loginRequest!==request)return;
      loginRequest=null;
      google=await api.googleDrive<{available:boolean;connected:boolean}>('status');
      const current=await api.cloud<{staged:boolean}>('status');
      if(!current.staged){
        const discovered=await api.cloud<{existing:boolean}>('google-profile-status');
        if(discovered.existing){error=idText('linkedLocal');await syncDone();return;}
      }
      await api.cloud('enable');await syncDone();toast=idText('googleLinked');
    }catch(cause){if(loginRequest===request||loginRequest===null){error=message(cause);await syncDone();}}
    finally{if(loginRequest===request||loginRequest===null){loginRequest=null;busy=false;}}
  }
  async function cancelSignIn(){
    const request=loginRequest;if(!request)return;loginRequest=null;
    try{await api.googleDrive('cancel',request)}catch(cause){error=message(cause)}finally{busy=false}
  }
</script>
<header class="page-heading"><h1>{t(page)}</h1></header>
{#if page==='about'}
  <section class="glass card">
    <div class="actions"><Logo size={42}/><h2>NEXORA {version}</h2></div>
    <p>Every step counts</p>
    <p>{t('appDescription')}</p>
    <p>{t('developer')} · <strong>Shikami</strong></p>
    {#if details}
      <p>Windows {details.architecture} · {t(details.installed?'installedType':'portableType')}</p>
      <p>Rust · Tauri 2 · Svelte 5 · SQLite</p>
      {#if details.revision}<p>{t('buildNumber')} · <code>{details.revision}</code></p>{/if}
      {#if details.builtAt}<p>{t('buildDate')} · {new Date(details.builtAt).toLocaleDateString(locale)}</p>{/if}
    {/if}
    <div class="actions">
      <button class="primary" onclick={()=>api.projectLink('website').catch(cause=>error=message(cause))}><Globe2 size={16}/> {t('officialWebsite')}</button>
      <button class="secondary" onclick={()=>api.projectLink('project').catch(cause=>error=message(cause))}><Github size={16}/> {t('projectStar')}</button>
      <button class="secondary" onclick={()=>api.projectLink('downloads').catch(cause=>error=message(cause))}>{t('appDownloads')}</button>
      <button class="secondary" onclick={()=>api.projectLink('developer').catch(cause=>error=message(cause))}>Shikami</button>
      <button class="secondary" onclick={()=>api.projectLink('changes').catch(cause=>error=message(cause))}>{t('appChanges')}</button>
      <button class="secondary" onclick={()=>api.projectLink('issues').catch(cause=>error=message(cause))}>{t('reportIssue')}</button>
      <button class="secondary" onclick={()=>api.projectLink('suggestion').catch(cause=>error=message(cause))}>{t('suggestFeature')}</button>
      <button class="secondary" disabled={busy} onclick={checkUpdate}>{t(busy?'loading':'checkUpdate')}</button>
    </div>
    <p class="muted">{t('feedbackPrivacy')}</p>
    {#if updateResult}<p role="status">{updateResult.message??messages[updateResult.status]} {updateResult.latest_version??''}</p>{/if}
  </section>
{:else}
  <section class="glass card">
    <div class="actions"><CircleUserRound size={36}/><h2>{w.nickname??w.server}</h2></div>
    <p>Majestic RP · {w.server} · {sessionLabel(locale,cloudSession)}</p>
    {#if profile}<p class="muted">ID <code>{profile.id}</code></p>{/if}
    {#if profile?.createdAt}<p>{t('created')} · {new Date(profile.createdAt*1000).toLocaleDateString(locale)}</p>{/if}
    {#if confirming}
      <p>{w.nickname} → <strong>{nickname.trim()}</strong></p>
      <div class="actions"><button class="primary" disabled={busy||syncBusy} onclick={rename}>{t('confirm')}</button>
        <button class="secondary" disabled={busy||syncBusy} onclick={()=>confirming=false}>{t('back')}</button></div>
    {:else if editing}
      <form class="field-line" onsubmit={event=>{event.preventDefault();confirming=true}}>
        <label>{t('nickname')}<input bind:value={nickname} minlength="3" maxlength="32" required/></label>
        <button class="primary" disabled={busy||syncBusy||nickname.trim()===w.nickname}>{t('continue')}</button>
        <button class="secondary" type="button" disabled={busy||syncBusy} onclick={()=>editing=false}>{t('close')}</button>
      </form>
    {:else}
      <button class="secondary" onclick={()=>{nickname=w.nickname??'';editing=true;toast=''}}>{t('changeNickname')}</button>
    {/if}
    <StaticIdentityEditor server={w.server} cloudActive={w.cloudActive} currentStatus={w.staticIdentity} {locale} onDone={refresh}/>
    <button class="text-button" onclick={openSettings}>{t('settings')}</button>
    {#if toast}<p role="status">{toast}</p>{/if}
  </section>
  <section class="glass card">
    <h2>Google · NEXORA</h2>
    <p class="muted">{cloudSession==='online'?idText('googleLinked'):sessionLabel(locale,cloudSession)}</p>
    {#if google?.connected&&cloudSession!=='online'}<p class="muted" role="status">{idText('googleGrantStored')}</p>{/if}
    {#if cloudSessionReason&&cloudSession!=='online'}<p class="muted" role="status">{sessionReasonLabel(locale,cloudSessionReason)}</p>{/if}
    {#if loginRequest}<p class="muted" role="status">{t('googleWaiting')}</p>{/if}
    {#if google?.available}<div class="actions">{#if cloudSession==='offline'||cloudSession==='unconfirmed'||(cloudSession==='signin'&&google?.connected)}<button class="secondary" disabled={busy||syncBusy} onclick={refresh}>{t('refresh')}</button>{/if}<button class={cloudSession==='online'?'secondary':'primary'} disabled={busy||syncBusy} onclick={signIn}>{cloudSession==='online'?idText('googleRetry'):idText('signIn')}</button>
      {#if loginRequest}<button class="secondary" onclick={cancelSignIn}>{t('cancel')}</button>{/if}</div>{/if}
    {#if w.cloudActive||syncCloud}<SyncBackupPanel {locale} cloud={syncCloud} {google} disabled={busy||cloudSession!=='online'} onDone={syncDone}/>{/if}
    <p class="muted">{idText('recoverHint')}</p>
  </section>
  <section class="glass card"><h2>{privacyText(locale,'title')}</h2><p class="muted">{privacyText(locale,'intro')}</p><button class="primary" disabled={!privacyReady||busy||syncBusy} onclick={openPrivacy}>{privacyText(locale,'title')}</button>{#if !privacyReady}<p class="muted">{privacyText(locale,'online')}</p>{/if}</section>
  <OwnerAdminPanel active={cloudSession==='online'&&google?.connected===true&&!busy} identityKey={profile?.id??''} {locale}/>
  <IdentityCosmeticsEditor nickname={w.nickname??w.server} {locale} active={cloudSession==='online'} identityKey={w.server}/>
  <section class="glass card">
    <div class="field-line"><label for="profile-language">{t('language')}</label>
      <select id="profile-language" value={locale} onchange={event=>saveLocale(event.currentTarget.value as Locale)}>
        {#each Object.entries(languages) as [code,name] (code)}<option value={code}>{name}</option>{/each}
      </select>
    </div>
  </section>
{/if}
{#if error}<p class="notice error" role="alert">{error}</p>{/if}
