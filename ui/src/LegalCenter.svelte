<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { BookOpen, ExternalLink, RefreshCw, Search, Star, Upload } from 'lucide-svelte';
  import { api, message } from './api';
  import { tr, type Locale } from './i18n';
  type Source={title:string;source:string};
  type Rule=Source&{id:number;section:string;text:string;favorite:boolean};
  type Revision={title:string;text:string;saved:number};
  let {locale, server}: {locale:Locale;server:string}=$props();
  const t=(key:string)=>tr(locale,key);
  let sources=$state<Source[]>([]);
  let matches=$state<Rule[]>([]);
  let history=$state<string[]>([]);
  let revisions=$state<Revision[]>([]);
  let selected=$state<Rule|null>(null);
  let reader=$state<HTMLDialogElement>();
  let version=$state<Revision|null>(null);
  let query=$state('');
  let only=$state(false);
  let busy=$state(false);
  let error=$state('');
  let sourceUrl=$state('');
  let pastedTitle=$state('');
  let pastedSection=$state('');
  let pastedText=$state('');
  let globalText=$state(false);
  let checking=$state(false);
  let status=$state<{checked:number;unavailable:number}>({checked:0,unavailable:0});
  async function search(input=query){
    if(busy)return;
    query=input;error='';busy=true;
    try{
      matches=await api.legal<Rule[]>('search',{query,favorites:only});
      history=await api.legal<string[]>('history');
    }catch(cause){error=message(cause)}finally{busy=false}
  }
  async function show(rule:Rule){
    error='';
    try{
      selected=await api.legal<Rule>('get',{id:rule.id});
      revisions=await api.legal<Revision[]>('revisions',{id:rule.id});
      version=null;
      if(!reader?.open)reader?.showModal();
    }catch(cause){error=message(cause)}
  }
  async function favorite(rule:Rule){
    try{
      await api.legal('favorite',{id:rule.id,favorite:!rule.favorite});
      if(selected?.id===rule.id)selected={...selected,favorite:!rule.favorite};
      await search();
    }catch(cause){error=message(cause)}
  }
  async function load(){
    try{[sources,status]=await Promise.all([api.legal<Source[]>('sources'),api.legal<typeof status>('refresh-status')]);await search()}
    catch(cause){error=message(cause)}
  }
  async function importRules(){
    try{await api.legal('import');await load()}catch(cause){error=message(cause)}
  }
  async function open(url:string){try{await api.legal('open',{url})}catch(cause){error=message(cause)}}
  async function refresh(watch=false){
    if(checking)return;
    checking=true;error='';
    try{
      await api.legal(watch?'watch':'refresh',watch?{url:sourceUrl}:{});
      if(watch)sourceUrl='';
      await load();
    }catch(cause){error=message(cause)}finally{checking=false;}
  }
  async function importThread(){
    if(checking||!sourceUrl.trim())return;
    checking=true;error='';
    try{await api.legal('import-thread',{url:sourceUrl});sourceUrl='';await load();}
    catch(cause){error=message(cause)}finally{checking=false;}
  }
  async function importText(){
    if(checking||!sourceUrl.trim()||!pastedTitle.trim()||!pastedText.trim())return;
    checking=true;error='';
    try{
      await api.legal('import-text',{url:sourceUrl,title:pastedTitle,section:pastedSection,text:pastedText,allServers:globalText});
      pastedText='';pastedTitle='';pastedSection='';await load();
    }catch(cause){error=message(cause)}finally{checking=false;}
  }
  onMount(()=>{
    void load();
    const stop=listen('nexora-rules-updated',()=>void load());
    return ()=>{void stop.then(unlisten=>unlisten()).catch(()=>{});};
  });
</script>

