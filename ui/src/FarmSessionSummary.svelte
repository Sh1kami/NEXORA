<script lang="ts">
  import {onMount} from 'svelte';
  import {api,money,signed,duration,date,type Money} from './api';
  import type {Locale} from './i18n';
  import {jobLabel} from './forms';
  import {farmCapability,hasResourceCounters} from './farm-mode';
  import {summaryText,summaryLocale,validateSessionReport,tripTotals,kilometers,joinSessionEntries,type SessionReport,type SessionEntry} from './farm-session-report';
  let {server,sessionId,activeServer,locale}:{server:string;sessionId:string;activeServer:string;locale:Locale}=$props();
  const t=(key:Parameters<typeof summaryText>[1])=>summaryText(locale,key);
  const cash=(value:Money|bigint)=>money(value,summaryLocale(locale));
  let report=$state<SessionReport|null>(null);
  let entries=$state<SessionEntry[]>([]);
  let loading=$state(false),error=$state(false),more=$state(false),offset=0,generation=0;
  let totals=$derived(tripTotals(report?.session.trips??[]));
  async function load(reset=false){
    if(loading||activeServer!==server)return;
    const token=++generation;loading=true;error=false;
    const from=reset?0:offset;
    try{
      const reply=await api.action<unknown>('farm-summary',{id:sessionId,expectedServer:server,offset:from});
      if(token!==generation||activeServer!==server)return;
      if(!validateSessionReport(reply,server,sessionId,from))throw new Error('Invalid session report');
      report=reply;entries=reset?[...reply.entries]:joinSessionEntries(entries,reply.entries);
      offset=from+reply.entries.length;more=reply.hasMore;
    }catch{if(token===generation)error=true;}
    finally{if(token===generation)loading=false;}
  }
  onMount(()=>{void load(true);return()=>{generation++;};});
</script>
{#if activeServer!==server}
  <p role="alert" class="notice error">{t('changed')}</p>
{:else}
<div class="session-report">
  {#if report}
    {@const session=report.session}
    <div class="session-title"><strong>{jobLabel(locale,session.title)}</strong><span class="muted">{t('time')} · {duration(session.active_seconds)}</span></div>
    <div class="session-net"><span>{t('net')}</span><strong class:positive={BigInt(session.net)>=0n} class:negative={BigInt(session.net)<0n}>{signed(session.net,summaryLocale(locale))}</strong></div>
    <div class="metrics">
      <div><small>{t('income')}</small><strong>{cash(session.income)}</strong></div>
      <div><small>{t('expense')}</small><strong>{cash(session.expense)}</strong></div>
      <div><small>{t('hourly')}</small><strong>{session.hourly===null?'—':cash(session.hourly)}</strong></div>
    </div>
    {#if totals.count||farmCapability(session.title).report==='truck'}
      <section aria-label={t('trips')}>
        <h3>{t('trips')} <span class="muted">{totals.count}</span></h3>
        {#if totals.count}
          <div class="metrics trip-metrics"><div><small>{t('distance')}</small><strong>{kilometers(totals.distance,locale)}</strong></div><div><small>{t('payout')}</small><strong>{cash(totals.payout)}</strong></div></div>
          <!-- svelte-ignore a11y_no_noninteractive_tabindex (This labelled scroll region needs keyboard focus for scrolling.) -->
        <div class="list" tabindex="0" role="region" aria-label={t('trips')}>
            {#each session.trips??[] as trip (trip.id)}
             <div class="record"><div><strong>{trip.cargo||t('trip')}</strong><small>{kilometers(BigInt(trip.distance_m),locale)} · {duration(trip.duration_s)}{trip.fuel_ml===null?'':' · '+(trip.fuel_ml/1000).toLocaleString(summaryLocale(locale))+' L'}</small></div><strong>{cash(trip.payout)}</strong></div>
            {/each}
          </div>
          <small class="muted">{t('tripNote')}</small>
        {:else}<p class="muted">{t('noTrips')}</p>{/if}
      </section>
    {/if}
    {#if report.resources.items.length||hasResourceCounters(session.title)}
      <section aria-label={t('resources')}>
        <h3>{t('resources')}</h3>
        {#if report.resources.items.length}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex (This labelled scroll region needs keyboard focus for scrolling.) -->
        <div class="list" tabindex="0" role="region" aria-label={t('resources')}>{#each report.resources.items as item (item.name)}<div class="record"><span>{item.name}</span><strong>{item.count.toLocaleString(summaryLocale(locale))}</strong></div>{/each}</div>
        {:else}<p class="muted">{t('noResources')}</p>{/if}
        <small class="muted">{t('resourceNote')}</small>
      </section>
    {/if}
    <section aria-label={t('entries')}>
      <h3>{t('entries')}</h3>
      {#if entries.length}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex (This labelled scroll region needs keyboard focus for scrolling.) -->
        <div class="list" tabindex="0" role="region" aria-label={t('entries')}>
          {#each entries as row (row.id)}
            <div class="record"><div><strong>{row.comment||row.category||t('entry')}</strong><small>{date(row.date,summaryLocale(locale))}</small></div><strong class:positive={row.kind===2} class:negative={row.kind===3}>{row.kind===2?'+':'−'}{cash(row.amount)}</strong></div>
          {/each}
        </div>
      {:else}<p class="muted">{t('noEntries')}</p>{/if}
      {#if more&&!error}<button type="button" class="secondary" disabled={loading} onclick={()=>void load()}>{t('more')}</button>{/if}
    </section>
  {/if}
  {#if loading}<p class="muted" role="status">{t('loading')}</p>{/if}
  {#if error}<p role="alert" class="notice error">{t('unavailable')}</p><button type="button" class="secondary" disabled={loading} onclick={()=>void load(!report)}>{t('retry')}</button>{/if}
</div>
{/if}
<style>
  .session-report{display:grid;gap:12px;min-width:0}
  .session-title{display:flex;align-items:baseline;justify-content:space-between;gap:8px;flex-wrap:wrap;overflow-wrap:anywhere}
  .session-net{display:flex;flex-direction:column;gap:4px;padding:12px 14px;border-radius:12px;background:var(--field);min-width:0}
  .session-net>span,.metrics small,.record small{font-size:.82rem;color:var(--muted)}
  .session-net>strong{font-size:1.55rem;font-variant-numeric:tabular-nums;overflow-wrap:anywhere;line-height:1.2}
  .metrics{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px}
  .metrics>div{display:grid;gap:4px;min-width:0;overflow-wrap:anywhere;font-variant-numeric:tabular-nums}
  .trip-metrics{grid-template-columns:repeat(2,minmax(0,1fr));margin:7px 0}
  section{display:grid;gap:7px;border-top:1px solid var(--line);padding-top:10px;min-width:0}
  h3{font-size:.95rem;margin:0;display:flex;gap:8px;justify-content:space-between;align-items:baseline}
  p{margin:0;line-height:1.4}
  .list{display:grid;max-block-size:164px;overflow:auto;overscroll-behavior:contain;padding-inline-end:4px;min-width:0;scrollbar-width:thin}
  .record{display:flex;align-items:flex-start;justify-content:space-between;gap:12px;padding:8px 0;border-bottom:1px solid var(--line);min-width:0;overflow-wrap:anywhere}
  .record>div{display:grid;gap:4px;min-width:0;flex:1}
  .record>strong{max-width:48%;text-align:end;font-variant-numeric:tabular-nums}
  @media(max-width:440px){.metrics{gap:6px}.metrics strong{font-size:.88rem}.record{gap:8px}.session-net>strong{font-size:1.3rem}}
</style>
