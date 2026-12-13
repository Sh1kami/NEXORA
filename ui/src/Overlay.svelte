<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowDownLeft, ArrowRight, ArrowUpRight, Clock3, Gamepad2, X } from 'lucide-svelte';
  import { api, amount, duration, message, money, net, progress, signed, type Workspace } from './api';
  import Chart from './Chart.svelte';
  import PhotoPreview from './PhotoPreview.svelte';
  let {view,widget,w,refresh}:{view:string;widget:string;w:Workspace;refresh:()=>Promise<void>}=$props();
  let quick=$state<'income'|'expense'|null>(null);
  let value=$state('');
  let category=$state('');
  let error=$state('');
  let busy=$state(false);
  let preferredGoal=$state<string|null>(null);
  let opacity=$state(.95);
  let scale=$state(1);
  let preferredAccount=$derived(w.accounts.find(account=>account.id===w.lastAccount)??w.accounts[0]);
  let farm=$derived(w.farm.find(s=>s.state==='Running')??w.farm.find(s=>s.state==='Paused'));
  let goal=$derived(w.goals.find(g=>g.id===preferredGoal&&!g.archived&&!g.completed)??w.goals.find(g=>g.main&&!g.archived&&!g.completed));
  const labels:Record<string,string>={balance:'Баланс',goals:'Цели',farm:'Фарм',trade:'Перекуп',goal:'Цель',flows:'Доходы и расходы',hourly:'Заработок в час',players:'Игроки',rankings:'Рейтинги',chart:'График капитала'};
  type Player={nickname:string;stats:Record<string,string>};
  let players=$state<Player[]>([]);
  async function settings(){
    const prefs=await api.preferences();
    preferredGoal=String(prefs.widget_goal??'');
    const index=Object.keys(labels).indexOf(widget);
    const row=(JSON.parse(String(prefs.widgets_layout??'[]')) as {opacity?:number;zoom?:number}[])[index];
    opacity=(row?.opacity??244)/255;scale=row?.zoom??1;
  }
  onMount(()=>{
    if(view==='widget')void settings().catch(()=>{});
    if(['players','rankings'].includes(widget)&&w.cloudActive)
      void api.cloud<{players:Player[]}>('directory',{metric:widget==='rankings'?'capital':null,period:'week'}).then(value=>players=value.players).catch(cause=>error=message(cause));
  });
  async function submit(event:SubmitEvent){
    event.preventDefault();
    if(!quick||!preferredAccount)return;
    busy=true;error='';
    try{
      await api.action('entry',{type:quick,account:preferredAccount.id,amount:value,category,requestId:crypto.randomUUID(),
        session:w.farm.filter(s=>s.state==='Running').length===1?farm?.id:undefined});
      await refresh();quick=null;value='';category='';
    }catch(cause){error=message(cause)}finally{busy=false}
  }
  const navigate=(mode:string)=>api.native('navigate',{mode});
  function drag(event:PointerEvent){if(event.button===0)void api.native('drag')}
  async function pause(){
    if(!farm)return;
    try{await api.action('farm-state',{id:farm.id,state:farm.state==='Running'?1:0});await refresh()}
    catch(cause){error=message(cause)}
  }
</script>

