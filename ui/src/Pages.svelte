<script lang="ts">
  import {tick} from 'svelte';
  import {achievementInfo,achievementText,achievementValue} from './achievement-details';
  import { ArrowDownLeft, ArrowLeftRight, ArrowUpRight, Archive, Boxes, ChevronLeft, ChevronRight, Clock, Filter, Image, MoreHorizontal, Plus, RefreshCw, Search, Target, Trophy, UserRound, Wallet } from 'lucide-svelte';
  import { api, amount, date, duration, kinds, message, money, net, progress, servers, signed, type Achievement, type Day, type Farm, type Money, type Row, type Workspace } from './api';
  import * as forms from './forms';
  import {canCapture, farmText, farmJobGuidance, hasResourceCounters} from './farm-mode';
  import {farmUiText,captureUiState,farmPrimary,manualIncomeAllowed,unknownCapture,type CaptureSnapshot} from './farm-ui-state';
  import FarmResources from './FarmResources.svelte';
  import type { FormSpec } from './forms';
  import Chart from './Chart.svelte';
  import { type ChartMetric } from './chart';
  import Photo from './Photo.svelte';
  import Listing from './Listing.svelte';
  import SharedGoals from './SharedGoals.svelte';
  import FarmCapture from './FarmCapture.svelte';
  import {summaryText} from './farm-session-report';
  import RowMenu from './RowMenu.svelte';
  import IdentityName from './IdentityName.svelte';
  import type { PlayerCosmetics } from './identity-cosmetics';
  import { tr, type Locale } from './i18n';
  import { uiText } from './ui-text';
  import {friendly,type FriendlyAction} from './friendly-actions';
  let listing=$state<{card:string;title:string}|null>(null);

  let {page,w,locale,open,run,revision}:{page:string;w:Workspace;locale:Locale;open:(spec:FormSpec)=>void;run:(name:string,data?:Record<string,unknown>)=>Promise<void>;revision:number}=$props();
  const t=(key:string)=>tr(locale,key);
  const ui=(text:string)=>uiText(locale,text);
  const f=(key:FriendlyAction)=>friendly(locale,key);
  let hasStock=$derived(w.stock.some(item=>item.units>0));
  let copiedNotice=$state('');
  let captureSnapshot=$state<CaptureSnapshot>(unknownCapture(''));
  let activeFarm=$derived(w.farm.filter(item=>item.state==='Running'||item.state==='Paused'));
  let farmJournal=$state<{session:string;server:string;rows:Row[];loading:boolean;failed:boolean}|null>(null);
  let journalRequest=0;
  const captureMode=(item:Farm)=>captureUiState(item,canCapture(item.title),w.server,captureSnapshot);
  async function showFarmJournal(item:Farm){
    const request=++journalRequest,server=w.server;
    farmJournal={session:item.id,server,rows:[],loading:true,failed:false};
    try{
      const result=await api.history(0,'',0,'newest');
      if(request===journalRequest&&w.server===server&&activeFarm.some(row=>row.id===item.id))farmJournal={session:item.id,server,rows:result.slice(0,10),loading:false,failed:false};
    }catch{if(request===journalRequest&&w.server===server)farmJournal={session:item.id,server,rows:[],loading:false,failed:true};}
  }
  function closeFarmJournal(){journalRequest++;farmJournal=null;}
  function jumpCaptureSettings(){const target=document.getElementById('farm-capture-settings');target?.scrollIntoView({block:'start'});target?.focus({preventScroll:true});}
  function farmPayout(item:Farm){
    const trips=item.trips??[];
    const latest=trips.reduce<typeof trips[number]|null>((current,trip)=>!current||trip.observed_at>current.observed_at?trip:current,null);
    const captured=captureSnapshot.server===w.server&&captureSnapshot.verified&&captureSnapshot.detailSession===item.id?captureSnapshot.recordedPayout:null;
    if(captured&&(!latest||captured.observedAt>=latest.observed_at))return {amount:captured.amount,at:captured.observedAt,recorded:true};
    return latest?{amount:latest.payout,at:latest.observed_at,recorded:false}:null;
  }
  function finishFarmSummary(item:Farm){
    open({...forms.finishFarm(w,item),description:[farmUiText(locale,'finishSummary'),forms.jobLabel(locale,item.title),duration(item.active_seconds),ui('Доходы')+' '+money(item.income),ui('Расходы')+' '+money(item.expense),ui('Чистая прибыль')+' '+signed(item.net)].join(' · ')});
  }
  let resourceIndex=$state<Set<string>>(new Set());
  function resourcesChanged(id:string,hasItems:boolean){
    const next=new Set(resourceIndex);
    if(hasItems)next.add(id);else next.delete(id);
    resourceIndex=next;
  }
  $effect(()=>{
    if(page!=='farm')return;
    const _revision=revision;const _server=w.server;
    let current=true;
    void api.farmCapture<{session:string;hasItems:boolean}[]>('resources-index')
      .then(rows=>{if(current&&Array.isArray(rows))resourceIndex=new Set(rows.filter(row=>row.hasItems).map(row=>row.session));})
      .catch(()=>{/* Eligible active jobs can still load/retry counters independently. */});
    return ()=>{current=false;};
  });
  let search=$state('');
  let sort=$state('newest');
  let jobReport=$derived.by(()=>{
    const groups=new Map<string,{count:number;seconds:number;income:bigint;expense:bigint}>();
    for(const session of w.farm.filter(item=>item.state==='Finished')){
      const title=session.title==='Автобусник'?'Водитель автобуса':session.title;
      const row=groups.get(title)??{count:0,seconds:0,income:0n,expense:0n};
      row.count++;row.seconds+=session.active_seconds;row.income+=amount(session.income);row.expense+=amount(session.expense);groups.set(title,row);
    }
    return [...groups].sort((a,b)=>b[1].seconds-a[1].seconds);
  });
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
  let achievementDialog=$state<HTMLDialogElement>();
  let selectedAchievementId=$state<string|null>(null);
  let selectedAchievement=$derived(w.achievements.find(item=>item.id===selectedAchievementId));
  async function inspectAchievement(item:Achievement){
    selectedAchievementId=item.id;
    await tick();
    achievementDialog?.showModal();
  }
  type Player={nickname:string;cosmetics?:PlayerCosmetics|null;server:string;static_id?:string|null;stats:Record<string,string>;goals:{id:string;title:string;percent:number|null;photo:boolean;target?:string|null}[];last_work:string|null;last_sync:number|null};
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
    open({name,title,description:f('linkExistingHint'),fields:[{key:'entry',label:f('operationId'),placeholder:f('operationIdPlaceholder')}],values:{id}});
  }
  async function copyOperationId(id:string){
    try{await navigator.clipboard.writeText(id);copiedNotice=f('copiedOperationId');error='';}
    catch(cause){copiedNotice='';error=message(cause);}
  }
