<script lang="ts">
  import { ArrowDownLeft, ArrowLeftRight, ArrowUpRight, Archive, Boxes, ChevronLeft, ChevronRight, Clock, Filter, Image, MoreHorizontal, Plus, RefreshCw, Search, Target, Trophy, UserRound, Wallet } from 'lucide-svelte';
  import { api, amount, date, duration, kinds, message, money, net, progress, servers, signed, type Day, type Farm, type Money, type Row, type Workspace } from './api';
  import * as forms from './forms';
  import type { FormSpec } from './forms';
  import Chart from './Chart.svelte';
  import { type ChartMetric } from './chart';
  import Photo from './Photo.svelte';
  import Listing from './Listing.svelte';
  import SharedGoals from './SharedGoals.svelte';
  import FarmCapture from './FarmCapture.svelte';
  import { tr, type Locale } from './i18n';
  let listing=$state<{card:string;title:string}|null>(null);

  let {page,w,locale,open,run,revision}:{page:string;w:Workspace;locale:Locale;open:(spec:FormSpec)=>void;run:(name:string,data?:Record<string,unknown>)=>Promise<void>;revision:number}=$props();
  const t=(key:string)=>tr(locale,key);
  let search=$state('');
  let sort=$state('newest');
  let stockSort=$state('name');
  let stockFilter=$state('all');
  let offset=$state(0);
  let rows=$state<Row[]>([]);
  let error=$state('');
  let archive=$state(false);
  let legacy=$state(false);
  let metrics=$state<ChartMetric>('capital');
  let days=$state<Day[]|null>(null);
  let categories=$state<[string,Money,Money][]>([]);
  let period=$state('30');
  let from=$state('');
  let to=$state('');
  let publicPhoto=$state<string|null>(null);
  let publicPhotoError=$state('');
  let photoDialog=$state<HTMLDialogElement>();
  type Player={nickname:string;server:string;static_id?:string|null;stats:Record<string,string>;goals:{id:string;title:string;percent:number|null;photo:boolean;target?:string|null}[];last_work:string|null;last_sync:number|null};
  let players=$state<Player[]>([]);
  let directoryMore=$state(false);
  let directoryPage=$state(0);
  let rank=$state('capital');
  let rankPeriod=$state('week');
  let directoryServer=$state('');
  let selectedPlayer=$state<Player|null>(null);
  let profileDialog=$state<HTMLDialogElement>();
  let directoryRequest=0;
  const directoryPageSize=50;
  let forecast=$state<Record<string,Money>>({});
  let payments=$state<Record<string,{date:number;amount:Money;expense:boolean;account:string;note:string}[]>>({});
  async function checkForecast(id:string,days:number){
    try{forecast[id]=await api.action<Money>('deposit-forecast',{id,days});error=''}catch(cause){error=message(cause)}
  }
  async function checkPayments(id:string){
    try{payments[id]=await api.action('rental-payments',{id});error=''}catch(cause){error=message(cause)}
  }

  let loading=$state(false);
  const statNames:Record<string,string>={capital:'publicCapital',earnings:'publicEarnings',trade:'publicTradeProfit',goals:'goals',achievements:'achievements',farmSeconds:'farm'};
  let kind=$derived(page==='income'?2:page==='expense'?3:0);
  let products=$derived(w.stock.filter(item=>
    (stockFilter==='all'||(stockFilter==='available'?item.units>0:item.units===0))
    &&item.name.toLocaleLowerCase('ru').includes(search.trim().toLocaleLowerCase('ru'))).sort((a,b)=>{
    if(stockSort==='units')return b.units-a.units;
    if(stockSort==='cost')return amount(a.cost)===amount(b.cost)?0:amount(a.cost)>amount(b.cost)?-1:1;
    return a.name.localeCompare(b.name,'ru');
  }));
  $effect(()=>{
    if(!['history','income','expense'].includes(page))return;
    const version=revision;
    const capture={kind,search,offset,sort};
    let current=true;
    const timer=setTimeout(()=>void api.history(capture.kind,capture.search,capture.offset,capture.sort)
      .then(value=>{if(current){rows=value;error=''}}).catch(cause=>{if(current)error=message(cause)}),version===0?0:100);
    return ()=>{current=false;clearTimeout(timer)};
  });
  $effect(()=>{
    if(page!=='analytics')return;
    const modified=revision;
    const current=Math.floor(Date.now()/86400000);
    const first=period==='custom'?Math.floor(Date.parse(from)/86400000):period==='all'?0:current-Number(period)+1;
    const last=period==='custom'?Math.floor(Date.parse(to)/86400000):current;
    if(!Number.isFinite(first)||!Number.isFinite(last))return;
    let live=true;
    void api.action<{days:Day[];categories:[string,Money,Money][]}>('analytics',{from:first,to:last})
      .then(value=>{if(live){days=value.days;categories=value.categories;error=''}})
      .catch(cause=>{if(live)error=message(cause)});
    return ()=>{live=false};
  });
  async function directory(index=0) {
    const request=++directoryRequest;
    loading=true;error='';
    try {
      const data=await api.cloud<{players:Player[];more:boolean}>('directory',{metric:page==='rankings'?rank:null,server:directoryServer,period:rankPeriod,offset:index});
      if(request===directoryRequest){players=data.players;directoryMore=data.more;directoryPage=index;}
    }catch(cause){if(request===directoryRequest)error=message(cause)}finally{if(request===directoryRequest)loading=false}
  }
  $effect(()=>{
    if(!['players','rankings'].includes(page)||!w.cloudActive)return;
    const filter=[directoryServer,rank,rankPeriod];
    const task=setTimeout(()=>{if(filter[0]===directoryServer)void directory()},0);
    return ()=>{clearTimeout(task);directoryRequest++;};
  });
  function statValue(key:string,value:string){
    if(key==='farmSeconds')return duration(Number(value));
    return ['goals','achievements'].includes(key)?value:money(value);
  }
  async function showPublic(nickname:string,id:string){
    publicPhotoError='';
    try{publicPhoto=await api.cloud('public-image',{nickname,id});photoDialog?.showModal()}catch(cause){publicPhotoError=message(cause)}
  }
  function copyGoal(goal:Player['goals'][number]){
    if(!goal.target)return;
    profileDialog?.close();
    const spec=forms.goal(w);
    open({...spec,values:{title:goal.title,amount:goal.target,enabled:false}});
  }
  function report(name:string,description:string,values:FormSpec['values'],title:string,danger=false){open(forms.confirm(name,title,description,values,danger))}
  function useExisting(name:string,id:string,title:string){
    open({name,title,fields:[{key:'entry',label:'UUID проводки',placeholder:'Идентификатор из истории'}],values:{id}});
  }
