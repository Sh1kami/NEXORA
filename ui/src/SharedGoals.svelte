<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, RefreshCw, UsersRound } from 'lucide-svelte';
  import { api, message, money, progress } from './api';
  import { tr, type Locale } from './i18n';

  let {locale,connected}:{locale:Locale;connected:boolean}=$props();
  type Contribution={nickname:string;mine:boolean;amount:string};
  type SharedGoal={id:string;title:string;owner:string;mine:boolean;joined:boolean;target:string;total:string;contributions:Contribution[]};
  type Invite={id:string;goal:string;from:string;title:string;kind:'invite'|'join'};
  type Listing={goals:SharedGoal[];pending:Invite[];more:boolean};
  const t=(key:string)=>tr(locale,key);
  let goals=$state<SharedGoal[]>([]);
  let pending=$state<Invite[]>([]);
  let busy=$state(false);
  let error=$state('');
  let status=$state('');
  let more=$state(false);
  let offset=$state(0);
  let title=$state('');
  let target=$state('');
  let createId=crypto.randomUUID();
  let contribution=$state<Record<string,string>>({});
  let invitees=$state<Record<string,string>>({});
  let createForm=$state(false);

  async function load(index=offset){
    if(!connected||busy)return;
    busy=true;error='';
    try{
      const data=await api.cloud<Listing>('shared-list',{offset:index});
      goals=data.goals;pending=data.pending;more=data.more;offset=index;
      contribution=Object.fromEntries(goals.map(goal=>[goal.id,goal.contributions.find(entry=>entry.mine)?.amount??'0']));
    }catch(cause){error=message(cause);}
    finally{busy=false;}
  }
  async function execute(action:string,data:Record<string,unknown>){
    if(busy)return false;
    busy=true;error='';status='';
    try{await api.cloud(action,data);status=t('sharedSaved');}
    catch(cause){error=message(cause);return false;}
    finally{busy=false;}
    await load();
    return true;
  }
  async function create(event:SubmitEvent){
    event.preventDefault();
    if(await execute('shared-create',{id:createId,title:title.trim(),target:target.trim().replace(/\s/g,'')})){
      title='';target='';createId=crypto.randomUUID();createForm=false;
    }
  }
  onMount(()=>{
    void load(0);
    const interval=setInterval(()=>{if(!document.hidden)void load()},60000);
    return ()=>clearInterval(interval);
  });
</script>

<section class="glass card shared-goals">
  <header class="between"><div><h2><UsersRound size={20}/> {t('sharedGoals')}</h2>
    <p class="muted">{t('sharedGoalsDescription')}</p></div>
    {#if connected}<button class="icon-button" disabled={busy} aria-label={t('refresh')} onclick={()=>load(0)}><RefreshCw size={17}/></button>{/if}
  </header>
  {#if !connected}<p class="muted">{t('connectCloud')}</p>
  {:else}
    {#if pending.length}<div class="stack shared-pending">
      <h3>{t('sharedInvitations')} · {pending.length}</h3>
      {#each pending as item (item.id)}
        <div class="row-detail"><p><strong>{item.from}</strong> · {item.title}</p>
          <p class="muted">{t(item.kind==='invite'?'sharedInviteReceived':'sharedJoinReceived')}</p>
          <div class="actions">
            <button class="primary" disabled={busy} onclick={()=>execute('shared-respond',{id:item.id,goal:item.goal,accept:true})}>{t('sharedAccept')}</button>
            <button class="secondary" disabled={busy} onclick={()=>execute('shared-respond',{id:item.id,goal:item.goal,accept:false})}>{t('sharedDecline')}</button>
          </div>
        </div>
      {/each}
    </div>{/if}
    <div class="actions"><button class="primary" disabled={busy} onclick={()=>createForm=!createForm}><Plus size={16}/> {t('sharedCreate')}</button></div>
    {#if createForm}
      <form class="stack shared-form" onsubmit={create}>
        <label for="shared-title">{t('sharedTitle')}</label><input id="shared-title" bind:value={title} maxlength="128" required/>
        <label for="shared-target">{t('sharedTarget')}</label><input id="shared-target" bind:value={target} inputmode="numeric" pattern={'[0-9 ]{1,25}'} required/>
        <button class="primary" disabled={busy}>{t('sharedCreate')}</button>
      </form>
    {/if}
    <div class="stack">
      {#each goals as goal (goal.id)}
        {@const percent=progress(goal.total,goal.target)}
        <article class="row-detail shared-goal">
          <div class="between"><div><h3>{goal.title}</h3><p class="muted">{goal.owner} · {goal.contributions.length} {t('sharedMembers')}</p></div><strong class="accent">{percent}%</strong></div>
          <progress value={percent} max="100" aria-label={t('sharedProgress')}></progress>
          <p>{money(goal.total)} / {money(goal.target)}</p>
          <div class="stack">{#each goal.contributions as member}<div class="between"><span>{member.nickname}{member.mine?' · '+t('sharedYou'):''}</span><strong>{money(member.amount)}</strong></div>{/each}</div>
          {#if goal.joined}
            <form class="field-line" onsubmit={(event)=>{event.preventDefault();void execute('shared-contribute',{goal:goal.id,amount:contribution[goal.id]?.trim().replace(/\s/g,'')??'0'});}}>
              <label for={'contribution-'+goal.id}>{t('sharedContribution')}</label><input id={'contribution-'+goal.id} bind:value={contribution[goal.id]} inputmode="numeric" pattern={'[0-9 ]{1,25}'} required/>
              <button class="secondary" disabled={busy}>{t('save')}</button>
            </form>
          {:else}
            <button class="secondary" disabled={busy} onclick={()=>execute('shared-join',{goal:goal.id})}>{t('sharedRequest')}</button>
          {/if}
          {#if goal.mine}
            <form class="field-line" onsubmit={(event)=>{event.preventDefault();void execute('shared-invite',{goal:goal.id,invitee:invitees[goal.id]?.trim()??''});}}>
              <label for={'invite-'+goal.id}>{t('sharedInvitee')}</label><input id={'invite-'+goal.id} bind:value={invitees[goal.id]} minlength="3" maxlength="32" required/>
              <button class="secondary" disabled={busy}>{t('sharedInvite')}</button>
            </form>
          {/if}
        </article>
      {:else}<p class="muted">{busy?t('loading'):t('sharedEmpty')}</p>{/each}
    </div>
    {#if offset>0||more}<div class="actions">
      <button class="secondary" disabled={busy||offset===0} onclick={()=>load(Math.max(0,offset-40))}>{t('back')}</button>
      <button class="secondary" disabled={busy||!more} onclick={()=>load(offset+40)}>{t('continue')}</button>
    </div>{/if}
  {/if}
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
  {#if status}<p class="notice" role="status">{status}</p>{/if}
</section>

<style>
  .shared-goals{margin-top:16px;display:grid;gap:12px}
  .shared-goals h2{display:flex;align-items:center;gap:8px}
  .shared-goals .actions{margin:0}
  .shared-pending,.shared-goal,.shared-form{gap:10px}
  .shared-goal{display:grid;padding:14px}
  .shared-goal h3,.shared-goal p{margin:0}
  .shared-goal progress{width:100%}
</style>
