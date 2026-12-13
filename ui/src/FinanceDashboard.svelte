<script lang="ts">
  import { ArrowRight, Boxes, Clock3, Target, Wallet } from 'lucide-svelte';
  import { api, amount, date, duration, kinds, money, net, progress, signed, type Day, type Row, type Workspace } from './api';
  import type { FormSpec } from './forms';
  import Chart from './Chart.svelte';
  import QuickActions from './QuickActions.svelte';

  let { w, open, go }: {
    w: Workspace;
    open: (form: FormSpec) => void;
    go: (page: string) => void;
  } = $props();

  const metrics = [
    { id: 'capital', label: 'Капитал' },
    { id: 'income', label: 'Доходы' },
    { id: 'expense', label: 'Расходы' },
    { id: 'realized_trade', label: 'Перекуп' },
  ] as const;
  let metric = $state<typeof metrics[number]['id']>('capital');
  let period = $state(7);
  let rows = $state<Row[] | null>(null);
  let rowsError = $state(false);
  let timeline = $derived(w.days);
  let days = $derived(timeline.slice(-period));
  let totals = $derived(days.reduce((sum, day) => ({
    income: sum.income + amount(day.income),
    expense: sum.expense + amount(day.expense),
    profit: sum.profit + net(day),
  }), { income: 0n, expense: 0n, profit: 0n }));

  let goals = $derived(w.goals.filter(goal => !goal.archived && !goal.completed).slice(0, 3));
  let farm = $derived(w.farm.find(item => item.state === 'Running')
    ?? w.farm.find(item => item.state === 'Paused') ?? w.farm.find(item => item.state === 'Finished'));
  let startDay = $derived(days.at(0));
  let finishDay = $derived(days.at(-1));
  const dayLabel = (day: Day) => new Intl.DateTimeFormat('ru-RU', {
    day: 'numeric', month: 'short', timeZone: 'UTC',
  }).format(day.unix_day * 86_400_000);

  function movement(row: Row) {
    const direction = [3, 4, 11].includes(row.kind) ? -1n : [2, 5, 9].includes(row.kind) ? 1n : 0n;
    return direction ? signed(amount(row.amount) * direction) : money(row.amount);
  }

  $effect(() => {
    // Days refresh after local writes and cloud sync. The live farm timer keeps the same array.
    if (!timeline.length) return;
    let current = true;
    void api.history().then(entries => {
      if (current) { rows = entries.slice(0, 5); rowsError = false; }
    }).catch(() => {
      if (current) rowsError = true;
    });
    return () => { current = false; };
  });
</script>

