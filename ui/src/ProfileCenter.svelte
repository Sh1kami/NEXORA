<script lang="ts">
  import { getVersion } from '@tauri-apps/api/app';
  import { onMount } from 'svelte';
  import { CircleUserRound, Github } from 'lucide-svelte';
  import Logo from './Logo.svelte';
  import { api, message, type Workspace } from './api';
  import { languages, tr, type Locale } from './i18n';
  import { update, messages, type UpdateResult } from './update';
  import { uiText } from './ui-text';
  let {page,w,locale,saveLocale,refresh,openSettings}:{page:string;w:Workspace;locale:Locale;saveLocale:(next:Locale)=>Promise<void>;refresh:()=>Promise<void>;openSettings:()=>void}=$props();
  const t=(key:string)=>tr(locale,key);
  const ui=(label:string)=>uiText(locale,label);
  let staticId=$state('');
  let staticReady=$state(false);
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
      if(w.cloudActive)void api.cloud<string|null>('public-static').then(value=>{staticId=value??'';staticReady=true;}).catch(cause=>error=message(cause));
    }
  });
  async function checkUpdate(){
    busy=true;error='';
    try{updateResult=await update('check')}catch(cause){error=message(cause)}finally{busy=false}
  }
  async function rename(){
    busy=true; error='';toast='';
    try{
      await api.cloud('rename',{nickname});
      await refresh();
      editing=false;confirming=false;toast=t('saved');
    }catch(cause){error=message(cause)}finally{busy=false}
  }
  async function saveStatic(){
    busy=true;error='';toast='';
    try{await api.cloud('public-static',{staticId:staticId.trim()||null});await refresh();toast=t('saved');}
    catch(cause){error=message(cause)}finally{busy=false;}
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
      <button class="secondary" onclick={()=>api.projectLink('project').catch(cause=>error=message(cause))}><Github size={16}/> GitHub</button>
      <button class="secondary" onclick={()=>api.projectLink('developer').catch(cause=>error=message(cause))}>Shikami</button>
      <button class="secondary" onclick={()=>api.projectLink('changes').catch(cause=>error=message(cause))}>{t('appChanges')}</button>
      <button class="secondary" onclick={()=>api.projectLink('issues').catch(cause=>error=message(cause))}>{t('reportIssue')}</button>
      <button class="secondary" onclick={()=>api.projectLink('suggestion').catch(cause=>error=message(cause))}>{t('suggestFeature')}</button>
      <button class="secondary" disabled={busy} onclick={checkUpdate}>{t(busy?'loading':'checkUpdate')}</button>
    </div>
    {#if updateResult}<p role="status">{updateResult.message??messages[updateResult.status]} {updateResult.latest_version??''}</p>{/if}
  </section>
{:else}
  <section class="glass card">
    <div class="actions"><CircleUserRound size={36}/><h2>{w.nickname??w.server}</h2></div>
    <p>Majestic RP · {w.server} · {t(w.cloudActive?'cloud':'local')}</p>
    {#if profile}<p class="muted">ID <code>{profile.id}</code></p>{/if}
    {#if profile?.createdAt}<p>{t('created')} · {new Date(profile.createdAt*1000).toLocaleDateString(locale)}</p>{/if}
    {#if confirming}
      <p>{w.nickname} → <strong>{nickname.trim()}</strong></p>
      <div class="actions"><button class="primary" disabled={busy} onclick={rename}>{t('confirm')}</button>
        <button class="secondary" disabled={busy} onclick={()=>confirming=false}>{t('back')}</button></div>
    {:else if editing}
      <form class="field-line" onsubmit={event=>{event.preventDefault();confirming=true}}>
        <label>{t('nickname')}<input bind:value={nickname} minlength="3" maxlength="32" required/></label>
        <button class="primary" disabled={busy||nickname.trim()===w.nickname}>{t('continue')}</button>
        <button class="secondary" type="button" disabled={busy} onclick={()=>editing=false}>{t('close')}</button>
      </form>
    {:else}
      <button class="secondary" onclick={()=>{nickname=w.nickname??'';editing=true;toast=''}}>{t('changeNickname')}</button>
    {/if}
    {#if w.cloudActive&&staticReady}
      <form class="field-line" onsubmit={(event)=>{event.preventDefault();void saveStatic()}}>
        <label>{ui('Публичный статик ·')} {w.server}<input inputmode="numeric" pattern={'[0-9]{1,12}'} maxlength="12" placeholder={ui('Например, 12345')} bind:value={staticId}/></label>
        <button class="secondary" disabled={busy}>{ui('Сохранить статик')}</button>
      </form>
      <p class="muted">{ui('Статик будет виден рядом с ником. Чтобы скрыть его, очистите поле и сохраните.')}</p>
    {/if}
    <button class="text-button" onclick={openSettings}>{t('settings')}</button>
    {#if toast}<p role="status">{toast}</p>{/if}
  </section>
  <section class="glass card">
    <div class="field-line"><label for="profile-language">{t('language')}</label>
      <select id="profile-language" value={locale} onchange={event=>saveLocale(event.currentTarget.value as Locale)}>
        {#each Object.entries(languages) as [code,name] (code)}<option value={code}>{name}</option>{/each}
      </select>
    </div>
  </section>
{/if}
{#if error}<p class="notice error" role="alert">{error}</p>{/if}
