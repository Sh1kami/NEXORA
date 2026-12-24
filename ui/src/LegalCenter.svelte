<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { BookOpen, ExternalLink, RefreshCw, Search, Star } from 'lucide-svelte';
  import { api, message } from './api';
  import { tr, type Locale } from './i18n';
  type Source={title:string;source:string};
  type Rule=Source&{id:number;server:string;section:string;text:string;favorite:boolean};
  type Revision={title:string;text:string;saved:number};
  type Catalog={titles:{server:string;title:string;articles:number}[];snapshots:{server:string;date:string;articles:number;verifiedAt?:number;unavailable?:boolean}[]};
  let {locale,server}:{locale:Locale;server:string}=$props();
  const t=(key:string)=>tr(locale,key);
  let sources=$state<Source[]>([]);
  let matches=$state<Rule[]>([]);
  let history=$state<string[]>([]);
  let revisions=$state<Revision[]>([]);
  let catalog=$state<Catalog>({titles:[],snapshots:[]});
  let selected=$state<Rule|null>(null);
  let reader=$state<HTMLDialogElement>();
  let version=$state<Revision|null>(null);
  let query=$state('');
  let title=$state('');
  let scope=$state<'ooc'|'ic'>('ic');
  let only=$state(false);
  let more=$state(false);
  let busy=$state(false);
  let searchRequest=0;
  let checking=$state(false);
  let error=$state('');
  type RefreshStatus={checked:number;successful?:number;unavailable:number;archiveChecked?:number;archiveSuccessful?:number;archiveUnavailable?:number;archiveStale?:boolean};
  let status=$state<RefreshStatus>({checked:0,unavailable:0,archiveStale:true});
  let scopedTitles=$derived(catalog.titles.filter(item=>scope==='ooc'?item.server==='':item.server===server));
  let snapshot=$derived(catalog.snapshots.find(item=>scope==='ooc'?item.server==='':item.server===server));
  async function search(input=query,append=false){
    const request=++searchRequest;
    query=input;error='';busy=true;
    if(!append&&/(?:^|[\s\d.])(?:ук|дк|пк|гк|акш[сs]?|ак|ткш[сs]?|тк|скш[сs]?|кэсп)(?=$|[\s\d.])|(?:уголовный|дорожный|процессуальный|гражданский|административный|трудовой|судебный)\s+кодекс/i.test(query)){
      scope='ic';title='';
    }
    try{
      if(!query.trim()&&!title&&!only){matches=[];more=false;const next=await api.legal<string[]>('history');if(request===searchRequest)history=next;return;}
      const result=await api.legal<Rule[]>('search',{query,favorites:only,scope,title,offset:append?matches.length:0});
      if(request!==searchRequest)return;
      if(query.trim()&&result.length&&result.every(item=>item.server===server)){
        scope='ic';
        if(title&&result.some(item=>item.title!==title))title='';
      }
      matches=append?[...matches,...result]:result;
      more=result.length===75;
      const next=await api.legal<string[]>('history');if(request===searchRequest)history=next;
    }catch(cause){if(request===searchRequest)error=message(cause)}finally{if(request===searchRequest)busy=false}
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
  async function loadSources(){
    [sources,status,catalog]=await Promise.all([api.legal<Source[]>('sources'),api.legal<RefreshStatus>('refresh-status'),api.legal<Catalog>('catalog')]);
  }
  async function load(){
    try{await loadSources();await search();}
    catch(cause){error=message(cause)}
  }
  async function open(url:string){try{await api.legal('open',{url})}catch(cause){error=message(cause)}}
  async function refresh(){
    if(checking)return;
    checking=true;error='';
    try{await api.legal('refresh');await load()}
    catch(cause){
      // A partial or failed mirror check can still have verified other
      // sections. Refresh visible status without hiding the error.
      const failure=message(cause);
      try{await loadSources();await search()}catch{/* keep the original refresh error */}
      error=failure;
    }finally{checking=false;}
  }
  function selectScope(next:'ooc'|'ic'){scope=next;title='';query='';void search()}
  function selectTitle(next:string){title=next;query='';only=false;void search()}
  onMount(()=>{
    void load();
    const stop=listen('nexora-rules-updated',()=>void load());
    return ()=>{void stop.then(unlisten=>unlisten()).catch(()=>{});};
  });
</script>

<header class="page-heading"><h1>{t('legal')}</h1><p>Majestic RP · {server}</p></header>
<section class="glass card legal-controls">
  <div class="segment" role="group" aria-label={t('rulesScope')}>
    <button class:active={scope==='ic'} aria-pressed={scope==='ic'} disabled={busy} onclick={()=>selectScope('ic')}>{t('rulesIc')} · {server}</button>
    <button class:active={scope==='ooc'} aria-pressed={scope==='ooc'} disabled={busy} onclick={()=>selectScope('ooc')}>{t('rulesOoc')}</button>
  </div>
  {#if snapshot}
    <p class="muted">{t('rulesSnapshot')} · {snapshot.date} · {snapshot.articles} {t('rulesArticles')}</p>
    {#if snapshot.verifiedAt}<p class="muted">{t('rulesScopeVerified')} · {new Date(snapshot.verifiedAt*1000).toLocaleString(locale)}</p>{/if}
    {#if snapshot.unavailable}<p class="notice">{t('rulesScopeUnavailable')}</p>{/if}
  {/if}
  <form class="field-line rules-search" onsubmit={event=>{event.preventDefault();void search()}}>
    <label>{t('search')}<input bind:value={query} maxlength="256" type="search"/></label>
    <button class="primary" disabled={busy}><Search size={16}/> {t('search')}</button>
  </form>
  <div class="actions">
    <button class="secondary" aria-pressed={only} disabled={busy} onclick={()=>{only=!only;selected=null;void search()}}><Star size={16}/> {t('favorite')}</button>
    <button class="secondary" type="button" disabled={checking} onclick={refresh}><RefreshCw size={16}/> {t(checking?'loading':'rulesRefresh')}</button>
  </div>
  {#if history.length}<details><summary>{t('history')}</summary><div class="actions">
    {#each history as item (item)}<button class="text-button" disabled={busy} onclick={()=>search(item)}>{item}</button>{/each}
  </div></details>{/if}
</section>
{#if error}<p role="alert" class="notice error">{error}</p>{/if}
<div class="more-grid legal-grid">
  <section class="glass card">
    <div class="between"><h2>{title||t('rulesOffline')}</h2>{#if title}<button class="secondary" disabled={busy} onclick={()=>selectTitle('')}>{t('rulesAllDocuments')}</button>{/if}</div>
    {#if !title&&!query.trim()&&!only}
      {#each scopedTitles as item (item.title)}
        <button class="more-link" disabled={busy} onclick={()=>selectTitle(item.title)}><BookOpen size={18}/><span>{item.title}</span><small class="muted">{item.articles}</small></button>
      {:else}<p class="muted">{busy?t('loading'):t('rulesEmptyOffline')}</p>{/each}
    {:else}
    {#each matches as item (item.id)}
      <div class="legal-result">
        <button class="more-link" onclick={()=>show(item)}><BookOpen size={16}/><span>{item.title} {item.section}</span></button>
        <button type="button" class="icon-button" aria-label={t('favorite')} aria-pressed={item.favorite} onclick={()=>favorite(item)}><Star size={16} fill={item.favorite?'currentColor':'none'}/></button>
      </div>
      <p class="muted">{item.text}</p>
    {:else}<p class="muted">{busy?t('loading'):query||only?t('empty'):t('rulesEmptyOffline')}</p>{/each}
    {#if more}<button class="secondary full" disabled={busy} onclick={()=>search(query,true)}>{t('more')}</button>{/if}
    {/if}
  </section>
  <section class="glass card">
    <h2>{t('sources')}</h2>
    {#if status.checked}<p class="muted">{t('rulesLastCheck')} · {new Date(status.checked*1000).toLocaleString(locale)}</p>{/if}
    {#if status.successful}<p class="muted">{t('rulesForumSuccess')} · {new Date(status.successful*1000).toLocaleString(locale)}</p>{/if}
    {#if status.unavailable}<p class="muted">{t('rulesUnavailable')}</p>{/if}
    {#if snapshot}<p class="muted">{t('rulesSnapshotNote')}</p>{/if}
    {#if status.archiveChecked}<p class="muted">{t('rulesArchiveCheck')} · {new Date(status.archiveChecked*1000).toLocaleString(locale)}</p>{/if}
    {#if status.archiveSuccessful}<p class="muted">{t('rulesArchiveSuccess')} · {new Date(status.archiveSuccessful*1000).toLocaleString(locale)}</p>{/if}
    {#if status.archiveUnavailable}<p class="notice">{t('rulesArchiveUnavailable')}</p>
    {:else if status.archiveStale!==false}<p class="notice">{t('rulesArchiveStale')}</p>{/if}
    {#each sources as item (item.source)}
      <button class="more-link" onclick={()=>open(item.source)}><BookOpen size={16}/><span>{item.title}</span><ExternalLink size={15}/></button>
    {/each}
  </section>
</div>
<dialog class="dialog glass legal-article" aria-labelledby="rule-reader-title" bind:this={reader} onclose={()=>{selected=null;version=null}}>
{#if selected}
  <article>
    <header class="dialog-header"><h2 id="rule-reader-title">{selected.title} {selected.section}</h2><button class="secondary" onclick={()=>reader?.close()}>{t('close')}</button></header>
    {#if selected.source==='https://forum.majestic-rp.ru/'}<p class="muted">{t('aiArchiveOrigin')}</p>{/if}
    <button class="text-button" onclick={()=>selected&&open(selected.source)}><ExternalLink size={15}/> {t(selected.source==='https://forum.majestic-rp.ru/'?'aiForumHome':'aiOriginalSource')}</button>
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
