<script lang="ts">
  import { ArrowDownLeft, ArrowLeftRight, ArrowRight, ArrowUpRight, CircleHelp, Gamepad2, PackagePlus, Plus, Timer, Wallet } from 'lucide-svelte';
  import { api, amount, date, duration, money, net, progress, signed, type Workspace } from './api';
  import { entry, reconcile, startFarm, stock, type FormSpec } from './forms';
  import Chart from './Chart.svelte';
  let { w, open, go, onMode }: {w:Workspace;open:(form:FormSpec)=>void;go:(page:string)=>void;onMode:(value:boolean)=>void}=$props();
  let skipHint=$state(false);
  let farm=$derived(w.farm.find(s=>s.state==='Running')??w.farm.find(s=>s.state==='Paused'));
  let goal=$derived(w.goals.find(g=>g.main&&!g.archived&&!g.completed));
  let today=$derived(net(w.days.at(-1)));
  let percentage=$derived(goal?progress(w.available,goal.price):0);
  let stale=$derived(!w.lastReconciliation||Date.now()/1000-w.lastReconciliation>86400);
</script>
<header class="dashboard-heading">
  <div><h1>Добро пожаловать{w.nickname?', '+w.nickname:''}</h1>
    <p class="game-status" class:positive={w.game}><span class="status-dot"></span>{w.game?'GTA запущена · игровой режим активен':'GTA не запущена'}</p></div>
  <div class="segment" aria-label="Режим главной"><button class:active={!w.advanced} aria-pressed={!w.advanced} onclick={()=>onMode(false)}>Простой</button><button class:active={w.advanced} aria-pressed={w.advanced} onclick={()=>onMode(true)}>Расширенный</button></div>
</header>
<div class="dashboard-grid">
  <section class="glass card balance-card">
    <p class="muted">Доступно для покупок</p>
    <strong class="display-money">{money(w.available)}</strong>
    <div class="balance-foot"><strong class:negative={today<0n} class:positive={today>=0n}>{signed(today)} сегодня</strong>
      <div class="balance-check"><small class="muted">{w.lastReconciliation?'Сверено · '+date(w.lastReconciliation):''}</small><button class="secondary" onclick={()=>open(reconcile(w))}>Сверить баланс</button></div>
    </div>
  </section>
  <section class="glass card session-card">
    <p class="muted"><Gamepad2 size={17}/> Игровая сессия</p>
    <h2>{farm?.title??'Готов к фарму?'}</h2>
    <p class:positive={farm?.state==='Running'} class="muted">{farm?duration(farm.active_seconds)+' · '+money(farm.net):'Запусти таймер и следи за заработком'}</p>
    <button class="primary full" onclick={()=>farm?go('farm'):open(startFarm(w))}>{farm?'Открыть фарм':'Начать фарм'}</button>
  </section>
  <section class="quick-actions"><h2>Быстрые действия</h2><div class="quick-row">
    <button class="primary" onclick={()=>open(entry(w,'income'))}><ArrowDownLeft size={17}/> Доход</button>
    <button class="secondary" onclick={()=>open(entry(w,'expense'))}><ArrowUpRight size={17}/> Расход</button>
    <button class="secondary" onclick={()=>open(stock(w,false))}><PackagePlus size={17}/> Покупка</button>
    <button class="secondary" onclick={()=>open(stock(w,true))}><Plus size={17}/> Продажа</button>
  </div></section>
  <section class="glass card goal-card">
    <p class="muted">Главная цель</p>
    <h2>{goal?.name??'Место для первой цели'}</h2>
    {#if goal}
      <p class="muted">Осталось {money(amount(goal.price)>amount(w.available)?amount(goal.price)-amount(w.available):0n)}</p>
      <progress value={percentage} max="100" aria-label="Накоплено"></progress>
      <div class="between"><strong class="accent">{String(percentage).replace('.',',')}% накоплено</strong><button class="text-button" onclick={()=>go('goals')}>Все цели <ArrowRight size={15}/></button></div>
    {:else}
      <p class="muted">Задай сумму и наблюдай, как растёт прогресс.</p><button class="secondary" onclick={()=>go('goals')}>Открыть цели <ArrowRight size={16}/></button>
    {/if}
  </section>
  {#if stale&&!skipHint}
  <section class="glass card helper-card">
    <p class="accent"><CircleHelp size={17}/> Помощник</p><h3>{w.lastReconciliation?'Пора сверить баланс':'Баланс ещё не сверялся'}</h3>
    <p class="muted">Сравните сумму в NEXORA с балансом в игре.</p>
    <div class="two"><button class="secondary" onclick={()=>open(reconcile(w))}>Сверить</button><button class="secondary" onclick={()=>skipHint=true}>Позже</button></div>
  </section>
  {/if}
</div>
{#if w.advanced}
  <section class="glass card expanded"><div class="between"><h2>Капитал</h2><strong>{money(w.capital)}</strong></div>
    <Chart days={w.days} metric="capital" />
    <div class="actions"><button class="secondary" onclick={()=>open(entry(w,'transfer'))}><ArrowLeftRight size={16}/> Перевод</button>
    <button class="secondary" onclick={()=>go('accounts')}><Wallet size={16}/> Счета</button></div>
  </section>
{/if}
<button class="text-button dashboard-shortcut" onclick={()=>api.native('quick')}><kbd>Alt + N</kbd> Быстрое меню поверх игры</button>
