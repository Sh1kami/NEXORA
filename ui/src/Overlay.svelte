<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { ArrowDownLeft, ArrowLeft, ArrowRight, ArrowUpRight, Clock3, Gamepad2, X } from 'lucide-svelte';
  import { api, amount, duration, message, money, net, progress, signed, type Workspace } from './api';
  import Chart from './Chart.svelte';
  import PhotoPreview from './PhotoPreview.svelte';
  import { backdropStrength } from './appearance';
  import { type Locale } from './i18n';
  import { uiText } from './ui-text';
  import {jobLabel} from './forms';
  import {canCapture, farmText} from './farm-mode';
  import IdentityName from './IdentityName.svelte';
  import type { PlayerCosmetics } from './identity-cosmetics';
  let {view,widget,w,refresh,locale}:{view:string;widget:string;w:Workspace;refresh:()=>Promise<void>;locale:Locale}=$props();
  const ui=(text:string)=>uiText(locale,text);
  let quick=$state<'income'|'expense'|null>(null);
  let value=$state('');
  let category=$state('');
  let error=$state('');
  let busy=$state(false);
  let preferredGoal=$state<string|null>(null);
  let opacity=$state(.95);
  let scale=$state(1);
  let background=$state(true);
  let outline=$state(false);
  let controlsVisible=$state(false);
  let controlsRequested=false;
  let controlsGeneration=0;
  let collapseTimer:ReturnType<typeof setTimeout>|undefined;
  let capturePulseSession=$state('');
  let pulseTimer:ReturnType<typeof setTimeout>|undefined;
  let preferredAccount=$derived(w.accounts.find(account=>account.id===w.lastAccount)??w.accounts[0]);
  let farm=$derived(w.farm.find(s=>s.state==='Running')??w.farm.find(s=>s.state==='Paused'));
  let goal=$derived(w.goals.find(g=>g.id===preferredGoal&&!g.archived&&!g.completed)??w.goals.find(g=>g.main&&!g.archived&&!g.completed)??w.goals.find(g=>!g.archived&&!g.completed));
  const labels:Record<string,string>={balance:'Баланс',goals:'Цели',farm:'Фарм',trade:'Перекуп',goal:'Цель',flows:'Доходы и расходы',hourly:'Заработок в час',players:'Игроки',rankings:'Рейтинги',chart:'График капитала'};
  type Player={nickname:string;cosmetics?:PlayerCosmetics|null;stats:Record<string,string>};
  let players=$state<Player[]>([]);
  async function settings(){
    const prefs=await api.preferences();
    preferredGoal=String(prefs.widget_goal??'');
    const index=Object.keys(labels).indexOf(widget);
    const row=(JSON.parse(String(prefs.widgets_layout??'[]')) as {opacity?:number;zoom?:number;background?:boolean;outline?:boolean;blur?:number|null}[])[index];
    opacity=(row?.opacity??244)/255;scale=Math.min(1.6,Math.max(.8,row?.zoom??1));outline=row?.outline===true;
    background=row?.background!==false;
    const strength=!background?0:row?.blur??backdropStrength(prefs);
    await api.native('backdrop-radius',{strength});
    if(widget==='farm'&&controlsRequested)await api.native('widget-expanded',{expanded:true});
  }
  function controls(show:boolean){
    if(view!=='widget'||controlsRequested===show)return;
    controlsRequested=show;
    if(widget!=='farm'){controlsVisible=show;return;}
    const generation=++controlsGeneration;
    clearTimeout(collapseTimer);
    const animate=!document.documentElement.classList.contains('reduce-motion')&&!matchMedia('(prefers-reduced-motion: reduce)').matches;
    const resize=(expanded:boolean)=>api.native('widget-expanded',{expanded});
    if(show){
      void resize(true).then(()=>{requestAnimationFrame(()=>{if(generation===controlsGeneration)controlsVisible=true;});}).catch(cause=>error=message(cause));
    }else{
      controlsVisible=false;
      collapseTimer=setTimeout(()=>{if(generation===controlsGeneration)void resize(false).catch(cause=>error=message(cause));},animate?250:0);
    }
  }
  onMount(()=>{
    let unlisten:(()=>void)|undefined;
    let stopCapture:(()=>void)|undefined;
    let disposed=false;
    if(view==='widget'){
      void settings().catch(cause=>error=message(cause));
      void listen('nexora-appearance-changed',()=>void settings().catch(cause=>error=message(cause))).then(stop=>{if(disposed)stop();else unlisten=stop;}).catch(()=>{});
      if(widget==='farm')void listen<{session:string}>('nexora-farm-capture',event=>{
        if(farm?.state!=='Running'||!canCapture(farm.title)||event.payload?.session!==farm.id)return;
        capturePulseSession=event.payload.session;clearTimeout(pulseTimer);pulseTimer=setTimeout(()=>capturePulseSession='',230);
      }).then(stop=>{if(disposed)stop();else stopCapture=stop;}).catch(()=>{});
    }
    if(['players','rankings'].includes(widget)&&w.cloudActive)
      void api.cloud<{players:Player[]}>('directory',{metric:widget==='rankings'?'capital':null,period:'week'}).then(value=>players=value.players).catch(cause=>error=message(cause));
    return ()=>{disposed=true;unlisten?.();stopCapture?.();clearTimeout(pulseTimer);clearTimeout(collapseTimer);controlsGeneration++;};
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
  async function toggleFarmWidget(enabled:boolean){
    try{await api.native('farm-widget',{enabled});await refresh();}
    catch(cause){error=message(cause);}
  }
</script>

<svelte:window onkeydown={(event)=>{if(event.key==='Escape'){if(quick){quick=null;error=''}else void api.native('close')}}}/>
<section aria-label={ui(labels[widget]??'NEXORA')} class="overlay glass" class:widget-overlay={view==='widget'} class:farm-widget={view==='widget'&&widget==='farm'} class:widget-content-only={view==='widget'&&!background} class:widget-outline-only={view==='widget'&&!background&&outline} class:widget-low-opacity={view==='widget'&&opacity<.5} class:widget-controls-visible={controlsVisible} style:--widget-opacity={view==='widget'?opacity:undefined} style:--widget-scale={scale} onpointerenter={()=>controls(true)} onpointerleave={()=>controls(false)} onfocusin={()=>controls(true)} onfocusout={event=>{if(!event.currentTarget.contains(event.relatedTarget as Node)&&!event.currentTarget.matches(':hover'))controls(false)}}>
  <header class="overlay-header"><div class="overlay-title" role="presentation" onpointerdown={drag}>
    {#if view==='notice'}<Gamepad2 size={16}/> {ui("NEXORA · Игровой помощник")}
    {:else if view==='quick'}NEXORA
    {:else}{ui(labels[widget]??'NEXORA')}{/if}
  </div><button class="icon-button" aria-label={ui("Закрыть окно")} onclick={()=>api.native('close')}><X size={17}/></button></header>
  {#if view==='notice'}
    <h2>{w.game?ui("GTA запущена"):ui("GTA закрыта")}</h2>
    <p class="muted">{w.game?ui("Начать игровую сессию?"):ui("Завершите сессию и проверьте баланс.")}</p>
    <div class="two"><button class="primary" onclick={()=>navigate(w.game?'farm-start':'farm')}>{w.game?ui("Начать фарм"):ui("Открыть фарм")}</button>
      <button class="secondary" onclick={()=>api.native('close')}>{ui("Позже")}</button></div>
    <label class="switch-row"><span>{ui("Отобразить виджет фарма")}</span><input type="checkbox" role="switch" checked={w.farmWidget??false} onchange={(event)=>toggleFarmWidget(event.currentTarget.checked)}/></label>
  {:else if view==='quick'}
    {#if quick}
      <form class="quick-form" onsubmit={submit}><h2>{quick==='expense'?ui("Быстрый расход"):ui("Быстрый доход")}</h2>
        <label for="overlay-amount">{ui("Сумма, $")}</label><input id="overlay-amount" class="quick-amount" inputmode="numeric" bind:value required/>
        <label for="overlay-category">{ui("Категория")}</label><input id="overlay-category" bind:value={category}/>
        {#if quick==='expense'}<div class="actions">{#each ['Заправка','Еда','Ремонт'] as item}<button type="button" class={category===item?'primary':'secondary'} onclick={()=>category=item}>{ui(item)}</button>{/each}</div>{/if}
        <p class="muted">{preferredAccount?.name??ui("Добавьте счёт")} {ui("· сегодня")}{#if farm&&w.farm.filter(s=>s.state==='Running').length===1}<br/>{farmText(locale,'linkedQuick')}: {jobLabel(locale,farm.title)}{/if}</p>
        <button class="primary full" disabled={busy||!preferredAccount}>{ui(quick==='expense'?'Записать расход':'Записать доход')}</button>
        <button class="secondary full" type="button" disabled={busy} onclick={()=>{quick=null;error=''}}><ArrowLeft size={16}/>{ui('В главное меню')}</button>
      </form>
    {:else}
      <p class="muted">{ui("Доступно")}</p><strong class="overlay-money">{money(w.available)}</strong>
      <div class="quick-menu">
        <button class="primary" onclick={()=>quick='income'}><ArrowDownLeft size={16}/> {ui("Доход")}</button>
        <button class="secondary" onclick={()=>quick='expense'}><ArrowUpRight size={16}/> {ui("Расход")}</button>
        <button class="secondary" onclick={()=>navigate('reconcile')}>{ui("Сверка")}</button><button class="secondary" onclick={()=>navigate('purchase')}>{ui("Покупка")}</button>
        <button class="secondary" onclick={()=>navigate('sale')}>{ui("Продажа")}</button><button class="secondary" onclick={()=>navigate(farm?'farm':'farm-start')}>{ui("Фарм")}</button>
      </div>
      <label class="switch-row"><span>{ui("Виджет фарма")}</span><input type="checkbox" role="switch" checked={w.farmWidget??false} onchange={(event)=>toggleFarmWidget(event.currentTarget.checked)}/></label>
      <div class="two"><button class="secondary" onclick={()=>api.native('assistant')}>NEXORA AI</button><button class="text-button" onclick={()=>navigate('home')}>{ui("Открыть приложение")} <ArrowRight size={16}/></button></div>
    {/if}
  {:else}
    <div class="widget-body">
      {#if widget==='balance'}
        <strong class="overlay-money">{money(w.available)}</strong>
        {#each w.accounts.slice(0,2) as account}<div class="between muted"><span>{account.name}</span><span>{money(account.balance)}</span></div>{/each}
        {#if w.accounts.length>2}<p class="muted">+{w.accounts.length-2} {ui("счетов")}</p>{/if}
      {:else if widget==='farm'}
        {#if farm}<p class="positive farm-widget-job"><Clock3 size={14}/><span class="farm-overlay-job-name" title={jobLabel(locale,farm.title)}>{jobLabel(locale,farm.title)}</span> {#if farm.state==='Running'&&canCapture(farm.title)&&capturePulseSession===farm.id}<span class="capture-pulse reading" title={ui('Считывание экрана')} aria-hidden="true"></span>{:else if !canCapture(farm.title)}<span class="farm-overlay-manual" title={farmText(locale,'noCapture')}>{farmText(locale,'manual')}</span>{/if}</p>
          <div class="between"><strong class="overlay-money">{duration(farm.active_seconds)}</strong><strong class="positive">{signed(farm.net)}</strong></div>
          <div class="two farm-widget-controls" inert={!controlsVisible}><button class="secondary" onclick={pause}>{farm.state==='Running'?ui("Пауза"):ui("Продолжить")}</button><button class="primary" onclick={()=>navigate('farm')}>{ui("Завершить")}</button></div>
        {:else}<p class="muted">{ui("Активной сессии нет")}</p><div class="farm-widget-controls" inert={!controlsVisible}><button class="primary" onclick={()=>navigate('farm-start')}>{ui("Начать фарм")}</button></div>{/if}
      {:else if widget==='goal'||widget==='goals'}
        {#if goal}
          {@const pct=progress(w.available,goal.price)}
          <div class="between"><h2>{goal.name}</h2><PhotoPreview entity="goal" id={goal.id} category={goal.category}/></div><strong class="overlay-money accent">{pct}%</strong><p class="muted">{ui("Осталось")} {money(amount(goal.price)>amount(w.available)?amount(goal.price)-amount(w.available):0n)}</p>
          <progress max="100" value={pct} aria-label={ui("Накоплено")}></progress>
        {:else}<p class="muted">{ui("Выберите основную цель")}</p>{/if}
      {:else if widget==='trade'}
        <div class="between"><span>{ui("На складе")}</span><strong>{money(w.trade.in_stock)}</strong></div>
        <div class="between"><span>{ui("Выручка")}</span><strong>{money(w.trade.revenue)}</strong></div>
        <div class="between"><span>{ui("Прибыль")}</span><strong class={Number(w.trade.profit)<0?'negative':'positive'}>{money(w.trade.profit)}</strong></div>
      {:else if widget==='flows'}
        <div class="between"><span>{ui("Доходы")}</span><strong>{money(w.days.at(-1)?.income)}</strong></div>
        <div class="between"><span>{ui("Расходы")}</span><strong>{money(w.days.at(-1)?.expense)}</strong></div>
        <div class="between"><span>{ui("Результат")}</span><strong>{signed(net(w.days.at(-1)))}</strong></div>
      {:else if widget==='hourly'}
        {#each w.farm.filter(item=>item.hourly!==null).slice(0,3) as item}<div class="between"><span>{jobLabel(locale,item.title)}</span><strong>{money(item.hourly)}{ui("/ч")}</strong></div>{:else}<p class="muted">{ui("Данных пока нет")}</p>{/each}
      {:else if widget==='chart'}
        <Chart days={w.days} metric="capital" {locale}/>
      {:else}
        {#each players.slice(0,3) as item}<div class="between"><IdentityName nickname={item.nickname} cosmetics={item.cosmetics} {locale} compact/><strong>{item.stats.capital?money(item.stats.capital):''}</strong></div>
        {:else}<p class="muted">{w.cloudActive?ui("Данных пока нет"):ui("Подключите облачный профиль")}</p>{/each}
      {/if}
    </div>
  {/if}
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
</section>
