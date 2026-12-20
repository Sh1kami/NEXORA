<script lang="ts">
  import { Heart, Trophy } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import { api, message } from './api';
  import { tr, type Locale } from './i18n';
  type Person={name:string|null;amount:number|null;status?:string|null;founding?:boolean;anonymous:boolean;at?:number};
  type Hall={configured:boolean;providers:unknown[];count:number|null;leaders:Person[];recent:Person[]};
  let {locale}:{locale:Locale}=$props();
  const t=(key:string)=>tr(locale,key);
  let hall=$state<Hall|null>(null),period=$state('all'),busy=$state(false),error=$state('');
  const money=(value:number|null)=>value===null?t('supportHidden'):new Intl.NumberFormat(locale,{style:'currency',currency:'USD'}).format(value/100);
  async function refresh(){busy=true;error='';try{hall=await api.assistant<Hall>('supporters',{period});}catch(cause){error=message(cause);}finally{busy=false;}}
  onMount(()=>{void refresh();const timer=setInterval(()=>{if(!document.hidden&&!busy)void refresh();},60000);return()=>clearInterval(timer);});
</script>
<header class="page-heading"><h1>{t('supporters')}</h1><p>{t('supportDescription')}</p></header>
<section class="glass card supporters-hall">
  <div class="between"><div><h2><Trophy size={20}/> NEXORA Hall of Fame</h2><p class="muted">{hall?.count===null||!hall?t('supportUnavailable'): `${hall.count.toLocaleString(locale)} · ${t('supportPeople')}`}</p></div><button class="primary" onclick={()=>api.projectLink('support')}><Heart size={17}/>{t('supporters')}</button></div>
  <div class="segment"><button class:active={period==='all'} disabled={busy} onclick={()=>{period='all';void refresh()}}>{t('supportAll')}</button><button class:active={period==='month'} disabled={busy} onclick={()=>{period='month';void refresh()}}>{t('supportMonth')}</button></div>
  {#if hall?.leaders.length}
    <div class="support-podium">{#each hall.leaders.slice(0,3) as person,index}<div class="glass support-place" data-place={index+1}><Trophy size={26}/><strong>{person.name??t('supportAnonymous')}</strong><p>{money(person.amount)}</p><small>{person.status??''}{person.founding?' · Founding Supporter':''}</small></div>{/each}</div>
    {#each hall.leaders.slice(3) as person,index}<div class="between support-list-row"><span>{index+4}. {person.name??t('supportAnonymous')}</span><span>{person.status??''} · {money(person.amount)}</span></div>{/each}
  {:else}<div class="support-empty"><Heart size={32}/><p>{busy?t('loading'):hall?.configured?t('supportEmpty'):t('supportUnavailable')}</p></div>{/if}
  {#if hall?.recent.length}<h3>{t('supportRecent')}</h3>{#each hall.recent as person}<div class="between support-list-row"><span>{person.name??t('supportAnonymous')}</span><span>{money(person.amount)}</span></div>{/each}{/if}
  {#if hall&&!hall.providers.length}<p class="muted">{t('supportPaymentsDisabled')}</p>{/if}
  {#if error}<p role="alert" class="notice error">{error}</p>{/if}
</section>