<header class="page-heading"><h1>{t('legal')}</h1><p>Majestic RP · {server}</p></header>
<section class="glass card legal-controls">
  <form class="field-line" onsubmit={event=>{event.preventDefault();void search()}}>
    <label>{t('search')}<input bind:value={query} maxlength="256" type="search"/></label>
    <button class="primary" disabled={busy}><Search size={16}/> {t('search')}</button>
  </form>
  <div class="actions">
    <button class="secondary" aria-pressed={only} disabled={busy} onclick={()=>{only=!only;selected=null;void search()}}><Star size={16}/> {t('favorite')}</button>
    <button class="secondary" type="button" onclick={importRules}><Upload size={16}/> {t('import')}</button>
    <button class="secondary" type="button" disabled={checking} onclick={()=>refresh()}><RefreshCw size={16}/> {t(checking?'loading':'rulesRefresh')}</button>
  </div>
  {#if history.length}<details><summary>{t('history')}</summary><div class="actions">
    {#each history as item (item)}<button class="text-button" disabled={busy} onclick={()=>search(item)}>{item}</button>{/each}
  </div></details>{/if}
</section>
{#if error}<p role="alert" class="notice error">{error}</p>{/if}
<div class="more-grid legal-grid">
  <section class="glass card">
    <h2>{t('rulesOffline')}</h2>
    {#each matches as item (item.id)}
      <div class="legal-result">
        <button class="more-link" onclick={()=>show(item)}><BookOpen size={16}/><span>{item.title} {item.section}</span></button>
        <button type="button" class="icon-button" aria-label={t('favorite')} aria-pressed={item.favorite} onclick={()=>favorite(item)}><Star size={16} fill={item.favorite?'currentColor':'none'}/></button>
      </div>
      <p class="muted">{item.text}</p>
    {:else}<p class="muted">{busy?t('loading'):query||only?t('empty'):t('rulesEmptyOffline')}</p>{/each}
  </section>
  <section class="glass card">
    <h2>{t('sources')}</h2>
    {#if status.checked}<p class="muted">{t('rulesLastCheck')} · {new Date(status.checked*1000).toLocaleString(locale)}</p>{/if}
    {#if status.unavailable}<p class="muted">{t('rulesUnavailable')}</p>{/if}
    <form class="stack" onsubmit={(event)=>{event.preventDefault();void refresh(true)}}>
      <label for="official-thread">{t('rulesThreadUrl')}</label>
      <input id="official-thread" type="url" bind:value={sourceUrl} maxlength="400" placeholder="https://forum.majestic-rp.ru/threads/…" required/>
      <div class="actions">
        <button class="secondary" disabled={checking}>{t('rulesTrack')}</button>
        <button class="secondary" type="button" disabled={checking||!sourceUrl.trim()} onclick={importThread}>{t('rulesSavedThread')}</button>
      </div>
    </form>
    <details class="disclosure"><summary>{t('rulesPasteText')}</summary>
      <form class="stack" onsubmit={(event)=>{event.preventDefault();void importText()}}>
        <label for="rule-paste-url">{t('rulesThreadUrl')}</label><input id="rule-paste-url" type="url" bind:value={sourceUrl} required/>
        <label for="rule-paste-title">{t('rulesTitle')}</label><input id="rule-paste-title" bind:value={pastedTitle} maxlength="400" required/>
        <label for="rule-paste-section">{t('rulesSection')}</label><input id="rule-paste-section" bind:value={pastedSection} maxlength="120"/>
        <label for="rule-paste-text">{t('rulesPasteText')}</label><textarea id="rule-paste-text" bind:value={pastedText} rows="7" maxlength="96000" required></textarea>
        <label class="check"><input type="checkbox" bind:checked={globalText}/> {t('allServers')}</label>
        <button class="primary" disabled={checking}>{t('rulesTrack')}</button>
      </form>
    </details>
    <details class="disclosure"><summary>{t('sources')}</summary>
      {#each sources as item (item.source)}
        <button class="more-link" onclick={()=>open(item.source)}><BookOpen size={16}/><span>{item.title}</span><ExternalLink size={15}/></button>
      {/each}
    </details>
  </section>
</div>
<dialog class="dialog glass legal-article" aria-labelledby="rule-reader-title" bind:this={reader} onclose={()=>{selected=null;version=null}}>
{#if selected}
  <article>
    <header class="dialog-header"><h2 id="rule-reader-title">{selected.title} {selected.section}</h2><button class="secondary" onclick={()=>reader?.close()}>{t('close')}</button></header>
    <button class="text-button" onclick={()=>selected&&open(selected.source)}><ExternalLink size={15}/> {t('sources')}</button>
    <p>{selected.text}</p>
    {#if revisions.length}
      <details><summary>{t('revisions')}</summary><div class="actions">
        {#each revisions as item,index (index)}<button class="secondary" onclick={()=>version=item}>{new Date(item.saved*1000).toLocaleString(locale)} · {item.title}</button>{/each}
      </div>
      {#if version}<p>{version.text}</p>{/if}</details>
    {/if}
  </article>
{/if}
</dialog>
