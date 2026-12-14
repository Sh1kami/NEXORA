<script lang="ts">
  import { onMount } from 'svelte';
  import { BookOpen, ExternalLink, Search, Star, Upload } from 'lucide-svelte';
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
  let version=$state<Revision|null>(null);
  let query=$state('');
  let only=$state(false);
  let busy=$state(false);
  let error=$state('');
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
    try{sources=await api.legal<Source[]>('sources');await search()}
    catch(cause){error=message(cause)}
  }
  async function importRules(){
    try{await api.legal('import');await load()}catch(cause){error=message(cause)}
  }
  async function open(url:string){try{await api.legal('open',{url})}catch(cause){error=message(cause)}}
  onMount(()=>{void load()});
</script>

<header class="page-heading"><h1>{t('legal')}</h1><p>Majestic RP · {server}</p></header>
<section class="glass card">
  <form class="field-line" onsubmit={event=>{event.preventDefault();void search()}}>
    <label>{t('search')}<input bind:value={query} maxlength="256" type="search"/></label>
    <button class="primary" disabled={busy}><Search size={16}/> {t('search')}</button>
  </form>
  <div class="actions">
    <button class="secondary" aria-pressed={only} disabled={busy} onclick={()=>{only=!only;selected=null;void search()}}><Star size={16}/> {t('favorite')}</button>
    <button class="secondary" type="button" onclick={importRules}><Upload size={16}/> {t('import')}</button>
  </div>
  {#if history.length}<details><summary>{t('history')}</summary><div class="actions">
    {#each history as item (item)}<button class="text-button" disabled={busy} onclick={()=>search(item)}>{item}</button>{/each}
  </div></details>{/if}
</section>
{#if error}<p role="alert" class="notice error">{error}</p>{/if}
<div class="more-grid legal-grid">
  <section class="glass card">
    <h2>{t('sources')}</h2>
    {#each sources as item (item.source)}
      <button class="more-link" onclick={()=>open(item.source)}><BookOpen size={16}/><span>{item.title}</span><ExternalLink size={15}/></button>
    {/each}
  </section>
  <section class="glass card">
    {#each matches as item (item.id)}
      <div class="legal-result">
        <button class="more-link" onclick={()=>show(item)}><BookOpen size={16}/><span>{item.title} {item.section}</span></button>
        <button type="button" class="icon-button" aria-label={t('favorite')} aria-pressed={item.favorite} onclick={()=>favorite(item)}><Star size={16} fill={item.favorite?'currentColor':'none'}/></button>
      </div>
      <p class="muted">{item.text}</p>
    {:else}<p class="muted">{busy?t('loading'):t('empty')}</p>{/each}
  </section>
</div>
{#if selected}
  <article class="glass card legal-article">
    <div class="actions"><h2>{selected.title} {selected.section}</h2><button class="text-button" onclick={()=>selected=null}>{t('close')}</button></div>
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