<div class="finance-dashboard">
  <header class="dashboard-heading finance-heading">
    <div><h1>Финансовый центр</h1><p class="muted">{w.server} · {w.nickname || 'Твой профиль'}</p></div>
    <QuickActions {w} {open}/>
  </header>

  <dl class="glass finance-metrics" aria-label="Финансовые показатели">
    <div><dt>Общий капитал</dt><dd>{money(w.capital)}</dd></div>
    <div><dt>Доступно</dt><dd>{money(w.available)}</dd></div>
    <div><dt>Доходы за период</dt><dd class="positive">{money(totals.income)}</dd></div>
    <div><dt>Расходы за период</dt><dd>{money(totals.expense)}</dd></div>
    <div><dt>Чистая прибыль</dt><dd class:positive={totals.profit > 0n} class:negative={totals.profit < 0n}>{signed(totals.profit)}</dd></div>
  </dl>

  <div class="finance-analysis">
    <section class="glass finance-panel finance-chart">
      <div class="between chart-heading">
        <h2>Динамика финансов</h2>
        <div class="segment" role="group" aria-label="Период графика">
          {#each [7, 14, 30] as daysCount}
            <button class:active={period === daysCount} aria-pressed={period === daysCount} onclick={() => period = daysCount}>{daysCount} дн.</button>
          {/each}
        </div>
      </div>
      <div class="chart-metrics" role="group" aria-label="Показатель графика">
        {#each metrics as option (option.id)}
          <button class:active={metric === option.id} aria-pressed={metric === option.id} onclick={() => metric = option.id}>{option.label}</button>
        {/each}
      </div>
      <Chart {days} {metric}/>
      {#if startDay && finishDay}
        <div class="chart-range muted">
          <span>{dayLabel(startDay)}</span>
          <strong class="accent" aria-live="polite">{money(finishDay[metric])}</strong>
          <span>{dayLabel(finishDay)}</span>
        </div>
      {/if}
    </section>

    <div class="finance-insights">
      <section class="glass finance-panel">
        <div class="between"><h2><Boxes size={17}/> Перекуп и склад</h2><button class="text-button" aria-label="Открыть склад" onclick={() => go('stock')}><ArrowRight size={17}/></button></div>
        <dl class="finance-pairs">
          <div><dt>В товаре</dt><dd>{money(w.trade.in_stock)}</dd></div>
          <div><dt>На складе позиций</dt><dd>{w.stock.length}</dd></div>
          <div><dt>Прибыль от продаж</dt><dd class:positive={amount(w.trade.profit) > 0n} class:negative={amount(w.trade.profit) < 0n}>{signed(w.trade.profit)}</dd></div>
        </dl>
      </section>
      <section class="glass finance-panel">
        <div class="between"><h2><Clock3 size={17}/> Фарм</h2><button class="text-button" aria-label="Открыть фарм" onclick={() => go('farm')}><ArrowRight size={17}/></button></div>
        {#if farm}
          <p class="finance-farm-title"><span class="muted">{farm.state === 'Finished' ? 'Последняя сессия' : farm.state === 'Paused' ? 'На паузе' : 'Активная сессия'}</span> · {farm.title}</p>
          <dl class="finance-pairs">
            <div><dt>Время · заработок</dt><dd>{duration(farm.active_seconds)} · {signed(farm.net)}</dd></div>
            <div><dt>Заработок в час</dt><dd class="accent">{farm.hourly === null ? '—' : money(farm.hourly) + '/ч'}</dd></div>
          </dl>
        {:else}
          <p class="muted finance-empty">Здесь появится статистика первой сессии.</p>
        {/if}
      </section>
    </div>
  </div>

  <div class="finance-overview">
    <section class="glass finance-panel">
      <div class="between"><h2><Wallet size={17}/> Счета</h2><button class="text-button" aria-label="Все счета" onclick={() => go('accounts')}><ArrowRight size={17}/></button></div>
      <ul class="finance-list">
        {#each w.accounts.slice(0, 4) as account (account.id)}
          <li><span>{account.name}<small>{account.available ? 'Доступно' : 'В капитале'}</small></span><strong>{money(account.balance)}</strong></li>
        {:else}<li class="muted">Счетов пока нет.</li>{/each}
      </ul>
    </section>
    <section class="glass finance-panel">
      <div class="between"><h2><Target size={17}/> Приоритетные цели</h2><button class="text-button" aria-label="Все цели" onclick={() => go('goals')}><ArrowRight size={17}/></button></div>
      <ul class="finance-goals">
        {#each goals as goal (goal.id)}
          {@const percentage = progress(w.available, goal.price)}
          <li><div class="between"><span>{goal.name}</span><strong class="accent">{String(percentage).replace('.', ',')}%</strong></div>
            <progress value={percentage} max="100" aria-label={'Накоплено · ' + goal.name}></progress></li>
        {:else}<li class="muted finance-empty">Активных целей пока нет.</li>{/each}
      </ul>
    </section>
    <section class="glass finance-panel finance-recent">
      <div class="between"><h2>Последние операции</h2><button class="text-button" aria-label="Открыть историю" onclick={() => go('history')}><ArrowRight size={17}/></button></div>
      {#if rowsError}<p class="muted finance-empty">Не удалось загрузить историю.</p>
      {:else if rows === null}<p class="muted finance-empty">Загрузка операций…</p>
      {:else}
        <ul class="finance-list">
          {#each rows as row (row.id)}
            <li><span>{row.category || kinds[row.kind]}<small>{kinds[row.kind]} · {date(row.date)}</small></span><strong>{movement(row)}</strong></li>
          {:else}<li class="muted">Операций пока нет.</li>{/each}
        </ul>
      {/if}
    </section>
  </div>
</div>
