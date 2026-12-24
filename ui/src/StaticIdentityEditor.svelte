<script lang="ts">
  import { untrack } from 'svelte';
  import { ShieldCheck } from 'lucide-svelte';
  import { api, message } from './api';
  import { tr, type Locale } from './i18n';
  import { identityText, normalizeStatic, type StaticStatus, type StaticText } from './static-identity';
  let {server,cloudActive,currentStatus,locale,switchMode=false,onDone,onCancel}:{server:string;cloudActive:boolean;currentStatus?:StaticStatus;locale:Locale;switchMode?:boolean;onDone:()=>Promise<void>;onCancel?:()=>void}=$props();
  const t=(key:string)=>tr(locale,key);
  const u=(key:StaticText)=>identityText(locale,key);
  type Review={server:string;id:string;signature:string;legacy:string|null};
  let status=$state.raw<StaticStatus|null>(null);
  let input=$state('');let draft=$state.raw<Review|null>(null);
  let dirty=$state(false);let busy=$state(false);let loading=$state(false);let error=$state('');
  let generation=0;
  let selectedServer='';
  // A scalar derived key is stable across new workspace objects with identical
  // values. In particular status reads must not form a refresh -> read loop.
  let contextKey=$derived(JSON.stringify([server,cloudActive]));
  function signature(value:StaticStatus){return JSON.stringify([value.server,value.state,value.id,value.legacy,value.legacy_ambiguous]);}
  let snapshotKey=$derived(currentStatus?signature(currentStatus):'');
  function sameServer(next:StaticStatus,selected:string){return next.server===selected;}
  function displayed(next:StaticStatus){return next.id??next.legacy??'';}
  function canReview(next:StaticStatus){
    return !next.legacy_ambiguous&&(next.state==='unconfirmed'||next.state==='conflict'||switchMode&&!!next.id);
  }
  function valid(next:StaticStatus,selected:string){
    return !!next&&sameServer(next,selected)&&['unconfirmed','pending','locked','conflict'].includes(next.state)
      &&(next.id===null||typeof next.id==='string'&&normalizeStatic(next.id)===next.id)
      &&(next.legacy===null||typeof next.legacy==='string'&&/^[0-9]{1,12}$/.test(next.legacy))
      &&typeof next.legacy_ambiguous==='boolean'
      &&(!['locked','pending'].includes(next.state)||!!next.id);
  }
  // Identical profile refreshes do not touch the user's input/review. A real
  // identity change requires fresh review, not a silently changed payload.
  function apply(next:StaticStatus,selected:string){
    if(!valid(next,selected))return;
    const previous=status;
    if(previous&&signature(previous)===signature(next))return;
    if(previous?.state==='locked'&&['unconfirmed','pending'].includes(next.state))return;
    if(previous?.state==='pending'&&next.state==='unconfirmed')return;
    if(draft&&draft.signature!==signature(next)){draft=null;error=u('staleReview');}
    status=next;
    if(!dirty||next.state==='locked'||next.state==='pending'||next.legacy_ambiguous){
      input=displayed(next);dirty=false;
    }
  }
  async function load(selected:string,connected:boolean){
    const request=++generation;
    loading=true;
    const before=status?signature(status):'';
    try{
      const local=await api.action<StaticStatus>('static-status',{server:selected});
      if(request!==generation)return;
      if(!valid(local,selected))throw Error(u('review'));
      // Prefer a genuinely changed workspace status over an older read reply
      // that was already in flight when the profile refresh arrived.
      if(!status||signature(status)===before||signature(status)===signature(local))apply(local,selected);
    }catch(cause){if(request===generation){error=message(cause);loading=false;}return;}
    if(connected)try{
      const remote=await api.cloud<StaticStatus>('static-identity',{server:selected});
      if(request===generation)apply(remote,selected);
    }catch{/* An offline confirmation stays pending locally, never falsely locked. */}
    if(request===generation)loading=false;
  }
  $effect(()=>{
    // Track only the stable primitive, not draft/status or incidental Svelte
    // reads inside the asynchronous function.
    const key=contextKey;
    untrack(()=>{
      const [selected,connected]=JSON.parse(key) as [string,boolean];
      if(selected!==selectedServer){
        selectedServer=selected;status=null;draft=null;input='';dirty=false;error='';busy=false;
        if(currentStatus&&valid(currentStatus,selected))apply(currentStatus,selected);
      }
      if(!busy)void load(selected,connected);
    });
    return()=>{generation++};
  });
  $effect(()=>{
    const key=snapshotKey;
    untrack(()=>{
      if(key&&currentStatus&&!busy&&valid(currentStatus,server))apply(currentStatus,server);
    });
  });
  function review(){
    if(busy||!status||!canReview(status))return;
    const id=normalizeStatic(input);
    if(!id){error=u('invalid');return;}
    if((status.state==='locked'||status.state==='pending')&&id!==status.id){error=u('locked');return;}
    draft={server,id,signature:signature(status),legacy:status.legacy};error='';
  }
  function back(){if(!busy){draft=null;error='';}}
  async function confirm(){
    if(busy||loading||!draft||!status)return;
    const reviewed=draft;
    if(reviewed.server!==server||reviewed.signature!==signature(status)||!canReview(status)){
      draft=null;error=u('staleReview');return;
    }
    const request=++generation;
    busy=true;error='';
    const selected=reviewed.server;
    const connected=cloudActive;
    let committed=false;
    try{
      // Exactly one explicit click can advance to a write. Re-read the local
      // authoritative snapshot before irreversible confirmation.
      const fresh=await api.action<StaticStatus>('static-status',{server:selected});
      if(request!==generation||server!==selected)return;
      if(!valid(fresh,selected)||signature(fresh)!==reviewed.signature){
        if(valid(fresh,selected))apply(fresh,selected);
        draft=null;error=u('staleReview');return;
      }
      const payload={server:selected,staticId:reviewed.id,staticConfirmed:true,previousStaticId:reviewed.legacy};
      const saved=await api.action<StaticStatus|void>(switchMode?'server':'static-confirm',payload);
      committed=true;
      if(selected===selectedServer&&server===selected){
        draft=null;dirty=false;
        if(saved&&valid(saved,selected))apply(saved,selected);
      }
      // Local confirmation is durable. Network failure must not restore the
      // unconfirmed editor or trigger another write.
      if(connected)try{await api.cloud('sync');}catch{/* Pending state is explicit. */}
      await onDone();
      if(selected===selectedServer&&server===selected&&!switchMode)await load(selected,cloudActive);
    }catch(cause){
      if(request===generation){
        error=message(cause);
        draft=null;
        if(!committed)await load(selected,cloudActive);
      }
    }finally{if(request===generation||selected===selectedServer)busy=false;}
  }
  async function retry(){
    if(busy||loading)return;
    const selected=server;busy=true;error='';
    try{await api.cloud('sync');await onDone();await load(selected,cloudActive);}
    catch(cause){error=message(cause);}finally{busy=false;}
  }
