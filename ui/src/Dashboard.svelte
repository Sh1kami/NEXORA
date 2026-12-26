<script lang="ts">
  import { tick } from 'svelte';
  import { ChevronDown, ChevronRight, Clock3, Gamepad2, Target, Wallet, ArrowDownLeft, ArrowUpRight } from 'lucide-svelte';
  import { api, amount, date, duration, money, net, progress, signed, type Workspace } from './api';
  import { finishFarm, reconcile, startFarm, jobLabel, farmEntry, goal as goalForm, type FormSpec } from './forms';
  import {farmText, canCapture, hasResourceCounters} from './farm-mode';
  import QuickActions from './QuickActions.svelte';
  import PhotoPreview from './PhotoPreview.svelte';
  import { tr, type Locale } from './i18n';
  import {friendly,type FriendlyAction} from './friendly-actions';

  let { w, open, go, run, locale }: {
    w: Workspace;
    locale: Locale;
    open: (form: FormSpec) => void;
    go: (page: string) => void;
    run: (action: string, data: Record<string, unknown>) => Promise<void>;
  } = $props();
  const t=(key:string)=>tr(locale,key);
  const f=(key:FriendlyAction)=>friendly(locale,key);
  async function openServerSettings(){
    go('settings');
    await tick();
    const chooser=document.getElementById('settings-server');
    if(chooser instanceof HTMLSelectElement){chooser.focus({preventScroll:true});chooser.scrollIntoView({block:'nearest',behavior:'auto'});}
  }

  let farm = $derived(w.farm.find(item => item.state === 'Running') ?? w.farm.find(item => item.state === 'Paused'));
  let lastFarm = $derived(w.farm.find(item => item.state === 'Finished'));
  let goal = $derived(w.goals.find(item => item.main && !item.archived && !item.completed));
  let today = $derived(net(w.days.at(-1)));
  let percentage = $derived(goal ? progress(w.available, goal.price) : 0);
  let lastCheck = $derived(w.lastReconciliation
    ? t('reconciled') + ' ' + date(w.lastReconciliation,locale)
    : t('unreconciled'));
  let balanceText=$state<HTMLElement>();
  let goalBar=$state<HTMLElement>();
  let previousAmount:bigint|undefined;
  let previousGoal:{id:string;percentage:number}|undefined;
  function createMainGoal(){const spec=goalForm(w);open({...spec,values:{...spec.values,enabled:true}}); }
  function animate(node:HTMLElement|undefined,frames:Keyframe[],duration:number){
    const root=document.documentElement;
    if(root.dataset.fx==='on'&&root.dataset.effects!=='minimal'&&root.dataset.glassIdle!=='1'&&!document.hidden&&
      !(root.dataset.glassAdaptive==='1'&&root.dataset.glassGame==='1')&&!matchMedia('(prefers-reduced-motion: reduce)').matches&&!root.classList.contains('reduce-motion'))
      node?.animate(frames,{duration,easing:'ease-out'});
  }
  $effect(()=>{
    const balance=amount(w.available);
    if(previousAmount!==undefined&&previousAmount!==balance)
      animate(balanceText,[{opacity:.72,transform:'translateY(2px)'},{opacity:1,transform:'none'}],230);
    previousAmount=balance;
  });
  $effect(()=>{
    if(!goal){previousGoal=undefined;return;}
    if(previousGoal?.id===goal.id&&Math.floor(previousGoal.percentage/25)<Math.floor(percentage/25))
      animate(goalBar,[{filter:'brightness(1.45)'},{filter:'brightness(1)'}],420);
    previousGoal={id:goal.id,percentage};
  });
</script>