<svelte:window onkeydown={(event)=>{if(event.key==='Escape'){if(quick){quick=null;error=''}else void api.native('close')}}}/>
<section class="overlay glass" style:--widget-opacity={opacity} style:--widget-scale={scale}>
  <header class="overlay-header"><div class="overlay-title" role="presentation" onpointerdown={drag}>
    {#if view==='notice'}<Gamepad2 size={16}/> NEXORA · Игровой помощник
    {:else if view==='quick'}NEXORA
    {:else}{labels[widget]??'NEXORA'}{/if}
  </div><button class="icon-button" aria-label="Закрыть окно" onclick={()=>api.native('close')}><X size={17}/></button></header>
  {#if view==='notice'}
    <h2>{w.game?'GTA запущена':'GTA закрыта'}</h2>
    <p class="muted">{w.game?'Начать игровую сессию?':'Завершите сессию и проверьте баланс.'}</p>
    <div class="two"><button class="primary" onclick={()=>navigate(w.game?'farm-start':'farm')}>{w.game?'Начать фарм':'Открыть фарм'}</button>
      <button class="secondary" onclick={()=>api.native('close')}>Позже</button></div>
  {:else if view==='quick'}
    {#if quick}
      <form class="quick-form" onsubmit={submit}><h2>{quick==='expense'?'Быстрый расход':'Быстрый доход'}</h2>
        <label for="overlay-amount">Сумма, $</label><input id="overlay-amount" class="quick-amount" inputmode="numeric" bind:value required/>
        <label for="overlay-category">Категория</label><input id="overlay-category" bind:value={category}/>
        {#if quick==='expense'}<div class="actions">{#each ['Заправка','Еда','Ремонт'] as item}<button type="button" class={category===item?'primary':'secondary'} onclick={()=>category=item}>{item}</button>{/each}</div>{/if}
        <p class="muted">{preferredAccount?.name??'Добавьте счёт'} · сегодня</p>
        <button class="primary full" disabled={busy||!preferredAccount}>Записать {quick==='expense'?'расход':'доход'}</button>
      </form>
    {:else}
      <p class="muted">Доступно</p><strong class="overlay-money">{money(w.available)}</strong>
      <div class="quick-menu">
        <button class="primary" onclick={()=>quick='income'}><ArrowDownLeft size={16}/> Доход</button>
        <button class="secondary" onclick={()=>quick='expense'}><ArrowUpRight size={16}/> Расход</button>
        <button class="secondary" onclick={()=>navigate('reconcile')}>Сверка</button><button class="secondary" onclick={()=>navigate('purchase')}>Покупка</button>
        <button class="secondary" onclick={()=>navigate('sale')}>Продажа</button><button class="secondary" onclick={()=>navigate('farm')}>Фарм</button>
      </div>
      <button class="text-button" onclick={()=>navigate('home')}>Открыть приложение <ArrowRight size={16}/></button>
    {/if}
  {:else}
    <div class="widget-body">
      {#if widget==='balance'}
        <strong class="overlay-money">{money(w.available)}</strong>
        {#each w.accounts as account}<div class="between muted"><span>{account.name}</span><span>{money(account.balance)}</span></div>{/each}
      {:else if widget==='farm'}
        {#if farm}<p class="positive"><Clock3 size={14}/> {farm.title}</p>
          <div class="between"><strong class="overlay-money">{duration(farm.active_seconds)}</strong><strong class="positive">{signed(farm.net)}</strong></div>
          <div class="two"><button class="secondary" onclick={pause}>{farm.state==='Running'?'Пауза':'Продолжить'}</button><button class="primary" onclick={()=>navigate('farm')}>Завершить</button></div>
        {:else}<p class="muted">Активной сессии нет</p><button class="primary" onclick={()=>navigate('farm-start')}>Начать фарм</button>{/if}
      {:else if widget==='goal'}
        {#if goal}
          {@const pct=progress(w.available,goal.price)}
          <div class="between"><h2>{goal.name}</h2><PhotoPreview entity="goal" id={goal.id} category={goal.category}/></div><strong class="overlay-money accent">{pct}%</strong><p class="muted">Осталось {money(amount(goal.price)>amount(w.available)?amount(goal.price)-amount(w.available):0n)}</p>
          <progress max="100" value={pct} aria-label="Накоплено"></progress>
        {:else}<p class="muted">Выберите основную цель</p>{/if}
      {:else if widget==='goals'}
        {#each w.goals.filter(item=>!item.archived&&!item.completed) as item}<div class="between"><span>{item.name}</span><strong>{progress(w.available,item.price)}%</strong></div>{:else}<p class="muted">Активных целей нет</p>{/each}
      {:else if widget==='trade'}
        <div class="between"><span>На складе</span><strong>{money(w.trade.in_stock)}</strong></div>
        <div class="between"><span>Выручка</span><strong>{money(w.trade.revenue)}</strong></div>
        <div class="between"><span>Прибыль</span><strong class={Number(w.trade.profit)<0?'negative':'positive'}>{money(w.trade.profit)}</strong></div>
      {:else if widget==='flows'}
        <div class="between"><span>Доходы</span><strong>{money(w.days.at(-1)?.income)}</strong></div>
        <div class="between"><span>Расходы</span><strong>{money(w.days.at(-1)?.expense)}</strong></div>
        <div class="between"><span>Результат</span><strong>{signed(net(w.days.at(-1)))}</strong></div>
      {:else if widget==='hourly'}
        {#each w.farm.filter(item=>item.hourly!==null) as item}<div class="between"><span>{item.title}</span><strong>{money(item.hourly)}/ч</strong></div>{:else}<p class="muted">Данных пока нет</p>{/each}
      {:else if widget==='chart'}
        <Chart days={w.days} metric="capital"/>
      {:else}
        {#each players as item}<div class="between"><span>{item.nickname}</span><strong>{item.stats.capital?money(item.stats.capital):''}</strong></div>
        {:else}<p class="muted">{w.cloudActive?'Данных пока нет':'Подключите облачный профиль'}</p>{/each}
      {/if}
    </div>
  {/if}
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
</section>
