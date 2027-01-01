<script lang="ts">
  import { ArrowDownLeft, ArrowLeftRight, ArrowRight, ArrowUpRight, Banknote, Boxes, Clock3, Landmark, PackagePlus, PiggyBank, Shield, Tag, Target, Wallet } from 'lucide-svelte';
  import { api, amount, duration, kinds, message, money, net, progress, signed, type Day, type Row, type Workspace } from './api';
  import {jobLabel,type FormSpec} from './forms';
  import Chart from './Chart.svelte';
  import QuickActions from './QuickActions.svelte';
  import PhotoPreview from './PhotoPreview.svelte';
  import { parseChartDay, utcToday, type ChartMetric, type ChartPeriod } from './chart';
  import { localeTag, type Locale } from './i18n';
  import { uiText } from './ui-text';
  import {friendly,type FriendlyAction} from './friendly-actions';

  let { w, locale, open, go }: {
    w: Workspace;
    locale:Locale;
    open: (form: FormSpec) => void;
    go: (page: string) => void;
  } = $props();
  const t=(text:string)=>uiText(locale,text);
  const f=(key:FriendlyAction)=>friendly(locale,key);

  const metrics = [
    { id: 'capital', label: 'Капитал' },
    { id: 'income', label: 'Доходы' },
    { id: 'expense', label: 'Расходы' },
    { id: 'realized_trade', label: 'Перекуп' },
    { id: 'profit', label: 'Чистая прибыль' },
  ] as const;
  const periods: { id:ChartPeriod; label:string }[] = [
    { id:'today', label:'Сегодня' }, { id:'7', label:'7 дн.' }, { id:'14', label:'14 дн.' },
    { id:'30', label:'30 дн.' }, { id:'all', label:'Всё время' }, { id:'custom', label:'Свой' },
  ];
  let metric = $state<ChartMetric>('capital');
  let period = $state<ChartPeriod>('7');
  let from = $state('');
  let to = $state('');
  let rangeDays = $state<Day[]>([]);
  let rangeError = $state('');
  let loading = $state(false);
  let rows = $state<Row[] | null>(null);
  let rowsError = $state(false);
  let operation=$state<Row|null>(null);
  let operationDialog=$state<HTMLDialogElement>();
  let timeline = $derived(w.days);
  let count = $derived(period==='today'?1:Number(period));
  let days = $derived(period==='all'||period==='custom'?rangeDays:
    period==='30'&&rangeDays.length>=30?rangeDays.slice(-30):timeline.slice(-count));
  const sumDays = (items:Day[]) => items.reduce((sum, day) => ({
    income: sum.income + amount(day.income),
    expense: sum.expense + amount(day.expense),
    profit: sum.profit + net(day),
  }), { income:0n, expense:0n, profit:0n });
  let totals = $derived(sumDays(days));
  let periodPending = $derived(['all','custom','30'].includes(period)
    && (loading || Boolean(rangeError) || (period==='custom'&&(!from||!to))));
  let previous = $derived.by(()=>{
    if(!Number.isFinite(count))return null;
    const source=period==='30'?rangeDays:timeline;
    const last=source.slice(-count*2,-count);
    return last.length===count&&last.some(day=>amount(day.income)!==0n||amount(day.expense)!==0n||net(day)!==0n)
      ?sumDays(last):null;
  });

  let goals = $derived(w.goals.filter(goal => !goal.archived && !goal.completed).slice(0, 3));
  let farm = $derived(w.farm.find(item => item.state === 'Running')
    ?? w.farm.find(item => item.state === 'Paused') ?? w.farm.find(item => item.state === 'Finished'));
  let realizedCost=$derived(amount(w.trade.revenue)-amount(w.trade.commission)-amount(w.trade.profit));
  let roi=$derived(realizedCost>0n?Number(amount(w.trade.profit)*1000n/realizedCost)/10:null);
  let rowDate = $derived(new Intl.DateTimeFormat(localeTag[locale],{day:'numeric',month:'short',hour:'2-digit',minute:'2-digit'}));
  const movementIcon = (row:Row) => row.kind===2?ArrowDownLeft:row.kind===3?ArrowUpRight:row.kind===4?PackagePlus:row.kind===5?Tag:ArrowLeftRight;
  const direction = (row:Row) => [3,4,11].includes(row.kind)?-1:[2,5,9].includes(row.kind)?1:0;
  const accountIcon = (id:string,name:string,available:boolean) =>
    w.deposits.some(item=>item.account===id)?PiggyBank:!available?Shield:/налич/i.test(name)?Banknote:/банк/i.test(name)?Landmark:Wallet;

  function movement(row: Row) {
    const sign = direction(row);
    return sign ? signed(amount(row.amount) * BigInt(sign)) : money(row.amount);
  }

  $effect(()=>{
    if(!timeline.length || !['all','custom','30'].includes(period))return;
    const first=period==='custom'?parseChartDay(from):period==='all'?0:utcToday()-59;
    const last=period==='custom'?parseChartDay(to):utcToday();
    rangeDays=[];
    rangeError='';
    if(!Number.isFinite(first)||!Number.isFinite(last)||first<0)return;
    if(first>last||last>utcToday()||last-first>36525&&first!==0){rangeError=t('Проверьте даты выбранного периода.');return;}
    let current=true;
    loading=true;
    void api.action<{days:Day[]}>('analytics',{from:first,to:last})
      .then(result=>{if(current)rangeDays=result.days})
      .catch(cause=>{if(current)rangeError=message(cause)})
      .finally(()=>{if(current)loading=false});
    return ()=>{current=false;loading=false;};
  });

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
    <div class="finance-heading-copy"><h1>{t("Финансовый центр")}</h1><p class="muted">{w.server} · {w.nickname || t('Твой профиль')}</p>
      <div class="rose-hero-balance">
        <span>{t("Общий баланс")}</span>
        <strong>{money(w.available)}</strong>
        <small>{f('balanceSource')}</small>
      </div>
    </div>
    <QuickActions {w} {open} {locale}/>
  </header>

  <div class="finance-period-controls">
    <div class="finance-period-heading">
      <small class="muted">{t("Период показателей и графика")}</small>
      <div class="segment" role="group" aria-label={t("Период показателей и графика")}>
        {#each periods as option (option.id)}
          <button class:active={period === option.id} aria-pressed={period === option.id} onclick={() => period = option.id}>{option.id==='custom'?f('customDates'):t(option.label)}</button>
        {/each}
      </div>
    </div>
    {#if period==='custom'}
      <div class="chart-dates"><label>{t("С")} <input type="date" bind:value={from}/></label><label>{t("По")} <input type="date" bind:value={to}/></label></div>
    {/if}
  </div>

  <dl class="glass finance-metrics" aria-label={t("Финансовые показатели")} aria-busy={loading}>
    <div class="finance-balance-metric"><dt>{t("Общий баланс")}</dt><dd>{money(w.available)}</dd><small class="muted metric-context">{f('balanceSource')}</small></div>
    <div title={t("Проводки дохода за выбранный период")}><dt>{t("Доходы за период")}</dt><dd class="positive">{periodPending?'—':money(totals.income)}</dd>{#if !periodPending}{@render delta(totals.income,previous?.income)}{/if}</div>
    <div title={t("Обычные расходы и покупки целей. Расходы сделок учтены в их результате.")}><dt>{t("Расходы за период")}</dt><dd>{periodPending?'—':money(totals.expense)}</dd>{#if !periodPending}{@render delta(totals.expense,previous?.expense,true)}{/if}</div>
    <div title={t("Доходы минус расходы, плюс проценты и чистый результат перекупа")}><dt>{t("Чистая прибыль")}</dt><dd class:positive={!periodPending&&totals.profit > 0n} class:negative={!periodPending&&totals.profit < 0n}>{periodPending?'—':signed(totals.profit)}</dd>{#if !periodPending}{@render delta(totals.profit,previous?.profit)}{/if}</div>
  </dl>

  <div class="finance-analysis">
    <section class="glass finance-panel finance-chart">
      <div class="between chart-heading">
        <h2>{t("Динамика финансов")}</h2>
       </div>
      <div class="chart-metrics" role="group" aria-label={t("Показатель графика")}>
        {#each metrics as option (option.id)}
          <button class:active={metric === option.id} aria-pressed={metric === option.id} onclick={() => metric = option.id}>{option.id==='realized_trade'?f('tradeProfit'):t(option.label)}</button>
        {/each}
      </div>
       {#if rangeError&&['all','custom','30'].includes(period)}<p class="notice error" role="alert">{rangeError}</p>
      {:else if loading&&!days.length}<p class="chart-empty muted" role="status">{t("Загружаем операции…")}</p>
      {:else if period==='custom'&&(!from||!to)}<p class="chart-empty muted">{t("Выбери начало и конец периода.")}</p>
      {:else}<Chart {days} {metric} {locale} interactive/>{/if}
    </section>

    <div class="finance-insights">
      <section class="glass finance-panel">
        <div class="between"><h2><Boxes size={17}/> {t("Перекуп и склад")}</h2><button class="text-button destination-link" title={t("Открыть перекуп")} onclick={() => go('trade')}>{f('openTrade')} <ArrowRight size={15} aria-hidden="true"/></button></div>
        <dl class="finance-pairs">
          <div><dt>{f('investedStock')}</dt><dd>{money(w.trade.in_stock)}</dd></div>
          <div><dt>{t("На складе позиций")}</dt><dd>{w.stock.length}</dd></div>
          <div><dt>{t("Прибыль от продаж")}</dt><dd class:positive={amount(w.trade.profit) > 0n} class:negative={amount(w.trade.profit) < 0n}>{signed(w.trade.profit)}</dd></div>
          <div><dt>{t("Убытки")}</dt><dd class:negative={amount(w.trade.losses)>0n}>{money(w.trade.losses)}</dd></div>
          {#if roi!==null}<div title={t("Чистая прибыль относительно себестоимости проданных товаров")}><dt>{t("Рентабельность")}</dt><dd>{roi.toLocaleString(localeTag[locale],{maximumFractionDigits:1})}%</dd></div>{/if}
        </dl>
      </section>
      <section class="glass finance-panel">
        <div class="between"><h2><Clock3 size={17}/> {t("Фарм")}</h2><button class="text-button destination-link" title={t("Открыть фарм")} onclick={() => go('farm')}>{f('openFarm')} <ArrowRight size={15} aria-hidden="true"/></button></div>
        {#if farm}
          <p class="finance-farm-title"><span class="muted">{t(farm.state === 'Finished' ? 'Последняя сессия' : farm.state === 'Paused' ? 'На паузе' : 'Активная сессия')}</span> · {jobLabel(locale,farm.title)}</p>
          <dl class="finance-pairs">
            <div><dt>{t("Время · чистый итог")}</dt><dd>{duration(farm.active_seconds)} · {signed(farm.net)}</dd></div>
            {#if amount(farm.expense)>0n}<div><dt>{t("Доходы · расходы")}</dt><dd>{money(farm.income)} · {money(farm.expense)}</dd></div>{/if}
            <div><dt>{t("Заработок в час")}</dt><dd class="accent">{farm.hourly === null ? '—' : money(farm.hourly) + '/' + t('ч')}</dd></div>
          </dl>
        {:else}
          <p class="muted finance-empty">{t("Здесь появится статистика первой сессии.")}</p>
        {/if}
      </section>
    </div>
  </div>

  <div class="finance-overview">
    <section class="glass finance-panel">
      <div class="between"><h2><Wallet size={17}/> {t("Баланс")}</h2><button class="text-button destination-link" onclick={() => go('accounts')}>{f('checkBalance')} <ArrowRight size={15} aria-hidden="true"/></button></div>
      <strong>{money(w.available)}</strong><p class="muted">{f('balanceSource')}</p>
      {#if amount(w.capital)!==amount(w.available)}<small class="muted">{t("Общий капитал")} {money(w.capital)}</small>{/if}
    </section>
    <section class="glass finance-panel">
      <div class="between"><h2><Target size={17}/> {t("Приоритетные цели")}</h2><button class="text-button destination-link" title={t("Все цели")} onclick={() => go('goals')}>{f('openGoals')} <ArrowRight size={15} aria-hidden="true"/></button></div>
      <ul class="finance-goals">
        {#each goals as goal (goal.id)}
          {@const percentage = progress(w.available, goal.price)}
          <li class="finance-goal"><PhotoPreview entity="goal" id={goal.id}/>
            <div><div class="between"><span>{goal.name}</span><strong class="accent">{percentage.toLocaleString(localeTag[locale],{maximumFractionDigits:1})}%</strong></div>
            <progress value={percentage} max="100" aria-label={t('Накоплено')+' · '+goal.name}></progress>
            <small class="muted">{t("Осталось")} {money(amount(goal.price)>amount(w.available)?amount(goal.price)-amount(w.available):0n)}</small></div></li>
        {:else}<li class="muted finance-empty">{t("Активных целей пока нет.")}</li>{/each}
      </ul>
    </section>
    <section class="glass finance-panel finance-recent">
      <div class="between"><h2>{t("Последние операции")}</h2><button class="text-button destination-link" title={t("Открыть историю")} onclick={() => go('history')}>{f('openHistory')} <ArrowRight size={15} aria-hidden="true"/></button></div>
      {#if rowsError}<p class="muted finance-empty">{t("Не удалось загрузить историю.")}</p>
      {:else if rows === null}<p class="muted finance-empty">{t("Загрузка операций…")}</p>
      {:else}
        <ul class="finance-list">
          {#each rows as row (row.id)}
            {@const Icon=movementIcon(row)}
            <li><button class="finance-entry" onclick={()=>{operation=row;operationDialog?.showModal();}}>
              <span class="finance-row-label"><Icon size={15}/><span>{row.category || t(kinds[row.kind])}<small>{[6,7,8].includes(row.kind)?[row.debit,row.credit].filter(Boolean).join(' → '):t(kinds[row.kind])} · {rowDate.format(row.date*1000)}</small></span></span>
              <strong class:positive={direction(row)>0} class:negative={direction(row)<0}>{movement(row)}</strong>
            </button></li>
          {:else}<li class="muted">{t("Операций пока нет.")}</li>{/each}
        </ul>
      {/if}
    </section>
  </div>
</div>

<dialog class="dialog glass" bind:this={operationDialog} aria-label={t("Подробности операции")}>
  {#if operation}
    <header class="dialog-header"><h2>{operation.category||t(kinds[operation.kind])}</h2>
      <button class="text-button" onclick={()=>operationDialog?.close()}>{t("Закрыть")}</button></header>
    <dl class="finance-pairs">
      <div><dt>{t(kinds[operation.kind])}</dt><dd>{movement(operation)}</dd></div>
      <div><dt>{t("Дата и время")}</dt><dd>{rowDate.format(operation.date*1000)}</dd></div>
      {#if [6,7,8].includes(operation.kind)&&operation.debit}<div><dt>{t("Списание")}</dt><dd>{operation.debit}</dd></div>{/if}
      {#if [6,7,8].includes(operation.kind)&&operation.credit}<div><dt>{t("Зачисление")}</dt><dd>{operation.credit}</dd></div>{/if}
    </dl>
    {#if operation.comment}<p class="muted row-detail">{operation.comment}</p>{/if}
    <footer class="dialog-actions"><button class="secondary" onclick={()=>{operationDialog?.close();go('history');}}>{t("Открыть журнал")}</button></footer>
  {/if}
</dialog>

{#snippet delta(value:bigint, previous?:bigint, expense=false)}
  {#if previous!==undefined&&value!==previous}
    {@const change=value-previous}
    <small class:positive={expense?change<0n:change>0n} class:negative={expense?change>0n:change<0n} title={t("Изменение относительно предыдущего периода")}>{signed(change)} {t("к пред. периоду")}</small>
  {/if}
{/snippet}


<style>
  .finance-period-controls{display:grid;gap:6px;min-width:0}
  .finance-period-heading{display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap}
  .finance-period-heading .segment{max-width:100%;min-width:0;flex-wrap:wrap}
  .finance-period-heading .segment button{min-height:30px;padding:4px 9px;font-size:.81rem}
  .metric-context{display:block;font-size:.74rem;line-height:1.35;margin-top:4px;overflow-wrap:anywhere}
  .finance-panel .between:has(>.destination-link){flex-wrap:wrap;gap:5px 8px}
  .destination-link{white-space:normal;overflow-wrap:anywhere;gap:4px;font-size:.79rem;padding:3px 5px;min-height:27px}

  .finance-metrics {grid-template-columns:minmax(0,1.4fr) repeat(3,minmax(0,1fr))}
  @media(max-width:960px) {
    .finance-metrics {grid-template-columns:repeat(2,minmax(0,1fr))}
    .finance-metrics div:nth-child(n) {grid-column:auto}
    .finance-metrics div:nth-child(odd) {border-left:0}
  }
</style>
