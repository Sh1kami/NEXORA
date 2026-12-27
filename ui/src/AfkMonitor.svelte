<script lang="ts">
  import {onMount} from 'svelte';
  import {listen} from '@tauri-apps/api/event';
  import {Radio} from 'lucide-svelte';
  import {api,type Workspace} from './api';
  import {afkText,validTarget,type Spawn,type AfkStatus} from './afk-monitor';
  import type {Locale} from './i18n';
  let {w,locale}:{w:Workspace;locale:Locale}=$props();
  const t=(key:Parameters<typeof afkText>[1])=>afkText(locale,key);
  let status=$state<AfkStatus|null>(null),busy=$state(false),failed=$state(false);
  let id=$state(''),name=$state(''),spawn=$state<Spawn>('last_exit');
  let request=0,disposed=false;
  async function refresh(){
    if(busy||disposed)return;
    const ticket=++request;
    try{const value=await api.afkMonitor<AfkStatus>('status');if(ticket!==request||disposed)return;if(!status||value.enabled||status.enabled)spawn=value.spawn;status=value;failed=false;}
    catch{if(ticket===request&&!disposed){failed=true;}}
  }
  async function action(kind:'enable'|'disable'|'clear'){
    if(busy||disposed||(kind!=='disable'&&(!status||failed)))return;
    busy=true;const ticket=++request;failed=false;
    try{const value=await api.afkMonitor<AfkStatus>(kind,kind==='enable'?{server:w.server,id:id.trim(),name:name.trim(),spawn}:{});if(ticket===request&&!disposed){status=value;spawn=value.spawn;}}
    catch{if(ticket===request&&!disposed){failed=true;}}
    finally{busy=false;}
  }
  onMount(()=>{
    id=w.staticIdentity?.state==='locked'||w.staticIdentity?.state==='pending'?w.staticIdentity.id??'':'';
    name=id?'':w.nickname??'';
    void refresh();
    const listener=listen('nexora-afk-changed',()=>void refresh());
    const interval=setInterval(()=>void refresh(),8000);
    return()=>{disposed=true;request++;clearInterval(interval);void listener.then(stop=>stop()).catch(()=>{});};
  });
</script>
<section class="glass card settings-card afk-monitor" aria-label={t('title')}>
  <h2><Radio size={19}/>{t('title')}</h2>
  <p class="muted">{t('hint')}</p>
  <p class="muted">{t('privacy')}</p>
  {#if failed}<p class="notice error" role="alert">{t('unavailable')}</p><button class="secondary" onclick={()=>void refresh()}>{t('retry')}</button>
  {/if}
  {#if status&&!failed}
    <p class="notice" role="status">{status.enabled?t(status.observation):status.observation==='waiting'?t('off'):t(status.observation)}</p>
    {#if status.enabled}
      <p class="muted">{t('armedTarget')} · {t(status.spawn)}</p>
    {:else}
      {#if ['timeout','disconnected_unknown','sanction','identity_mismatch'].includes(status.observation)}<p class="muted">{t('stopped')}</p>{/if}
      <fieldset disabled={busy}>
        <label for="afk-id">{t('id')}</label><input id="afk-id" inputmode="numeric" maxlength="12" bind:value={id} autocomplete="off"/>
        <label for="afk-name">{t('name')}</label><input id="afk-name" maxlength="64" bind:value={name} autocomplete="off"/>
        <p class="muted">{t('identityHint')}</p>
        <label for="afk-spawn">{t('spawn')}</label><select id="afk-spawn" bind:value={spawn}><option value="last_exit">{t('last_exit')}</option><option value="family">{t('family')}</option><option value="faction">{t('faction')}</option></select>
        {#if spawn!=='last_exit'}<p class="muted">{t('fallback')}</p>{/if}
      </fieldset>
    {/if}
    {#if status.enabled}<button class="secondary" disabled={busy} onclick={()=>void action('disable')}>{t('disable')}</button>
    {:else}<button class="primary" disabled={busy||!validTarget(id,name)} onclick={()=>void action('enable')}>{t('enable')}</button>{/if}
    <h3>{t('journal')}</h3>
    {#if status.journal.length===0}<p class="muted">{t('empty')}</p>{:else}
      <ul class="journal">{#each status.journal as entry}<li><time>{new Intl.DateTimeFormat(locale,{dateStyle:'short',timeStyle:'short'}).format(entry.at*1000)}</time><span>{t(entry.reason)}</span></li>{/each}</ul>
      <button class="secondary" disabled={status.enabled||busy} onclick={()=>void action('clear')}>{t('clear')}</button>
    {/if}
  {:else}
    {#if !failed}<p class="muted" role="status">…</p>{/if}
    <p class="muted">{t('unknownState')}</p>
    <button class="secondary" disabled={busy} onclick={()=>void action('disable')}>{t('disable')}</button>
  {/if}
</section>
<style>
  .afk-monitor{display:grid;gap:12px;min-width:0;overflow-wrap:anywhere}
  fieldset{border:0;margin:0;padding:0;min-width:0;display:grid;gap:8px}
  fieldset input,fieldset select{width:100%;min-width:0}
  .journal{display:grid;gap:8px;list-style:none;margin:0;padding:0}
  .journal li{display:flex;gap:8px;flex-wrap:wrap;border-bottom:1px solid var(--line);padding:8px 0}
  .journal time{font-size:0.85em;color:var(--muted)}
</style>