</script>

{#if page==='goals'}
  {@render heading('Цели','Запланируй то, что действительно важно.')}
  <div class="actions page-actions"><button class="primary" onclick={()=>open(forms.goal(w))}><Plus size={18}/> Новая цель</button>
    <button class="secondary" onclick={()=>archive=!archive}><Archive size={17}/>{archive?'Активные цели':'Архив'}</button></div>
  <div class="stack">
    {#each w.goals.filter(goal=>goal.archived===archive) as goal (goal.id)}
      {@const percent=goal.completed?100:progress(w.available,goal.price)}
      <article class="glass goal-item">
        <Photo entity="goal" id={goal.id} title={goal.name}/>
        <div class="item-body"><div class="between"><h2>{goal.name}</h2>{#if goal.main}<span class="pill accent">Главная</span>{/if}</div>
          <p class="muted">{money(goal.price)}{goal.desired_date?' · '+goal.desired_date:''}
            {#if !goal.completed&&goal.forecast&&goal.forecast>0} · прогноз {goal.forecast} дн.{/if}</p>
          {#if goal.description}<p>{goal.description}</p>{/if}
          <progress value={percent} max="100" aria-label="Накоплено"></progress>
          <div class="between muted"><small>{goal.completed?'Куплено':'Осталось '+money(amount(goal.price)>amount(w.available)?amount(goal.price)-amount(w.available):0n)}</small><strong class="accent">{percent}%</strong></div>
        </div>
        <div class="row-actions">
          {#if !goal.archived&&!goal.completed}<button class="primary" onclick={()=>open(forms.purchaseGoal(w,goal))}>Покупка</button>{/if}
          <details class="menu"><summary aria-label="Действия цели"><MoreHorizontal size={20}/></summary><div class="menu-items">
            <button onclick={()=>open(forms.goal(w,goal))}>Изменить</button>
            <button onclick={()=>run('goal-archive',{id:goal.id,enabled:!goal.archived})}>{goal.archived?'Восстановить':'В архив'}</button>
            {#if !goal.archived&&!goal.completed}<button onclick={()=>useExisting('goal-link',goal.id,'Привязать расход к цели')}>Привязать расход</button>{/if}
            {#if w.cloudActive}<button onclick={()=>run('goal-visibility',{id:goal.id,enabled:!goal.is_public,photo:false})}>{goal.is_public?'Скрыть от игроков':'Опубликовать цель'}</button>{#if goal.is_public}<button onclick={()=>run('goal-visibility',{id:goal.id,enabled:true,photo:!goal.public_photo})}>{goal.public_photo?'Скрыть фото':'Показать фото'}</button>{/if}{/if}
          </div></details>
        </div>
      </article>
    {:else}{@render empty(Target,archive?'Архив пока пуст':'Пока нет целей',archive?'Архивные цели появятся здесь.':'Добавь то, на что хочешь накопить.')}{/each}
  </div>
  {#if !archive}<SharedGoals {locale} connected={w.cloudActive}/>{/if}
{:else if page==='trade'||page==='stock'}
  {@render heading(page==='stock'?'Склад':'Перекуп',page==='stock'?'Партии, остатки и фотографии товаров.':'Управляй сделками без лишних действий.')}
  <div class="actions page-actions"><button class="secondary" onclick={()=>open(forms.stock(w,false))}><Plus size={18}/> Покупка</button>
    <button class="primary" onclick={()=>open(forms.stock(w,true))}><Plus size={18}/> Продажа</button></div>
  {#if page==='trade'}
    <section class="glass metrics">
      {@render metric('Чистая прибыль',w.trade.profit,'positive')}{@render metric('В товаре',w.trade.in_stock,'accent')}
      {@render metric('Выручка',w.trade.revenue,'')}{@render metric('Комиссии',w.trade.commission,'')}{@render metric('Убытки',w.trade.losses,'negative')}
    </section>
    <div class="segment inline"><button class:active={!legacy} onclick={()=>legacy=false}>Склад</button><button class:active={legacy} onclick={()=>legacy=true}>Индивидуальные сделки</button></div>
  {/if}
  {#if page==='stock'||!legacy}
    <div class="toolbar"><label class="input-wrap search"><Search size={17}/><input aria-label="Поиск товара" placeholder="Поиск товара" bind:value={search}/></label>
      <select aria-label="Остаток товаров" bind:value={stockFilter}><option value="all">Все товары</option><option value="available">В наличии</option><option value="sold">Проданные</option></select>
      <select aria-label="Сортировка товаров" bind:value={stockSort}><option value="name">По названию</option><option value="cost">По стоимости</option><option value="units">По количеству</option></select></div>
    {#if w.stock.length&&page==='stock'}
      <div class="stock-totals" aria-label="Итоги отфильтрованного склада"><span>{products.length} поз.</span>
        <span>{products.reduce((total,item)=>total+item.units,0)} шт.</span>
        <strong>{money(products.reduce((total,item)=>total+amount(item.cost),0n))}</strong></div>
    {/if}
    <div class="stack">
      {#each products as item (item.id)}
        <article class="glass list-row tall">
          <Photo entity="trade" id={item.id} title={item.name}/>
          <div class="item-body"><h3>{item.name}</h3><p class="muted">{item.units} шт. · {money(item.cost)}</p></div>
          <span class:positive={item.units>0} class="pill">{item.units>0?'В наличии':'Продано'}</span>
          <div class="row-actions"><button class="secondary" onclick={()=>open(forms.stock(w,false,item))}>Пополнить</button>
            <button class="primary" disabled={item.units<=0} onclick={()=>open(forms.stock(w,true,item))}>Продать</button>
            <button class="secondary" disabled={item.units<=0} onclick={()=>listing={card:item.id,title:item.name}}>Объявление</button></div>
        </article>
      {:else}{@render empty(Boxes,search||stockFilter!=='all'?'Товары не найдены':'Склад пока пуст',
        search||stockFilter!=='all'?'Проверь название и остаток.':'Добавь первую партию.',
        search||stockFilter!=='all'?'Сбросить фильтры':'Записать покупку',
        ()=>{if(search||stockFilter!=='all'){search='';stockFilter='all';}else open(forms.stock(w,false));})}{/each}
    </div>
  {:else}
    <div class="actions"><button class="secondary" onclick={()=>open(forms.legacyTrade(w,'add'))}><Plus size={17}/> Индивидуальная покупка</button></div>
    {#each w.trades as item (item.id)}
      <article class="glass list-row tall">
        <Photo entity="trade" id={item.id} title={item.title}/>
        <div class="item-body"><h3>{item.title}</h3><p class="muted">Закупка {money(item.purchase)} · Расходы {money(item.expenses)}</p></div>
        <strong class:positive={Number(item.profit)>0} class:negative={Number(item.profit)<0}>{item.removed?'В архиве':item.sale===null?'В продаже':money(item.profit)}</strong>
        <div class="row-actions">
          {#if !item.removed&&item.sale===null}<button class="primary" onclick={()=>open(forms.legacyTrade(w,'sell',item))}>Продать</button>{/if}
          <details class="menu"><summary aria-label="Действия сделки"><MoreHorizontal size={20}/></summary><div class="menu-items">
            <button onclick={()=>open(forms.legacyTrade(w,'edit',item))}>Изменить</button><button onclick={()=>listing={card:item.id,title:item.title}}>Объявление</button>
            <button onclick={()=>open(forms.legacyTrade(w,'expense',item))}>Добавить расход</button>
            <button onclick={()=>useExisting('trade-link',item.id,'Привязать расход к сделке')}>Привязать расход</button>
          </div></details>
        </div>
      </article>
    {:else}{@render empty(Boxes,'Индивидуальных сделок пока нет','Записывай покупки и продажи в журнале.')}{/each}
  {/if}
{:else if page==='farm'}
  {@render heading('Фарм','Зарабатывай, а NEXORA посчитает.')}
  <div class="actions page-actions"><button class="primary" onclick={()=>open(forms.startFarm(w))}><Plus size={18}/> Начать сессию</button></div>
  {#each w.farm.filter(item=>item.state==='Running'||item.state==='Paused') as item (item.id)}
    <article class="glass card farm-card">
      {#if item.needsConfirmation}
        <h2>{item.title}</h2><p class="muted">Работа продолжалась, пока NEXORA была закрыта?</p>
        <div class="actions"><button class="primary" onclick={()=>run('farm-confirm',{id:item.id,enabled:true})}>Учесть прошедшее время</button>
          <button class="secondary" onclick={()=>run('farm-confirm',{id:item.id,enabled:false})}>Поставить на паузу</button></div>
      {:else}

      <p class={item.state==='Running'?'positive':'muted'}><span class="status-dot"></span> {item.state==='Running'?'Активная сессия':'На паузе'} · {item.title}</p>
      <div class="live-numbers"><strong>{duration(item.active_seconds)}</strong><strong class={Number(item.net)<0?'negative':'positive'}>{signed(item.net)}</strong><span>{item.hourly==null?'—':money(item.hourly)+'/ч'}</span></div>
      <div class="actions"><button class="secondary" onclick={()=>run('farm-state',{id:item.id,state:item.state==='Running'?1:0})}>{item.state==='Running'?'Пауза':'Продолжить'}</button>
        <button class="primary" onclick={()=>open(forms.finishFarm(w,item))}>Завершить</button>
        <button class="secondary" onclick={()=>open(forms.editFarm(item))}>Изменить</button>
        <button class="secondary" onclick={()=>useExisting('farm-link',item.id,'Привязать операцию к фарму')}>Привязать операцию</button>
        <button class="text-button" onclick={()=>report('farm-state','Отменить игровую сессию?',{id:item.id,state:'3'},'Отменить сессию',true)}>Отменить</button></div>
      {@render tripDetails(item)}
      {/if}
    </article>
  {:else}{@render empty(Clock,'Активной сессии нет','Начни сессию, чтобы видеть время и доход в час.')}{/each}
  <FarmCapture {w} {locale}/>
  <h2 class="section-title">Недавние сессии</h2>
  {#each w.farm.filter(item=>item.state==='Finished'||item.state==='Cancelled') as item (item.id)}
    <article class="glass card"><div class="between"><strong>{item.title}</strong><span class="muted">{duration(item.active_seconds)}</span>
      <strong class={Number(item.net)<0?'negative':'positive'}>{signed(item.net)}</strong><button class="icon-button" aria-label="Изменить сессию" onclick={()=>open(forms.editFarm(item))}><MoreHorizontal size={20}/></button></div>{@render tripDetails(item)}</article>
  {:else}<p class="muted">Завершённые сессии появятся здесь.</p>{/each}
{:else if page==='accounts'}
  {@render heading('Счета','Все деньги в одном месте.')}
  <div class="actions page-actions"><button class="primary" onclick={()=>open(forms.createAccount())}><Plus size={17}/> Счёт</button></div>
  <div class="account-grid">
    {#each w.accounts as item (item.id)}
      <article class="glass card account-card"><p class="muted"><Wallet size={16}/> {item.name}</p><strong>{money(item.balance)}</strong>
        <div class="actions"><button class="secondary" onclick={()=>open(forms.reconcile(w,item))}>Сверить</button>
          <details class="menu"><summary aria-label="Действия счёта"><MoreHorizontal size={20}/></summary><div class="menu-items">
            <button onclick={()=>open(forms.createAccount(item))}>Изменить</button><button onclick={()=>{const operation=forms.entry(w,'opening');operation.values={...operation.values,account:item.id};open(operation)}}>Начальный баланс</button>
            <button disabled={amount(item.balance)!==0n} onclick={()=>run('account-archive',{id:item.id,enabled:true})}>В архив</button>
          </div></details>
        </div></article>
    {/each}
  </div>
  <div class="actions"><button class="primary" onclick={()=>open(forms.entry(w,'transfer'))}><ArrowLeftRight size={17}/> Перевести между счетами</button>
    <button class="secondary" onclick={()=>open(forms.depositAdd())}>Открыть вклад</button>
    <button class="text-button" onclick={()=>archive=!archive}>{archive?'Скрыть архив':'Архив счетов'}</button></div>
  {#if archive}{#each w.archived as item}<article class="glass list-row"><strong class="item-body">{item.name}</strong><button class="secondary" onclick={()=>run('account-archive',{id:item.id,enabled:false})}>Восстановить</button></article>{:else}<p class="muted">Архив пуст.</p>{/each}{/if}
  {#each w.deposits as item}
    <article class="glass list-row tall"><div class="item-body"><h3>{item.name}</h3><p class="muted">Вклад · {item.terms.rate_bps/100}% за {item.terms.period_days} дн.</p></div>
      <strong>{money(item.balance)}</strong>
      {#if item.account in forecast}<small class="positive">Прогноз {money(forecast[item.account])}</small>{/if}
      <div class="row-actions"><button class="secondary" onclick={()=>open(forms.depositEntry(w,item.account,'in'))}>Пополнить</button><button class="secondary" onclick={()=>open(forms.depositEntry(w,item.account,'out'))}>Снять</button><button class="secondary" onclick={()=>open(forms.depositEntry(w,item.account,'interest'))}>Проценты</button>
        <button class="secondary" onclick={()=>checkForecast(item.account,30)}>Прогноз на 30 дней</button></div>
    </article>
  {/each}
{:else if page==='history'||page==='income'||page==='expense'}
  {@render heading(page==='history'?'История':page==='income'?'Доходы':'Расходы','Операции, счета и изменения баланса.')}
  <div class="actions page-actions">
    {#if page==='history'}<button class="secondary" onclick={()=>open(forms.entry(w,'expense'))}>Расход</button>{/if}
    <button class="primary" onclick={()=>open(forms.entry(w,page==='expense'?'expense':'income'))}><Plus size={17}/>{page==='expense'?'Расход':'Доход'}</button>
  </div>
  {#if page==='expense'}
    <details class="glass card disclosure"><summary>Шаблоны расходов</summary>
      <button class="secondary" onclick={()=>open({name:'template-add',title:'Новый шаблон',fields:[{key:'title',label:'Название'},{key:'amount',label:'Сумма',type:'number'},{key:'category',label:'Категория',required:false},{key:'comment',label:'Комментарий',required:false}]})}>Сохранить шаблон</button>
      {#each w.templates as item,index}
        <div class="between row-detail"><button class="text-button" onclick={()=>{const form=forms.entry(w,'expense');form.values={...form.values,...item};open(form)}}>{item.title} · {money(item.amount)}</button>
          <button class="secondary" onclick={()=>run('template-remove',{index})}>Удалить</button></div>
      {/each}
    </details>
  {/if}
  <div class="toolbar"><label class="input-wrap search"><Search size={17}/><input aria-label="Поиск операций" placeholder="Название, счёт или категория" bind:value={search} oninput={()=>offset=0}/></label>
    <select aria-label="Порядок операций" bind:value={sort} onchange={()=>offset=0}><option value="newest">Сначала новые</option><option value="oldest">Сначала старые</option><option value="amount">По сумме</option></select>
  </div>
  <div class="stack">
    {#each rows.slice(0,50) as row (row.id)}
      {@const outgoing=[3,4,8,11].includes(row.kind)}
      {@const incoming=[2,5,9].includes(row.kind)}
      <article class="glass list-row">
        <span class="entry-icon" class:positive={incoming} class:negative={outgoing}>{#if incoming}<ArrowDownLeft size={19}/>{:else if outgoing}<ArrowUpRight size={19}/>{:else}<ArrowLeftRight size={17}/>{/if}</span>
        <div class="item-body"><h3>{row.comment||row.category||kinds[row.kind]||'Операция'}</h3>
          <p class="muted">{kinds[row.kind]}{row.debit||row.credit?' · '+[row.debit,row.credit].filter(Boolean).join(' → '):''} · {date(row.date)}</p></div>
        <strong class:negative={outgoing} class:positive={incoming}>{outgoing?'−':incoming?'+':''}{money(row.amount)}</strong>
        {#if [1,2,3,6,10].includes(row.kind)}
          <details class="menu"><summary aria-label="Действия операции"><MoreHorizontal size={20}/></summary><div class="menu-items">
            <button onclick={()=>open(forms.entry(w,'edit',row))}>Изменить</button>
            <button onclick={()=>report('entry-edit','Эффект операции будет снят с баланса.',{id:row.id,version:String(row.version),enabled:true},'Отменить операцию',true)}>Отменить операцию</button>
            <button onclick={()=>navigator.clipboard.writeText(row.id)}>Копировать идентификатор</button>
          </div></details>
        {/if}
      </article>
    {:else}{@render empty(Filter,'Операций пока нет',search?'Попробуй изменить условия поиска.':'Записи появятся здесь после первой операции.')}{/each}
  </div>
  {#if offset>0||rows.length>50}<div class="actions"><button class="secondary" disabled={!offset} onclick={()=>offset=Math.max(0,offset-50)}><ChevronLeft size={16}/> Назад</button><button class="secondary" disabled={rows.length<=50} onclick={()=>offset+=50}>Далее <ChevronRight size={16}/></button></div>{/if}
{:else if page==='analytics'}
  {@render heading('Аналитика','Динамика капитала и источники заработка.')}
  <div class="toolbar"><select aria-label="Период" bind:value={period}><option value="1">Сегодня</option><option value="7">7 дней</option><option value="14">14 дней</option><option value="30">30 дней</option><option value="365">Год</option><option value="all">Всё время</option><option value="custom">Свой период</option></select>
    {#if period==='custom'}<input type="date" aria-label="С" bind:value={from}/><input type="date" aria-label="По" bind:value={to}/>{/if}
    <select aria-label="Показатель" bind:value={metrics}><option value="capital">Капитал</option><option value="income">Доходы</option><option value="expense">Расходы</option><option value="realized_trade">Перекуп</option><option value="profit">Чистая прибыль</option></select></div>
  <section class="glass metrics">
    {@render metric('Доходы',(days??w.days).reduce((sum,item)=>sum+amount(item.income),0n).toString(),'positive')}
    {@render metric('Расходы',(days??w.days).reduce((sum,item)=>sum+amount(item.expense),0n).toString(),'negative')}
    {@render metric('Результат',(days??w.days).reduce((sum,item)=>sum+net(item),0n).toString(),'accent')}
  </section>
  <section class="glass card"><Chart days={days??w.days} metric={metrics} interactive/></section>
  {#if categories.length}<h2 class="section-title">По категориям</h2>
    {#each categories as [category,income,expense]}<article class="glass list-row"><strong class="item-body">{category||'Без категории'}</strong><span class="positive">{money(income)}</span><span class="negative">{money(expense)}</span></article>{/each}
  {/if}
{:else if page==='rentals'}
  {@render heading('Аренда','Имущество, действующие договоры и платежи.')}
  <div class="actions page-actions"><button class="primary" onclick={()=>open(forms.rentalAsset())}><Plus size={17}/> Имущество</button></div>
  {#each w.assets as {asset,rentals} (asset.id)}
    <section class="glass card">
      <div class="list-row bare"><Photo entity="rental" id={asset.id} title={asset.title}/>
        <div class="item-body"><h2>{asset.title}</h2><p class="muted">{asset.category} · {money(asset.value)}</p></div>
        <button class="primary" disabled={rentals.some(item=>!item.ended)} onclick={()=>open(forms.rentalStart(asset.id))}>Сдать в аренду</button></div>
      {#each rentals as item (item.id)}
        <article class="row-detail"><div class="between"><strong>{item.renter}</strong><small class="muted">{item.ended?'Завершён':'До '+date(item.due)}</small></div>
          <p class="muted">{money(item.rate)} за {item.period_days} дн. · Получено {money(item.paid)} · Расходы {money(item.costs)}</p>
          <details class="disclosure" ontoggle={(event)=>{if(event.currentTarget.open)void checkPayments(item.id)}}>
            <summary>История платежей</summary>
            {#each payments[item.id]??[] as payment}<div class="between"><span>{date(payment.date)} · {payment.account} · {payment.note}</span>
              <strong class={payment.expense?'negative':'positive'}>{payment.expense?'−':'+'}{money(payment.amount)}</strong></div>
            {:else}<p class="muted">Платежей пока нет.</p>{/each}
          </details>
          {#if !item.ended}<div class="actions"><button class="secondary" onclick={()=>open(forms.rentalEntry(w,item,false))}>Платёж</button>
            <button class="secondary" onclick={()=>open(forms.rentalEntry(w,item,true))}>Расход</button>
            <button class="secondary" onclick={()=>open(forms.rentalExtend(item))}>Продлить</button>
            <button class="text-button" onclick={()=>report('rental-end',item.renter,{id:item.id},'Завершить договор')}>Завершить</button></div>{/if}
        </article>
      {/each}
    </section>
  {:else}{@render empty(Boxes,'Имущества пока нет','Добавь имущество, чтобы оформить первый договор.','Добавить имущество',()=>open(forms.rentalAsset()))}{/each}
{:else if page==='achievements'}
  {@render heading('Достижения','Вехи твоего финансового пути.')}
  <div class="achievement-grid">
    {#each w.achievements as item}
      {@const percent=progress(item.progress,item.target)}
      <article class="glass card achievement"><span class="entry-icon" class:positive={percent===100}><Trophy size={20}/></span><div class="item-body">
        <p class="muted">{item.category}</p><h3>{item.name}</h3><progress value={percent} max="100" aria-label="Прогресс"></progress>
        <small class="muted">{percent===100?'Открыто':percent+'% выполнено'}</small></div></article>
    {/each}
  </div>
{:else if page==='players'||page==='rankings'}
  {@render heading(t(page),t(page==='players'?'publicProfiles':'publicRankings'))}
  {#if !w.cloudActive}{@render empty(Target,t('cloudRequired'),t('communityNeedsCloud'))}
  {:else}
    <div class="toolbar"><select aria-label={t('server')} bind:value={directoryServer}>
      <option value="">{t('allServers')}</option>{#each servers as server}<option value={server}>{server}</option>{/each}</select>
      {#if page==='rankings'}<select aria-label={t('rankingMetric')} bind:value={rank}>{#each Object.entries(statNames) as [key,label]}<option value={key}>{t(label)}</option>{/each}</select>
        <select aria-label={t('rankingPeriod')} bind:value={rankPeriod}><option value="day">{t('todayPeriod')}</option><option value="week">{t('weekPeriod')}</option><option value="month">{t('monthPeriod')}</option><option value="all">{t('allTimePeriod')}</option></select>{/if}
      <button class="secondary" disabled={loading} onclick={()=>directory(directoryPage)}><RefreshCw size={16}/>{t(loading?'loading':'reload')}</button></div>
    <div class="stack directory-grid" aria-busy={loading}>
      {#each players as player,index (player.nickname)}
        <button class="glass player-card" onclick={()=>{publicPhotoError='';selectedPlayer=player;profileDialog?.showModal()}}>
          <span class="entry-icon"><UserRound size={20}/></span>
          <span class="player-title"><strong>{page==='rankings'?(directoryPage+index+1)+'. ':''}{player.nickname}</strong>
            <small>{player.server}{player.static_id?' · #'+player.static_id:''}</small></span>
          {#if page==='rankings'&&player.stats[rank]}<strong class="accent">{statValue(rank,player.stats[rank])}</strong>{/if}
          <ChevronRight size={17}/>
        </button>
      {:else}<p class="muted">{t(loading?'loading':'emptyDirectory')}</p>{/each}
    </div>
    {#if directoryPage>0||directoryMore}<div class="actions"><button class="secondary" disabled={loading||!directoryPage} onclick={()=>directory(Math.max(0,directoryPage-directoryPageSize))}>{t('previousPage')}</button>
      <button class="secondary" disabled={loading||!directoryMore} onclick={()=>directory(directoryPage+directoryPageSize)}>{t('nextPage')}</button></div>{/if}
  {/if}
  <dialog class="dialog glass" aria-labelledby="public-player-name" bind:this={profileDialog} onclose={()=>selectedPlayer=null}>
    {#if selectedPlayer}
      {@const player=selectedPlayer}
      <header class="dialog-header"><div><h2 id="public-player-name">{player.nickname}</h2><p>{player.server}{player.static_id?' · #'+player.static_id:''}</p></div><button class="secondary" onclick={()=>profileDialog?.close()}>{t('close')}</button></header>
      <div class="stack">
        {#each Object.entries(player.stats) as [key,value]}<div class="player-detail between"><span>{statNames[key]?t(statNames[key]):key}</span><strong>{statValue(key,value)}</strong></div>{/each}
        {#if player.last_work}<div class="player-detail between"><span>{t('lastWork')}</span><strong>{player.last_work}</strong></div>{/if}
        {#if player.last_sync}<div class="player-detail between"><span>{t('lastSync')}</span><time>{new Date(player.last_sync*1000).toLocaleString(locale)}</time></div>{/if}
        {#each player.goals as goal}<div class="player-detail between"><span>{goal.title}{goal.percent==null?'':' · '+goal.percent+'%'}</span>
          <div class="actions">{#if goal.target}<button class="secondary" onclick={()=>copyGoal(goal)}>{t('copyGoal')}</button>{/if}
          {#if goal.photo}<button class="icon-button" aria-label={t('goalPhoto')} onclick={()=>showPublic(player.nickname,goal.id)}><Image size={18}/></button>{/if}</div>
        </div>{/each}
        {#if !Object.keys(player.stats).length&&!player.goals.length&&!player.last_work&&!player.last_sync}<p class="muted">{t('privatePlayer')}</p>{/if}
        {#if publicPhotoError}<p class="notice error" role="alert">{publicPhotoError}</p>{/if}
      </div>
    {/if}
  </dialog>
  <dialog class="dialog glass" bind:this={photoDialog}><header class="dialog-header"><h2>{t('goalPhoto')}</h2><button class="secondary" onclick={()=>photoDialog?.close()}>{t('close')}</button></header>{#if publicPhoto}<img class="public-photo" src={publicPhoto} alt={t('goalPhoto')}/>{/if}</dialog>
{/if}
{#if listing}<Listing card={listing.card} title={listing.title} nickname={w.nickname??''} onClose={()=>listing=null}/>{/if}
{#if error}<p class="notice error" role="alert">{error}</p>{/if}

{#snippet heading(title:string,subtitle:string)}<header class="page-heading"><h1>{title}</h1><p>{subtitle}</p></header>{/snippet}
{#snippet empty(Icon:typeof Target,title:string,body:string,label?:string,action?:()=>void)}
  <div class="empty glass"><span class="entry-icon"><Icon size={22}/></span><h3>{title}</h3><p>{body}</p>
    {#if label&&action}<button class="secondary" onclick={action}>{label}</button>{/if}
  </div>
{/snippet}
{#snippet metric(label:string,value:Money,color:string)}<div><p class="muted">{label}</p><strong class={color}>{money(value)}</strong></div>{/snippet}
{#snippet tripDetails(item:Farm)}
  {#if item.trips?.length}
    {@const trips=item.trips}
    <details class="disclosure">
      <summary>{t('farmTrips')} · {trips.length} · {trips.reduce((total,trip)=>total+trip.distance_m,0)/1000} km · {money(trips.reduce((total,trip)=>total+amount(trip.payout),0n))}</summary>
      <div class="stack">{#each trips as trip (trip.id)}
        <div class="row-detail">
          <div class="between"><span>{trip.cargo||t('farmTrips')}</span><strong class="positive">{money(trip.payout)}</strong></div>
          <p class="muted">{t('farmDistance')} {trip.distance_m/1000} km · {duration(trip.duration_s)}{trip.fuel_ml==null?'':' · '+t('farmFuel')+' '+trip.fuel_ml/1000+' L'}</p>
        </div>
      {/each}</div>
    </details>
  {/if}
{/snippet}
