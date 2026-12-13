<script lang="ts">
  import { ChevronRight, Clock3, Gamepad2, Target, Wallet } from 'lucide-svelte';
  import { amount, date, duration, money, net, progress, signed, type Workspace } from './api';
  import { finishFarm, reconcile, startFarm, type FormSpec } from './forms';
  import QuickActions from './QuickActions.svelte';

  let { w, open, go, run }: {
    w: Workspace;
    open: (form: FormSpec) => void;
    go: (page: string) => void;
    run: (action: string, data: Record<string, unknown>) => Promise<void>;
  } = $props();

  let farm = $derived(w.farm.find(item => item.state === 'Running') ?? w.farm.find(item => item.state === 'Paused'));
  let goal = $derived(w.goals.find(item => item.main && !item.archived && !item.completed));
  let today = $derived(net(w.days.at(-1)));
  let percentage = $derived(goal ? progress(w.available, goal.price) : 0);
  let lastCheck = $derived(w.lastReconciliation
    ? 'Сверено ' + date(w.lastReconciliation)
    : 'Баланс ещё не сверялся');
</script>

<div class="simple-dashboard">
  <header class="dashboard-heading simple-heading">
    <div>
      <h1>Привет{w.nickname ? ', ' + w.nickname : ''}!</h1>
      {#if w.game}<p class="game-status positive"><span class="status-dot"></span> GTA запущена</p>{/if}
    </div>
    <span class="simple-server" title="Игровой сервер"><Gamepad2 size={16}/> {w.server}</span>
  </header>

  <section class="glass simple-balance" aria-label="Доступный баланс">
    <p class="balance-label"><Wallet size={17}/> Доступно для покупок</p>
    <strong class="display-money">{money(w.available)}</strong>
    <div class="balance-foot">
      <p class:negative={today < 0n} class:positive={today > 0n} class:muted={today === 0n}>{signed(today)} сегодня</p>
      <button class="secondary" title={lastCheck} onclick={() => open(reconcile(w))}>Сверить баланс</button>
    </div>
  </section>

  <QuickActions {w} {open} simple />

  <div class="simple-pair">
    <section class="glass simple-card">
      <p class="panel-label"><Target size={16}/> Главная цель</p>
      {#if goal}
        <div class="between">
          <h2>{goal.name}</h2>
          <button class="icon-button" title="Открыть цели" aria-label="Открыть цели" onclick={() => go('goals')}><ChevronRight size={17}/></button>
        </div>
        <strong class="goal-percentage accent">{String(percentage).replace('.', ',')}%</strong>
        <progress value={percentage} max="100" aria-label="Накоплено"></progress>
        <small class="muted">Осталось {money(amount(goal.price) > amount(w.available) ? amount(goal.price) - amount(w.available) : 0n)}</small>
      {:else}
        <h2>Добавь главную цель</h2>
        <button class="secondary simple-card-action" onclick={() => go('goals')}>Открыть цели</button>
      {/if}
    </section>

    <section class="glass simple-card session-summary">
      <p class="panel-label"><Clock3 size={16}/> Игровая сессия</p>
      <h2>{farm?.title ?? 'Готов к фарму?'}</h2>
      {#if farm}
        {#if farm.needsConfirmation}
          <p class="muted">Нужно подтвердить время сессии.</p>
          <button class="primary full simple-card-action" onclick={() => go('farm')}>Открыть фарм</button>
        {:else}
          <p class:positive={farm.state === 'Running'} class:muted={farm.state === 'Paused'}>{duration(farm.active_seconds)} · {signed(farm.net)}</p>
          {@const active = farm}
          <div class="two simple-card-action">
            <button class="secondary" onclick={() => run('farm-state', { id: active.id, state: active.state === 'Running' ? 1 : 0 })}>{active.state === 'Running' ? 'Пауза' : 'Продолжить'}</button>
            <button class="primary" onclick={() => open(finishFarm(w, active))}>Завершить</button>
          </div>
        {/if}
      {:else}
        <button class="primary full simple-card-action" onclick={() => open(startFarm(w))}>Начать фарм</button>
      {/if}
    </section>
  </div>
</div>