</script>

{#if page==='goals'}
  {@render heading(ui("Цели"),ui("Запланируй то, что действительно важно."))}
  <div class="actions page-actions"><button class="primary" onclick={()=>open(forms.goal(w))}><Plus size={18}/> {ui("Новая цель")}</button>
    <button class="secondary" aria-pressed={archive} onclick={()=>archive=!archive}><Archive size={17} aria-hidden="true"/>{f(archive?'showActiveGoals':'showArchive')}</button></div>
  <div class="stack goal-gallery">
    {#each w.goals.filter(goal=>goal.archived===archive) as goal (goal.id)}
      {@const percent=goal.completed?100:progress(w.available,goal.price)}
      <article class="glass goal-item" class:main-goal={goal.main&&!goal.archived}>
        <Photo {locale} entity="goal" id={goal.id} title={goal.name}/>
        <div class="item-body"><div class="between"><h2>{goal.name}</h2>{#if goal.main}<span class="pill accent">{ui("Главная")}</span>{/if}</div>
          <p class="muted">{money(goal.price)}{goal.desired_date?' · '+goal.desired_date:''}
            {#if !goal.completed&&goal.forecast&&goal.forecast>0} {ui("· прогноз")} {goal.forecast} {ui("дн.")}{/if}</p>
          {#if goal.description}<p>{goal.description}</p>{/if}
          <progress value={percent} max="100" aria-label={ui("Накоплено")}></progress>
          <div class="between muted"><small>{goal.completed?ui("Куплено"):(ui("Осталось")+" ")+money(amount(goal.price)>amount(w.available)?amount(goal.price)-amount(w.available):0n)}</small><strong class="accent">{percent}%</strong></div>
        </div>
        <div class="row-actions">
          {#if !goal.archived&&!goal.completed}<button class="primary" onclick={()=>open(forms.purchaseGoal(w,goal))}>{f('goalPurchase')}</button>{/if}
          <RowMenu {locale} label={ui("Действия цели")}>
            <button onclick={()=>open(forms.goal(w,goal))}>{ui("Изменить")}</button>
            <button onclick={()=>run('goal-archive',{id:goal.id,enabled:!goal.archived})}>{goal.archived?ui("Восстановить"):ui("В архив")}</button>
            {#if !goal.archived&&!goal.completed}<button onclick={()=>useExisting('goal-link',goal.id,ui("Привязать расход к цели"))}>{ui("Привязать расход")}</button>{/if}
            {#if w.cloudActive}<button onclick={()=>run('goal-visibility',{id:goal.id,enabled:!goal.is_public,photo:false})}>{goal.is_public?ui("Скрыть от игроков"):ui("Опубликовать цель")}</button>{#if goal.is_public}<button onclick={()=>run('goal-visibility',{id:goal.id,enabled:true,photo:!goal.public_photo})}>{goal.public_photo?ui("Скрыть фото"):ui("Показать фото")}</button>{/if}{/if}
          </RowMenu>
        </div>
      </article>
    {:else}{@render empty(Target,archive?ui("Архив пока пуст"):ui("Пока нет целей"),archive?ui("Архивные цели появятся здесь."):ui("Добавь то, на что хочешь накопить."))}{/each}
  </div>
  {#if !archive}<SharedGoals {locale} connected={w.cloudActive}/>{/if}
{:else if page==='trade'||page==='stock'}
  <header class="page-heading"><h1>{page==='stock'?ui("Склад"):ui("Перекуп")}</h1>{#if page==='stock'}<p>{ui("Партии, остатки и фотографии товаров.")}</p>{/if}</header>
  <div class="actions page-actions"><button class={hasStock?'secondary':'primary'} onclick={()=>open(forms.stock(w,false))}><Plus size={18} aria-hidden="true"/> {f('recordPurchase')}</button>
    <button class={hasStock?'primary':'secondary'} disabled={!hasStock} title={f(hasStock?'saleHint':'noStock')} aria-describedby={!hasStock?'stock-sale-hint':undefined} onclick={()=>open(forms.stock(w,true))}><Plus size={18} aria-hidden="true"/> {f('sellFromStock')}</button>
    {#if !hasStock}<small class="muted" id="stock-sale-hint">{f('noStock')}</small>{/if}</div>
  {#if page==='trade'}
    <section class="glass review-trade-summary" aria-label={f('tradeOverview')}>
      <div class="review-trade-primary">
        {@render metric(ui("Чистая прибыль"),w.trade.profit,'positive')}{@render metric(f('investedStock'),w.trade.in_stock,'accent')}{@render metric(ui("Выручка"),w.trade.revenue,'')}
      </div>
      <details class="review-trade-details">
        <summary>{f('tradeFeesLosses')}</summary>
        <div class="review-trade-secondary">{@render metric(ui("Комиссии"),w.trade.commission,'')}{@render metric(ui("Убытки"),w.trade.losses,'negative')}</div>
      </details>
    </section>
    <div class="segment inline" role="group" aria-label={ui("Перекуп")}><button class:active={!legacy} aria-pressed={!legacy} title={f('stockTabHint')} onclick={()=>legacy=false}>{ui("Склад")}</button><button class:active={legacy} aria-pressed={legacy} title={f('legacyTabHint')} onclick={()=>legacy=true}>{ui("Индивидуальные сделки")}</button></div>
  {/if}
  {#if page==='stock'||!legacy}
    <div class="toolbar"><label class="input-wrap search"><Search size={17}/><input aria-label={ui("Поиск товара")} placeholder={ui("Поиск товара")} bind:value={search}/></label>
      <select aria-label={ui("Остаток товаров")} bind:value={stockFilter}><option value="all">{ui("Все товары")}</option><option value="available">{ui("В наличии")}</option><option value="sold">{ui("Проданные")}</option></select>
      <select aria-label={ui("Сортировка товаров")} bind:value={stockSort}><option value="name">{ui("По названию")}</option><option value="cost">{ui("По стоимости")}</option><option value="units">{ui("По количеству")}</option></select></div>
    {#if w.stock.length&&page==='stock'}
      <div class="stock-totals" aria-label={ui("Итоги отфильтрованного склада")}><span>{products.length} {ui("поз.")}</span>
        <span>{products.reduce((total,item)=>total+item.units,0)} {ui("шт.")}</span>
        <strong>{money(products.reduce((total,item)=>total+amount(item.cost),0n))}</strong></div>
    {/if}
    <div class="stack stock-gallery" class:compact-stock={products.length<=12}>
      {#each products as item (item.id)}
        <article class="glass list-row tall stock-card">
          <Photo {locale} entity="trade" id={item.id} title={item.name}/>
          <div class="item-body"><h3>{item.name}</h3><p class="muted review-stock-values">{item.units} {ui("шт.")} · {f('stockCostLabel')}: {money(item.cost)}</p></div>
          <span class:positive={item.units>0} class="pill">{item.units>0?ui("В наличии"):ui("Продано")}</span>
          <div class="row-actions"><button class="primary" disabled={item.units<=0} onclick={()=>open(forms.stock(w,true,item))}>{f('sellStockItem')}</button>
            <RowMenu {locale} label={f('stockItemActions')}>
              <button onclick={()=>open(forms.stock(w,false,item))}>{f('stockBatch')}</button>
              <button disabled={item.units<=0} onclick={()=>listing={card:item.id,title:item.name}}>{f('prepareListing')}</button>
            </RowMenu></div>
        </article>
      {:else}{@render empty(Boxes,search||stockFilter!=='all'?ui("Товары не найдены"):ui("Склад пока пуст"),
        search||stockFilter!=='all'?ui("Проверь название и остаток."):ui("Добавь первую партию."),
        search||stockFilter!=='all'?ui("Сбросить фильтры"):ui("Записать покупку"),
        ()=>{if(search||stockFilter!=='all'){search='';stockFilter='all';}else open(forms.stock(w,false));})}{/each}
    </div>
  {:else}
    <div class="actions"><button class="secondary" onclick={()=>open(forms.legacyTrade(w,'add'))}><Plus size={17}/> {ui("Индивидуальная покупка")}</button></div>
    {#each w.trades as item (item.id)}
      <article class="glass list-row tall">
        <Photo {locale} entity="trade" id={item.id} title={item.title}/>
        <div class="item-body"><h3>{item.title}</h3><p class="muted">{ui("Закупка")} {money(item.purchase)} {ui("· Расходы")} {money(item.expenses)}</p></div>
        <strong class:positive={Number(item.profit)>0} class:negative={Number(item.profit)<0}>{item.removed?ui("В архиве"):item.sale===null?ui("В продаже"):money(item.profit)}</strong>
        <div class="row-actions">
          {#if !item.removed&&item.sale===null}<button class="primary" onclick={()=>open(forms.legacyTrade(w,'sell',item))}>{f('stockSaleRecord')}</button>{/if}
          <RowMenu {locale} label={ui("Действия сделки")}>
            <button onclick={()=>open(forms.legacyTrade(w,'edit',item))}>{ui("Изменить")}</button><button onclick={()=>listing={card:item.id,title:item.title}}>{f('prepareListing')}</button>
            <button onclick={()=>open(forms.legacyTrade(w,'expense',item))}>{ui("Добавить расход")}</button>
            <button onclick={()=>useExisting('trade-link',item.id,ui("Привязать расход к сделке"))}>{ui("Привязать расход")}</button>
          </RowMenu>
        </div>
      </article>
    {:else}{@render empty(Boxes,ui("Индивидуальных сделок пока нет"),ui("Записывай покупки и продажи в журнале."))}{/each}
  {/if}
{:else if page==='farm'}
  {@render heading(ui("Фарм"),farmText(locale,'intro'))}
  <div class="actions page-actions"><button class={activeFarm.length?'secondary':'primary'} onclick={()=>open(forms.startFarm(w))}><Plus size={18}/> {activeFarm.length?farmUiText(locale,'startAnother'):ui("Начать сессию")}</button></div>
  {#each activeFarm as item (item.id)}
    {@const captureState=captureMode(item)}
    {@const allowManual=manualIncomeAllowed(captureState,w.server,captureSnapshot,activeFarm.some(row=>row.state==='Running'&&canCapture(row.title)))}
    {@const primary=farmPrimary(item,allowManual?'off':captureState==='off'?'unknown':captureState)}
    {@const payout=farmPayout(item)}
    <article class="glass card farm-card">
      {#if item.needsConfirmation}
        <h2>{forms.jobLabel(locale,item.title)}</h2><p class="muted">{ui("Работа продолжалась, пока NEXORA была закрыта?")}</p>
        <div class="actions"><button class="primary" onclick={()=>run('farm-confirm',{id:item.id,enabled:true})}>{ui("Учесть прошедшее время")}</button>
          <button class="secondary" onclick={()=>run('farm-confirm',{id:item.id,enabled:false})}>{ui("Поставить на паузу")}</button></div>
      {:else}

      <p class={item.state==='Running'?'positive':'muted'}><span class="status-dot"></span> {item.state==='Running'?ui("Активная сессия"):ui("На паузе")} · {forms.jobLabel(locale,item.title)}</p>
      <div class="live-numbers"><strong>{duration(item.active_seconds)}</strong><strong class={Number(item.net)<0?'negative':'positive'}>{signed(item.net)}</strong><span>{item.hourly==null?'—':money(item.hourly)+('/'+ui('ч'))}</span></div>
      <div class="farm-job-mode"><span class="pill" class:accent={captureState==='enabled'}>{farmUiText(locale,captureState)}</span>
        <p class="muted">{farmJobGuidance(locale,item.title)}</p>
        <p>{farmUiText(locale,'sessionIncome')} · <strong>{money(item.income)}</strong></p>
        {#if payout}<p class="muted">{farmUiText(locale,payout.recorded?'lastPayout':'lastTripReport')} · {money(payout.amount)} · {date(payout.at)}</p>{:else}<small class="muted">{farmUiText(locale,'payoutUnknown')}</small>{/if}
      </div>
      <div class="actions farm-money-actions">
        {#if allowManual}<button class={primary==='income'?'primary':'secondary'} onclick={()=>open(forms.farmEntry(w,item,'income'))}><ArrowDownLeft size={16}/> {farmText(locale,'income')}</button>{/if}
        <button class={primary==='journal'?'primary':'secondary'} onclick={()=>void showFarmJournal(item)}>{farmUiText(locale,'journal')}</button>
        <button class="secondary" onclick={()=>open(forms.farmEntry(w,item,'expense'))}><ArrowUpRight size={16}/> {farmText(locale,'expense')}</button>
      </div>
      {#if !allowManual}<p class="muted">{farmUiText(locale,captureState==='off'?'otherCapture':'journalRule')}</p><button class="text-button" onclick={jumpCaptureSettings}>{farmUiText(locale,'settings')}</button>{:else if canCapture(item.title)}<small class="muted">{farmText(locale,'verifyJournal')}</small>{/if}
      {#if farmJournal?.session===item.id&&farmJournal.server===w.server}
        <section class="row-detail farm-journal" aria-label={farmUiText(locale,'journal')}>
          <div class="between"><strong>{farmUiText(locale,'journal')}</strong><button class="text-button" onclick={closeFarmJournal}>{t('close')}</button></div>
          <p class="muted">{farmUiText(locale,'journalIntro')}</p>
          {#if farmJournal.loading}<p role="status">{farmUiText(locale,'journalLoading')}</p>
          {:else if farmJournal.failed}<p role="alert">{farmUiText(locale,'journalError')}</p><button class="secondary" onclick={()=>void showFarmJournal(item)}>{farmText(locale,'retry')}</button>
          {:else}{#each farmJournal.rows as row (row.id)}
            <div class="between"><div><strong>{row.comment||row.category||ui(kinds[row.kind])||ui('Операция')}</strong><small class="muted">{ui(kinds[row.kind])} · {date(row.date)}</small></div><span>{[3,4,8,11].includes(row.kind)?'−':[2,5,9].includes(row.kind)?'+':''}{money(row.amount)}</span></div>
          {:else}<p class="muted">{farmUiText(locale,'journalEmpty')}</p>{/each}{/if}
        </section>
      {/if}
      {#if hasResourceCounters(item.title)||resourceIndex.has(item.id)}
        <FarmResources session={item} {locale} onChanged={resourcesChanged}/>
      {/if}
      <div class="actions"><button class={primary==='resume'?'primary':'secondary'} onclick={()=>run('farm-state',{id:item.id,state:item.state==='Running'?1:0})}>{f(item.state==='Running'?'pauseSession':'resumeSession')}</button>
        <button class="secondary" onclick={()=>finishFarmSummary(item)}>{f('finishSession')}</button>
        <RowMenu {locale} label={f('farmActionMenu')}>
          <button onclick={()=>open(forms.editFarm(item))}>{f('editSession')}</button>
          <button onclick={()=>useExisting('farm-link',item.id,ui("Привязать операцию к фарму"))}>{ui("Привязать операцию")}</button>
          <button onclick={()=>report('farm-state',ui("Отменить игровую сессию?"),{id:item.id,state:'3'},ui("Отменить сессию"),true)}>{f('cancelSession')}</button>
        </RowMenu></div>
      {@render tripDetails(item)}
      {/if}
    </article>
  {:else}{@render empty(Clock,ui("Активной сессии нет"),ui("Начни сессию, чтобы видеть время и доход в час."))}{/each}
  <FarmCapture {w} {locale} {open} onCaptureState={snapshot=>captureSnapshot=snapshot}/>
  {#if jobReport.length}<section class="glass card"><h2>{ui('Отчёт по профессиям')}</h2>
    {#each jobReport as [title,row]}<div class="row-detail"><div class="between"><strong>{forms.jobLabel(locale,title)}</strong><strong class:positive={row.income>=row.expense} class:negative={row.income<row.expense}>{signed(row.income-row.expense)}</strong></div>
      <p class="muted">{ui('Сессий')} {row.count} · {duration(row.seconds)} · {ui('Доходы')} {money(row.income)} · {ui('Расходы')} {money(row.expense)}{#if row.seconds>0} · {money((row.income-row.expense)*3600n/BigInt(row.seconds))}/{ui('ч')}{/if}</p></div>{/each}
  </section>{/if}
  <h2 class="section-title">{ui("Недавние сессии")}</h2>
  {#each w.farm.filter(item=>item.state==='Finished'||item.state==='Cancelled') as item (item.id)}
    <article class="glass card"><div class="between"><strong>{forms.jobLabel(locale,item.title)}</strong><span class="muted">{duration(item.active_seconds)}</span>
      <div><small class="muted">{ui('Чистая прибыль')}</small><strong class={Number(item.net)<0?'negative':'positive'} style="display:block">{signed(item.net)}</strong></div>{#if item.state==='Finished'}<button class="secondary" onclick={()=>open({name:'farm-summary-view',title:summaryText(locale,'title'),fields:[],values:{id:item.id}})}>{summaryText(locale,'details')}</button>{/if}<button class="text-button" title={f('editSession')} onclick={()=>open(forms.editFarm(item))}>{f('editSession')}</button></div><p class="muted">{ui('Доходы')} {money(item.income)} · {ui('Расходы')} {money(item.expense)}</p>{@render tripDetails(item)}
      {#if resourceIndex.has(item.id)}<FarmResources session={item} {locale} historical onChanged={resourcesChanged}/>{/if}
    </article>
  {:else}<p class="muted">{ui("Завершённые сессии появятся здесь.")}</p>{/each}
{:else if page==='accounts'}
  {@render heading(ui("Баланс"),ui("Все деньги в одном месте."))}
  <article class="glass card account-card"><p class="muted">{ui("Общий баланс")}</p><strong>{money(w.available)}</strong>
    <div class="actions"><button class="primary" onclick={()=>open(forms.reconcile(w))}>{f('checkBalance')}</button>
      <button class="secondary" onclick={()=>open(forms.entry(w,'income'))}>{f('recordIncome')}</button>
      <button class="secondary" onclick={()=>open(forms.entry(w,'expense'))}>{f('recordExpense')}</button>
    </div>
  </article>
  {#if w.advanced&&(w.accounts.length||w.archived.length)}
    <details class="glass card disclosure"><summary>{ui("Исторические счета")}</summary>
      <p class="muted">{ui("Старые записи сохранены. Внутренние остатки больше не соответствуют отдельным кошелькам в игре.")}</p>
      {#each [...w.accounts,...w.archived] as item (item.id)}
        <div class="between row-detail"><span>{item.name}{#if !item.available} · {ui("В капитале")}{/if}</span><strong>{money(item.balance)}</strong></div>
      {/each}
    </details>
  {/if}
{:else if page==='history'||page==='income'||page==='expense'}
  {@render heading(page==='history'?ui("История"):page==='income'?ui("Доходы"):ui("Расходы"),ui("Операции и изменения баланса."))}
  <div class="actions page-actions">
    {#if page==='history'}<button class="secondary" onclick={()=>open(forms.entry(w,'expense'))}>{f('recordExpense')}</button>{/if}
    <button class="primary" onclick={()=>open(forms.entry(w,page==='expense'?'expense':'income'))}><Plus size={17}/>{f(page==='expense'?'recordExpense':'recordIncome')}</button>
  </div>
  {#if page==='expense'}
    <details class="glass card disclosure"><summary>{ui("Шаблоны расходов")}</summary>
      <button class="secondary" onclick={()=>open({name:'template-add',title:ui("Новый шаблон"),fields:[{key:'title',label:ui("Название")},{key:'amount',label:ui("Сумма"),type:'number'},{key:'category',label:ui("Категория"),required:false},{key:'comment',label:ui("Комментарий"),required:false}]})}>{f('newExpenseTemplate')}</button>
      {#each w.templates as item,index}
        <div class="between row-detail"><button class="text-button" title={f('useExpenseTemplate')} onclick={()=>{const form=forms.entry(w,'expense');form.values={...form.values,...item};open(form)}}>{item.title} · {money(item.amount)}</button>
          <button class="secondary" onclick={()=>run('template-remove',{index})}>{f('removeExpenseTemplate')}</button></div>
      {/each}
    </details>
  {/if}
  <div class="toolbar"><label class="input-wrap search"><Search size={17}/><input aria-label={ui("Поиск операций")} placeholder={ui("Название, счёт или категория")} bind:value={search} oninput={()=>offset=0}/></label>
    <select aria-label={ui("Порядок операций")} bind:value={sort} onchange={()=>offset=0}><option value="newest">{ui("Сначала новые")}</option><option value="oldest">{ui("Сначала старые")}</option><option value="amount">{ui("По сумме")}</option></select>
  </div>
  {#if copiedNotice}<p class="notice" role="status">{copiedNotice}</p>{/if}
  <div class="stack history-list">
    {#each rows.slice(0,50) as row (row.id)}
      {@const outgoing=[3,4,8,11].includes(row.kind)}
      {@const incoming=[2,5,9].includes(row.kind)}
      <article class="glass list-row">
        <span class="entry-icon" class:positive={incoming} class:negative={outgoing}>{#if incoming}<ArrowDownLeft size={19}/>{:else if outgoing}<ArrowUpRight size={19}/>{:else}<ArrowLeftRight size={17}/>{/if}</span>
        <div class="item-body"><h3>{row.comment||row.category||ui(kinds[row.kind])||ui("Операция")}</h3>
          <p class="muted">{ui(kinds[row.kind])}{[6,7,8].includes(row.kind)&&(row.debit||row.credit)?' · '+[row.debit,row.credit].filter(Boolean).join(' → '):''} · {date(row.date)}</p></div>
        <strong class:negative={outgoing} class:positive={incoming}>{outgoing?'−':incoming?'+':''}{money(row.amount)}</strong>
        {#if [1,2,3,6,10].includes(row.kind)}
          <RowMenu {locale} label={ui("Действия операции")}>
            <button onclick={()=>open(forms.entry(w,'edit',row))}>{ui("Изменить")}</button>
            <button onclick={()=>report('entry-edit',ui("Эффект операции будет снят с баланса."),{id:row.id,version:String(row.version),enabled:true},ui("Отменить операцию"),true)}>{ui("Отменить операцию")}</button>
            <button onclick={()=>void copyOperationId(row.id)}>{f('copyOperationId')}</button>
          </RowMenu>
        {/if}
      </article>
    {:else}{@render empty(Filter,ui("Операций пока нет"),search?ui("Попробуй изменить условия поиска."):ui("Записи появятся здесь после первой операции."))}{/each}
  </div>
  {#if offset>0||rows.length>50}<div class="actions"><button class="secondary" disabled={!offset} onclick={()=>offset=Math.max(0,offset-50)}><ChevronLeft size={16}/> {ui("Назад")}</button><button class="secondary" disabled={rows.length<=50} onclick={()=>offset+=50}>{ui("Далее")} <ChevronRight size={16}/></button></div>{/if}
{:else if page==='analytics'}
  {@render heading(ui("Аналитика"),ui("Динамика капитала и источники заработка."))}
  <div class="toolbar"><select aria-label={ui("Период")} bind:value={period}><option value="1">{ui("Сегодня")}</option><option value="7">{ui("7 дней")}</option><option value="14">{ui("14 дней")}</option><option value="30">{ui("30 дней")}</option><option value="365">{ui("Год")}</option><option value="all">{ui("Всё время")}</option><option value="custom">{ui("Свой период")}</option></select>
    {#if period==='custom'}<input type="date" aria-label={ui("С")} bind:value={from}/><input type="date" aria-label={ui("По")} bind:value={to}/>{/if}
    <select aria-label={ui("Показатель")} bind:value={metrics}><option value="capital">{ui("Капитал")}</option><option value="income">{ui("Доходы")}</option><option value="expense">{ui("Расходы")}</option><option value="realized_trade">{f('tradeProfit')}</option><option value="profit">{ui("Чистая прибыль")}</option></select></div>
  <section class="glass metrics">
    {@render metric(ui("Доходы"),(days??w.days).reduce((sum,item)=>sum+amount(item.income),0n).toString(),'positive')}
    {@render metric(ui("Расходы"),(days??w.days).reduce((sum,item)=>sum+amount(item.expense),0n).toString(),'negative')}
    {@render metric(ui("Результат"),(days??w.days).reduce((sum,item)=>sum+net(item),0n).toString(),'accent')}
  </section>
  <section class="glass card"><Chart days={days??w.days} metric={metrics} {locale} interactive/></section>
  {#if categories.length}<h2 class="section-title">{ui("По категориям")}</h2>
    {#each categories as [category,income,expense]}<article class="glass list-row"><strong class="item-body">{category||ui("Без категории")}</strong><span class="positive">{money(income)}</span><span class="negative">{money(expense)}</span></article>{/each}
  {/if}
{:else if page==='assets'}
  {@render heading(t('assets'),ui('Транспорт, недвижимость и другое имущество.'))}
  <section class="glass card"><p class="muted">{ui('Стоимость имущества')}</p><h2>{money(w.assets.reduce((total,item)=>total+amount(item.asset.value),0n))}</h2></section>
  <div class="actions page-actions"><button class="primary" onclick={()=>open(forms.rentalAsset())}><Plus size={17}/>{ui('Добавить имущество')}</button></div>
  <div class="stack">{#each w.assets as {asset,rentals} (asset.id)}
    <article class="glass list-row"><Photo {locale} entity="rental" id={asset.id} title={asset.title}/><div class="item-body"><h3>{asset.title}</h3><p class="muted">{ui(asset.category||'Другое')}{rentals.some(item=>!item.ended)?' · '+ui('В аренде'):''}</p></div><strong>{money(asset.value)}</strong>
      <RowMenu {locale} label={ui('Действия имущества')}><button onclick={()=>open(forms.rentalAsset(asset))}>{ui('Изменить')}</button>{#if !rentals.some(item=>!item.ended)}<button onclick={()=>open(forms.rentalStart(asset.id))}>{f('openRentalRecord')}</button>{/if}</RowMenu>
    </article>
  {:else}{@render empty(Boxes,ui('Имущества пока нет'),ui('Добавьте транспорт, дом или другую собственность.'),ui('Добавить имущество'),()=>open(forms.rentalAsset()))}{/each}</div>
{:else if page==='rentals'}
  {@render heading(ui("Аренда"),ui("Имущество, действующие договоры и платежи."))}
  <div class="actions page-actions"><button class="primary" onclick={()=>open(forms.rentalAsset())}><Plus size={17} aria-hidden="true"/> {f('addAsset')}</button></div>
  {#each w.assets as {asset,rentals} (asset.id)}
    <section class="glass card">
      <div class="list-row bare"><Photo {locale} entity="rental" id={asset.id} title={asset.title}/>
        <div class="item-body"><h2>{asset.title}</h2><p class="muted">{asset.category} · {money(asset.value)}</p></div>
        <button class="primary" disabled={rentals.some(item=>!item.ended)} title={f(rentals.some(item=>!item.ended)?'rentalActiveHint':'openRentalRecord')} onclick={()=>open(forms.rentalStart(asset.id))}>{f('openRentalRecord')}</button></div>
      {#each rentals as item (item.id)}
        <article class="row-detail"><div class="between"><strong>{item.renter}</strong><small class="muted">{item.ended?ui("Завершён"):(ui("До")+" ")+date(item.due)}</small></div>
          <p class="muted">{money(item.rate)} {ui("за")} {item.period_days} {ui("дн. · Получено")} {money(item.paid)} {ui("· Расходы")} {money(item.costs)}</p>
          <details class="disclosure" ontoggle={(event)=>{if(event.currentTarget.open)void checkPayments(item.id)}}>
            <summary>{ui("История платежей")}</summary>
            {#each payments[item.id]??[] as payment}<div class="between"><span>{date(payment.date)} · {payment.account} · {payment.note}</span>
              <strong class={payment.expense?'negative':'positive'}>{payment.expense?'−':'+'}{money(payment.amount)}</strong></div>
            {:else}<p class="muted">{ui("Платежей пока нет.")}</p>{/each}
          </details>
          {#if !item.ended}<div class="actions"><button class="secondary" onclick={()=>open(forms.rentalEntry(w,item,false))}>{f('recordRentalPayment')}</button>
            <button class="secondary" onclick={()=>open(forms.rentalEntry(w,item,true))}>{f('recordRentalCost')}</button>
            <button class="secondary" onclick={()=>open(forms.rentalExtend(item))}>{f('extendRental')}</button>
            <button class="text-button" onclick={()=>report('rental-end',item.renter,{id:item.id},ui("Завершить договор"))}>{f('endRental')}</button></div>{/if}
        </article>
      {/each}
    </section>
  {:else}{@render empty(Boxes,ui("Имущества пока нет"),ui("Добавь имущество, чтобы оформить первый договор."),ui("Добавить имущество"),()=>open(forms.rentalAsset()))}{/each}
{:else if page==='achievements'}
  {@render heading(ui("Достижения"),ui("Вехи твоего финансового пути."))}
  <div class="achievement-grid">
    {#each w.achievements as item (item.id)}
      {@const percent=progress(item.progress,item.target)}
      {@const info=achievementInfo(item.id,locale)}
      <button type="button" class="glass card achievement achievement-button" onclick={()=>inspectAchievement(item)}
        aria-label={(info?.title??item.name)+' · '+achievementText(locale,'details')}>
        <span class="entry-icon" class:positive={percent===100}><Trophy size={20}/></span><span class="item-body">
        <span class="muted achievement-category">{item.category}</span><strong>{info?.title??item.name}</strong>
        <progress value={percent} max="100" aria-label={ui("Прогресс")}></progress>
        <small class="muted">{percent===100?ui("Открыто"):percent+ui("% выполнено")}</small></span>
        <ChevronRight size={15} aria-hidden="true"/>
      </button>
    {/each}
  </div>
  <dialog class="dialog glass achievement-dialog" aria-labelledby="achievement-name" bind:this={achievementDialog} onclose={()=>selectedAchievementId=null}>
    {#if selectedAchievement}
      {@const item=selectedAchievement}
      {@const info=achievementInfo(item.id,locale)}
      {@const percent=progress(item.progress,item.target)}
      <header class="dialog-header"><div><p>{item.category}</p><h2 id="achievement-name">{info?.title??item.name}</h2></div><button class="secondary" onclick={()=>achievementDialog?.close()}>{t('close')}</button></header>
      <div class="achievement-detail">
        <span class="entry-icon" class:positive={percent===100}><Trophy size={26}/></span>
        <span class="pill" class:positive={percent===100}>{achievementText(locale,percent===100?'unlocked':'locked')}</span>
        {#if info}<p>{info.description}</p>{/if}
        <dl><div><dt>{achievementText(locale,'current')}</dt><dd>{achievementValue(item.progress,info?.unit??'count',locale)}</dd></div>
        <div><dt>{achievementText(locale,'target')}</dt><dd>{achievementValue(item.target,info?.unit??'count',locale)}</dd></div></dl>
        <progress value={percent} max="100" aria-label={ui("Прогресс")}></progress>
        <small class="muted">{percent}%</small>
      </div>
    {/if}
  </dialog>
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
        <button class="glass player-card" class:rank-featured={page==='rankings'&&directoryPage+index<3&&Boolean(player.stats[rank])} onclick={()=>{publicPhotoError='';selectedPlayer=player;profileDialog?.showModal()}}>
          <span class="entry-icon"><UserRound size={20}/></span>
          <span class="player-title"><strong><IdentityName nickname={player.nickname} cosmetics={player.cosmetics} {locale} prefix={page==='rankings'?(directoryPage+index+1)+'. ':''}/></strong>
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
      <header class="dialog-header"><div><h2 id="public-player-name"><IdentityName nickname={player.nickname} cosmetics={player.cosmetics} {locale}/></h2><p>{player.server}{player.static_id?' · #'+player.static_id:''}</p></div><button class="secondary" onclick={()=>profileDialog?.close()}>{t('close')}</button></header>
      <div class="stack">
        {#each Object.entries(player.stats) as [key,value]}<div class="player-detail between"><span>{statNames[key]?t(statNames[key]):key}</span><strong>{statValue(key,value)}</strong></div>{/each}
        {#if player.last_work}<div class="player-detail between"><span>{t('lastWork')}</span><strong>{player.last_work}</strong></div>{/if}
        {#if player.last_sync}<div class="player-detail between"><span>{t('lastSync')}</span><time>{new Date(player.last_sync*1000).toLocaleString(locale)}</time></div>{/if}
        {#each player.goals as goal}<div class="player-detail between"><span>{goal.title}{goal.percent==null?'':' · '+goal.percent+'%'}</span>
          <div class="actions">{#if goal.target}<button class="secondary" onclick={()=>copyGoal(goal)}>{t('copyGoal')}</button>{/if}
          {#if goal.photo}<button class="icon-button" title={t('goalPhoto')} aria-label={t('goalPhoto')} onclick={()=>showPublic(player.nickname,goal.id)}><Image size={18}/></button>{/if}</div>
        </div>{/each}
        {#if !Object.keys(player.stats).length&&!player.goals.length&&!player.last_work&&!player.last_sync}<p class="muted">{t('privatePlayer')}</p>{/if}
        {#if publicPhotoError}<p class="notice error" role="alert">{publicPhotoError}</p>{/if}
      </div>
    {/if}
  </dialog>
  <dialog class="dialog glass" bind:this={photoDialog}><header class="dialog-header"><h2>{t('goalPhoto')}</h2><button class="secondary" onclick={()=>photoDialog?.close()}>{t('close')}</button></header>{#if publicPhoto}<img class="public-photo" src={publicPhoto} alt={t('goalPhoto')}/>{/if}</dialog>
{/if}
{#if listing}<Listing {locale} card={listing.card} title={listing.title} nickname={w.nickname??''} onClose={()=>listing=null}/>{/if}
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

<style>
  .review-trade-summary{padding:12px 16px;display:grid;gap:7px;min-width:0}
  .review-trade-primary,.review-trade-secondary{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px}
  .review-trade-secondary{grid-template-columns:repeat(2,minmax(0,1fr));padding-top:6px}
  .review-trade-primary>div,.review-trade-secondary>div{min-width:0;overflow-wrap:anywhere}
  .review-trade-primary p,.review-trade-secondary p{margin:0 0 4px;font-size:.82rem}
  .review-trade-primary strong,.review-trade-secondary strong{font-size:1rem;line-height:1.25;font-variant-numeric:tabular-nums}
  .review-trade-details summary{cursor:pointer;padding:3px 0;color:var(--muted);font-size:.82rem}
  .review-stock-values{overflow-wrap:anywhere}
  @media(max-width:440px){.review-trade-summary{padding:10px 12px}.review-trade-primary{gap:6px}.review-trade-primary strong{font-size:.9rem}}
  .achievement-button{min-width:0;text-align:left;justify-content:flex-start;align-items:flex-start;gap:10px;min-height:114px;width:100%;font-weight:400}
  .achievement-button:hover{border-color:var(--accent-line)}
  .achievement-button .item-body{display:grid;gap:6px;min-width:0;flex:1;overflow-wrap:anywhere}
  .achievement-category{font-size:.82rem}
  .achievement-button :global(svg){flex:none}
  .achievement-button strong{font-size:1.03rem;line-height:1.25}
  .achievement-button progress,.achievement-detail progress{width:100%;min-width:0}
  .achievement-dialog>.dialog-header{margin-bottom:14px}
  .achievement-dialog>.dialog-header>button{flex:none}
  .achievement-detail{display:grid;gap:12px;justify-items:start}
  .achievement-detail dl{display:grid;gap:8px;width:100%;margin:0}
  .achievement-detail dl>div{display:flex;align-items:center;justify-content:space-between;gap:10px;border:1px solid var(--line);border-radius:12px;padding:10px 12px;background:var(--accent-soft)}
  .achievement-detail dd{margin:0;font-weight:650;white-space:nowrap}
  .achievement-detail dt{color:var(--muted)}
  .farm-journal{display:grid;gap:8px;min-width:0;overflow-wrap:anywhere}
  .farm-journal>.between{gap:12px;align-items:flex-start}
  .farm-journal>.between>div{display:grid;gap:3px;min-width:0;overflow-wrap:anywhere}
  .farm-journal>.between>span{flex:none;white-space:nowrap}
</style>
