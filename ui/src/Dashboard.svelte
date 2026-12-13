<script lang="ts">
  import { ChevronRight, Clock3, Gamepad2, Target, Wallet } from 'lucide-svelte';
  import { api, amount, date, duration, money, net, progress, signed, type Workspace } from './api';
  import { finishFarm, reconcile, startFarm, type FormSpec } from './forms';
  import QuickActions from './QuickActions.svelte';
  import PhotoPreview from './PhotoPreview.svelte';

  let { w, open, go, run }: {
    w: Workspace;
    open: (form: FormSpec) => void;
    go: (page: string) => void;
    run: (action: string, data: Record<string, unknown>) => Promise<void>;
  } = $props();

  let farm = $derived(w.farm.find(item => item.state === 'Running') ?? w.farm.find(item => item.state === 'Paused'));
  let lastFarm = $derived(w.farm.find(item => item.state === 'Finished'));
  let goal = $derived(w.goals.find(item => item.main && !item.archived && !item.completed));
  let today = $derived(net(w.days.at(-1)));
  let percentage = $derived(goal ? progress(w.available, goal.price) : 0);
  let lastCheck = $derived(w.lastReconciliation
    ? 'Сверено ' + date(w.lastReconciliation)
    : 'Баланс ещё не сверялся');
  let balanceText=$state<HTMLElement>();
  let goalBar=$state<HTMLElement>();
  let previousAmount:bigint|undefined;
  let previousGoal:{id:string;percentage:number}|undefined;
  function animate(node:HTMLElement|undefined,frames:Keyframe[],duration:number){
    if(!matchMedia('(prefers-reduced-motion: reduce)').matches&&!document.documentElement.classList.contains('reduce-motion'))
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
      <h1>Привет{w.nickname ? ', ' + w.nickname : ''}!</h1>
      <p class="game-status" class:positive={w.game}><span class="status-dot"></span> {w.game?'GTA запущена':'GTA не запущена'}</p>
    </div>
    <div class="simple-tools"><span class="simple-server" title="Игровой сервер"><Gamepad2 size={16}/> {w.server}</span>
      <button class="text-button" title="Быстрое меню поверх игры" aria-label="Быстрое меню поверх игры" onclick={()=>api.native('quick')}><kbd>Alt + N</kbd></button></div>
  </header>

  <section class="glass simple-balance" aria-label="Доступный баланс">
    <p class="balance-label"><Wallet size={17}/> Доступно для покупок</p>
    <strong class="display-money" bind:this={balanceText}>{money(w.available)}</strong>
    <div class="balance-foot">
      <p class:negative={today < 0n} class:positive={today > 0n} class:muted={today === 0n}>{signed(today)} сегодня</p>
      <div class="balance-updated">{#if w.lastReconciliation}<small class="muted">{lastCheck}</small>{/if}<button class="secondary" title={lastCheck} onclick={() => open(reconcile(w))}>Сверить баланс</button></div>
    </div>
  </section>

  <QuickActions {w} {open} simple />

  <div class="simple-pair">
    <section class="glass simple-card simple-goal">
      <p class="panel-label"><Target size={16}/> Главная цель</p>
      {#if goal}
        <div class="between">
          <h2>{goal.name}</h2><PhotoPreview entity="goal" id={goal.id} category={goal.category||goal.name}/>
          <button class="icon-button" title="Открыть цели" aria-label="Открыть цели" onclick={() => go('goals')}><ChevronRight size={17}/></button>
        </div>
        <strong class="goal-percentage accent">{String(percentage).replace('.', ',')}%</strong>
        <div class="goal-track" bind:this={goalBar}><span role="progressbar" aria-label="Накоплено" aria-valuenow={percentage}
          aria-valuemin="0" aria-valuemax="100" style:--progress={percentage+'%'}></span></div>
        <small class="muted">Осталось {money(amount(goal.price) > amount(w.available) ? amount(goal.price) - amount(w.available) : 0n)}</small>
      {:else}
        <h2>Добавь главную цель</h2>
        <button class="secondary simple-card-action" onclick={() => go('goals')}>Открыть цели</button>
      {/if}
    </section>

    <section class="glass simple-card session-summary" class:session-running={farm?.state==='Running'}>
      <p class="panel-label"><Clock3 size={16}/> Игровая сессия</p>
      <h2>{farm?.title ?? (w.game?'Готов к фарму?':lastFarm?'Последняя сессия':'Фарм по готовности')}</h2>
      {#if farm}
        {#if farm.needsConfirmation}
          <p class="muted">Нужно подтвердить время сессии.</p>
          <button class="primary full simple-card-action" onclick={() => go('farm')}>Открыть фарм</button>
        {:else}
          <p class="time-values" class:positive={farm.state === 'Running'} class:muted={farm.state === 'Paused'}>{duration(farm.active_seconds)} · {signed(farm.net)}{#if farm.hourly!==null} · {money(farm.hourly)}/ч{/if}</p>
          {@const active = farm}
          <div class="two simple-card-action">
            <button class="secondary" onclick={() => run('farm-state', { id: active.id, state: active.state === 'Running' ? 1 : 0 })}>{active.state === 'Running' ? 'Пауза' : 'Продолжить'}</button>
            <button class="primary" onclick={() => open(finishFarm(w, active))}>Завершить</button>
          </div>
        {/if}
      {:else}
        {#if lastFarm}<p class="muted">{lastFarm.title} · {signed(lastFarm.net)}</p>{/if}
        <button class="primary full simple-card-action" onclick={() => open(startFarm(w))}>Начать фарм</button>
      {/if}
    </section>
  </div>
</div>
