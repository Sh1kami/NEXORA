<script lang="ts">
  import { ShieldCheck } from 'lucide-svelte';
  import { api, message } from './api';
  import { tr, type Locale } from './i18n';
  import { identityText, normalizeStatic, type StaticStatus, type StaticText } from './static-identity';
  let {server,cloudActive,locale,switchMode=false,onDone,onCancel}:{server:string;cloudActive:boolean;locale:Locale;switchMode?:boolean;onDone:()=>Promise<void>;onCancel?:()=>void}=$props();
  const t=(key:string)=>tr(locale,key);
  const u=(key:StaticText)=>identityText(locale,key);
  let status=$state<StaticStatus|null>(null);
  let input=$state('');let draft=$state<string|null>(null);let busy=$state(false);let error=$state('');
  let generation=0;
  function apply(next:StaticStatus){status=next;input=next.id??next.legacy??'';}
  function displayedStatic(){return status?.id??status?.legacy??'';}
  async function load(selected:string,connected:boolean){
    const request=++generation;error='';draft=null;status=null;
    try{const local=await api.action<StaticStatus>('static-status',{server:selected});if(request===generation)apply(local);}catch(cause){if(request===generation)error=message(cause);return;}
    if(connected)try{
      const remote=await api.cloud<StaticStatus>('static-identity',{server:selected});
      if(request===generation){
        const prior=displayedStatic();
        if(remote.state==='locked'||(!draft&&input===prior)){if(remote.state==='locked')draft=null;apply(remote);}
        else{status=remote;if(draft){draft=null;error=u('review');}}
      }
    }catch{/* Local confirmation remains usable while offline. */}
  }
  $effect(()=>{const selected=server,connected=cloudActive;void load(selected,connected);return()=>{generation++}});
  function review(){const id=normalizeStatic(input);if(!id){error=u('invalid');return;}draft=id;error='';}
  async function confirm(){
    if(!draft||!status)return; busy=true;error='';
    const selected=server, payload={server:selected,staticId:draft,staticConfirmed:true,previousStaticId:status.legacy};
    try{
      await api.action(switchMode?'server':'static-confirm',payload);
      // Local confirmation is durable before the optional network request.
      if(cloudActive)try{await api.cloud('sync');}catch{/* Pending state is shown explicitly. */}
      draft=null;await onDone();
      if(!switchMode)await load(selected,cloudActive);
    }catch(cause){error=message(cause);}finally{busy=false}
  }
</script>
<div class="static-editor">
  <div class="heading"><ShieldCheck size={18}/><strong>{u('static')} · {server}</strong></div>
  {#if status}
    {#if status.state==='locked'}<p><strong class="static-number">#{status.id}</strong></p><p class="muted">{u('locked')}</p>
    {:else if status.state==='pending'}<p><strong class="static-number">#{status.id}</strong></p><p class="muted">{u('pending')}</p>
    {:else}
      {#if status.legacy}<p class="muted">{u('previous')}: #{status.legacy}</p>{/if}
      {#if status.state==='conflict'}<p class="notice error">{u('conflict')}</p>{/if}
      {#if status.legacy_ambiguous}<p class="notice error">{u('ambiguous')}</p>{/if}
    {/if}
    {#if draft}
      <section class="confirmation" aria-label={u('review')}>
        <strong>{u('review')}</strong><span>Majestic RP · {server} · <b>#{draft}</b></span><p class="muted">{u('hint')}</p>
        <div class="actions"><button class="primary" disabled={busy} onclick={confirm}>{u(switchMode?'selectServer':'confirmIdentity')}</button><button class="secondary" disabled={busy} onclick={()=>draft=null}>{t('back')}</button></div>
      </section>
    {:else if !status.legacy_ambiguous}
      {#if status.state==='unconfirmed'||status.state==='conflict'}
        <form class="field-line" onsubmit={event=>{event.preventDefault();review()}}><label>{u('static')}<input inputmode="numeric" maxlength="12" bind:value={input} placeholder="12345" required disabled={busy}/></label><button class="secondary" disabled={busy}>{t('continue')}</button></form>
      {:else if switchMode}<button class="secondary" disabled={busy} onclick={()=>{input=status?.id??'';review()}}>{t('continue')}</button>
      {:else if status.state==='pending'&&cloudActive}<button class="secondary" disabled={busy} onclick={async()=>{busy=true;try{await api.cloud('sync');await onDone();await load(server,cloudActive)}catch(cause){error=message(cause)}finally{busy=false}}}>{t('reload')}</button>{/if}
    {/if}
    <p class="muted">{u('verification')}</p>
  {:else if !error}<p class="muted">{t('loading')}</p>{/if}
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
  {#if switchMode&&onCancel}<button class="text-button" disabled={busy} onclick={onCancel}>{t('cancel')}</button>{/if}
</div>
<style>
  .static-editor{display:grid;gap:.55rem;padding:.8rem 0;min-width:0}.heading{display:flex;align-items:center;gap:.5rem}.static-number{font-size:1.15rem}.confirmation{display:grid;gap:.5rem;padding:.8rem;border:1px solid var(--line, #ffffff22);border-radius:12px;background:#ffffff06}.static-editor p{margin:0}.static-editor .field-line{display:flex;align-items:end;gap:.6rem;flex-wrap:wrap}.static-editor label{display:grid;gap:.35rem;flex:1;min-width:130px}.confirmation b{font-size:1.1em}
</style>