</script>
<div class="static-editor" data-testid="static-identity-editor">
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
        <strong>{u('review')}</strong><span>Majestic RP · {server} · <b>#{draft.id}</b></span><p class="muted">{u('hint')}</p>
        <div class="actions"><button type="button" class="primary" disabled={busy||loading} onclick={confirm}>{u(switchMode?'selectServer':'confirmIdentity')}</button><button type="button" class="secondary" disabled={busy} onclick={back}>{u('editStatic')}</button></div>
      </section>
    {:else if !status.legacy_ambiguous}
      {#if status.state==='unconfirmed'||status.state==='conflict'}
        <form class="field-line" onsubmit={event=>{event.preventDefault();review()}}><label>{u('static')}<input inputmode="numeric" maxlength="12" bind:value={input} oninput={()=>dirty=true} placeholder="12345" required disabled={busy}/></label><button type="submit" class="secondary" disabled={busy}>{t('continue')}</button></form>
      {:else if switchMode}<button type="button" class="secondary" disabled={busy} onclick={()=>{input=status?.id??'';review()}}> {t('continue')}</button>
      {:else if status.state==='pending'&&cloudActive}<button type="button" class="secondary" disabled={busy||loading} onclick={retry}>{t('reload')}</button>{/if}
    {/if}
    {#if loading}<p class="muted" role="status">{t('loading')}</p>{/if}
    <p class="muted">{u('verification')}</p>
  {:else if !error}<p class="muted">{t('loading')}</p>{/if}
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
  {#if switchMode&&onCancel}<button type="button" class="text-button" disabled={busy} onclick={onCancel}>{t('cancel')}</button>{/if}
</div>
<style>
  .static-editor{display:grid;gap:.55rem;padding:.8rem 0;min-width:0}.heading{display:flex;align-items:center;gap:.5rem}.static-number{font-size:1.15rem}.confirmation{display:grid;gap:.5rem;padding:.8rem;border:1px solid var(--line, #ffffff22);border-radius:12px;background:#ffffff06}.static-editor p{margin:0}.static-editor .field-line{display:flex;align-items:end;gap:.6rem;flex-wrap:wrap}.static-editor label{display:grid;gap:.35rem;flex:1;min-width:130px}.confirmation b{font-size:1.1em}
</style>