<div class="simple-dashboard">
  <header class="dashboard-heading simple-heading">
    <div>
      <h1>{t('hello')}{w.nickname ? ', ' + w.nickname : ''}!</h1>
      <p class="game-status" class:positive={w.game}><span class="status-dot"></span> {t(w.game?'gtaRunning':'gtaStopped')}</p>
    </div>
    <div class="simple-tools"><button type="button" class="simple-server" title={t('server')} aria-label={t('server')+': '+w.server} onclick={openServerSettings}><Gamepad2 size={16} aria-hidden="true"/> {w.server}<ChevronDown size={13} aria-hidden="true"/></button>
      <button class="text-button simple-quick-link" title={t('quickMenu')} aria-label={f('quickMenu')+' · '+t('quickMenu')} onclick={()=>api.native('quick')}><span>{f('quickMenu')}</span><kbd>Alt + N</kbd></button></div>
  </header>

  <div class="simple-overview">
    <section class="glass simple-balance" aria-label={t('available')}>
      <div class="between simple-balance-heading">
        <p class="balance-label" title={t('simpleBalanceHint')}><span class="hero-wallet"><Wallet size={17}/></span> {t('simpleBalance')}</p>
        <button class="text-button" title={f('accountsLink')} onclick={()=>go('accounts')}>{f('accountsLink')} <ChevronRight size={15} aria-hidden="true"/></button>
      </div>
      <strong class="display-money" bind:this={balanceText}>{money(w.available,locale)}</strong>
      <small class="muted simple-balance-source">{f('balanceSource')}</small>
      <div class="balance-foot">
        <p class="balance-change" class:negative={today < 0n} class:positive={today > 0n} class:muted={today === 0n}><strong>{signed(today,locale)}</strong> <span>{t('today')}</span></p>
        <div class="balance-updated"><small class="muted">{lastCheck}</small><button class="secondary" title={f('balanceCheckHint')} onclick={() => open(reconcile(w))}>{t('simpleCheckBalance')}</button></div>
      </div>
    </section>
    <section class="simple-action-panel" aria-label={t('quickActions')}><div class="simple-action-heading"><h2>{t('simpleRecord')}</h2><button class="text-button" onclick={()=>go('history')}>{t('simpleAllTransactions')} <ChevronRight size={15}/></button></div><QuickActions {w} {open} {locale} simple /></section>
  </div>

  <div class="simple-pair">
    <section class="glass simple-card simple-goal">
      <div class="simple-card-heading">
        <p class="panel-label"><Target size={16}/> {t('mainGoal')}</p>
        <button class="text-button" title={t('openGoals')} onclick={() => go('goals')}>{t('simpleGoalsLink')} <ChevronRight size={15} aria-hidden="true"/></button>
      </div>
      {#if goal}
        <div class="simple-goal-content">
          <div class="simple-goal-detail">
            <h2>{goal.name}</h2>
            <strong class="goal-percentage accent">{percentage.toLocaleString(locale)}%</strong>
            <div class="goal-track" bind:this={goalBar}><span role="progressbar" aria-label={t('savedForGoal')} aria-valuenow={percentage}
              aria-valuemin="0" aria-valuemax="100" style:--progress={percentage+'%'}></span></div>
            <small class="muted">{t('goalRemaining')} {money(amount(goal.price) > amount(w.available) ? amount(goal.price) - amount(w.available) : 0n,locale)}</small>
          </div>
          <PhotoPreview entity="goal" id={goal.id} category={goal.category||goal.name}/>
        </div>
      {:else}
        <h2>{t('addMainGoal')}</h2>
        <small class="muted">{f(w.goals.some(item=>!item.archived&&!item.completed)?'goalExistingHint':'goalEmptyHint')}</small>
        <button class="primary simple-card-action" onclick={createMainGoal}>{t('simpleCreateGoal')}</button>
      {/if}
    </section>

    <section class="glass simple-card session-summary" class:session-running={farm?.state==='Running'}>
      <div class="simple-card-heading">
        <p class="panel-label"><Clock3 size={16}/> {t('gameSession')}</p>
        {#if farm}<span class="simple-session-status" class:positive={farm.state==='Running'} class:muted={farm.state==='Paused'}><span class="status-dot session-state" aria-hidden="true"></span>{f(farm.state==='Running'?'farmRunning':'farmPaused')}</span>{/if}
      </div>
      <h2>{farm?jobLabel(locale,farm.title):t(w.game?'readyToFarm':lastFarm?'lastSession':'farmLater')}</h2>
      {#if farm}
        {#if farm.needsConfirmation}
          <p class="muted">{t('confirmSession')}</p>
          <button class="primary full simple-card-action" onclick={() => go('farm')}>{t('openFarm')}</button>
        {:else}
          <p class="time-values session-values">
            <span class:positive={farm.state === 'Running'} class:muted={farm.state === 'Paused'}>{duration(farm.active_seconds)}</span>
            <span class:positive={amount(farm.net)>0n} class:negative={amount(farm.net)<0n} class:muted={amount(farm.net)===0n}>{signed(farm.net,locale)}</span>
            {#if farm.hourly!==null}<span class="muted">{money(farm.hourly,locale)}/{t('hour')}</span>{/if}
          </p>
          {@const active = farm}
          <div class="between"><small class="muted">{farmText(locale,canCapture(active.title)?'available':'manual')}</small>
            {#if hasResourceCounters(active.title)}<button class="text-button" onclick={()=>go('farm')}>{farmText(locale,'resourceOpen')}</button>{/if}
          </div>
          <div class="actions simple-farm-money">
            <button class="text-button" onclick={()=>open(farmEntry(w,active,'income'))}><ArrowDownLeft size={15}/> {farmText(locale,'income')}</button>
            <button class="text-button" onclick={()=>open(farmEntry(w,active,'expense'))}><ArrowUpRight size={15}/> {farmText(locale,'expense')}</button>
          </div>
          <div class="two simple-card-action">
            <button class="secondary" onclick={() => run('farm-state', { id: active.id, state: active.state === 'Running' ? 1 : 0 })}>{f(active.state === 'Running' ? 'pauseSession' : 'resumeSession')}</button>
            <button class="primary" onclick={() => open(finishFarm(w, active))}>{f('finishSession')}</button>
          </div>
        {/if}
      {:else}
        {#if lastFarm}<p class="muted">{jobLabel(locale,lastFarm.title)} · {signed(lastFarm.net,locale)}</p>
        {:else}<small class="muted">{f('farmStartHint')}</small>{/if}
        <button class="primary full simple-card-action" onclick={() => open(startFarm(w))}>{t('startFarm')}</button>
      {/if}
    </section>
  </div>
</div>


<style>
  .simple-balance-heading{flex-wrap:wrap;gap:5px;min-width:0}
  .simple-balance-heading .text-button{font-size:.84rem;padding:3px 5px;min-height:26px;gap:3px}
  .simple-balance-source{font-size:.8rem;line-height:1.3}
  .simple-session-status{display:flex;align-items:center;gap:5px;font-size:.77rem;font-weight:550;line-height:1.25}
  .simple-quick-link{gap:6px;flex-wrap:wrap}
</style>
