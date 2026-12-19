<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { ArrowDownToLine, Check, CircleAlert, ShieldCheck, X } from 'lucide-svelte';
  import Logo from './Logo.svelte';
  import LiquidOptics from './LiquidOptics.svelte';
  import { messages, type UpdateResult } from './update';
  import { applyAppearance, backdropStrength, type Preferences } from './appearance';
  import { languages, type Locale } from './i18n';
  import { uiText } from './ui-text';

  type Info={current_version:string;preview:boolean;automatic:boolean;repair:boolean;classic:boolean;reduced:boolean;effects:string;appearance?:Preferences};
  let locale=$state<Locale>('ru');
  const ui=(text:string)=>uiText(locale,text);
  type Progress={stage:string;file?:string;bytes?:number;total?:number;bytes_per_second?:number};
  const stages={checking:'Проверка релиза и подписи',download:'Загрузка файлов',waiting:'Ожидание закрытия NEXORA',backup:'Резервное копирование',installing:'Замена и проверка файлов',validating:'Проверка запуска и базы'};
  const size=(value:number)=>new Intl.NumberFormat(locale,{maximumFractionDigits:1}).format(value/1048576)+' '+ui('МБ');
  let info=$state<Info>();
  let result=$state<UpdateResult>();
  let progress=$state<Progress>();
  let busy=$state(false);
  let error=$state('');
  let appearanceWarning=$state('');
  let repairMode=$state(false);
  let critical=$derived(['installing','validating'].includes(progress?.stage??''));
  let completed=$derived(result?.status==='success');
  let rate=$derived(progress?.bytes_per_second??0);
  let percentage=$derived(progress?.total?Math.floor(100*(progress.bytes??0)/progress.total):null);
  let passed=$derived(Object.keys(stages).indexOf(progress?.stage??''));
  const close=()=>invoke('updater_close');
  async function check(){
    if(busy)return;
    busy=true;error='';
    try{result=await invoke('updater_check');}catch(cause){error=String(cause);}finally{busy=false;}
  }
  async function install(repair=false){
    if(busy)return;
    busy=true;error='';progress=undefined;repairMode=repair;
    try{
      result=await invoke('updater_install',{repair});
      if(result?.status==='success'&&info?.automatic)await close();
    }catch(cause){error=String(cause);}finally{busy=false;}
  }
  onMount(()=>{
    let unlisten:UnlistenFn|undefined,closed=false;
    void (async()=>{
      const unregister=await listen<Progress>('updater-progress',event=>progress=event.payload);
      if(closed){unregister();return;}unlisten=unregister;
      info=await invoke('updater_info');
      if(!info)return;
      const appearance=info.appearance??{};
      const savedLanguage=appearance.ui_locale;
      if(typeof savedLanguage==='string'&&Object.hasOwn(languages,savedLanguage))locale=savedLanguage as Locale;
      document.documentElement.lang=locale;
      applyAppearance(appearance);
      document.documentElement.dataset.liquid=info.classic||appearance.ui_experimental_glass==='0'?'off':'on';
      document.documentElement.dataset.effects=info.effects;
      document.documentElement.classList.toggle('reduce-motion',info.reduced);
      await invoke('updater_backdrop',{strength:info.classic?0:backdropStrength(appearance)}).catch(cause=>appearanceWarning=String(cause));
      if(info.automatic)await install(info.repair);
    })().catch(cause=>error=String(cause));
    return()=>{closed=true;unlisten?.();};
  });
</script>

<LiquidOptics/>
<main class="overlay updater-window liquid-surface">
  <header class="updater-title">
    <div role="presentation" onpointerdown={(event)=>{if(event.button===0)void invoke('updater_drag');}}>
      <Logo size={31}/><span>NEXORA Updater</span>
    </div>
    <button class="icon-button" aria-label={ui("Закрыть")} disabled={critical} onclick={()=>busy?invoke('updater_cancel'):close()}><X size={19}/></button>
  </header>
  <section class="updater-introduction">
    <p class="accent">Every step counts</p>
    <h1>{completed?ui("Обновление завершено"):error||result?.status==='rolled_back'?ui("Не удалось обновить NEXORA"):ui("Обновление NEXORA")}</h1>
    <p class="muted">{info?.current_version??'…'}{result?.latest_version?' → '+result.latest_version:''}</p>
  </section>
  <section class="updater-progress glass liquid-surface" aria-live="polite">
    {#if busy&&progress}
      <h2>{ui(stages[progress.stage as keyof typeof stages]??progress.stage)}</h2>
      <progress max="100" value={percentage??undefined} aria-label={ui("Прогресс обновления")}></progress>
      {#if progress.total}<p>{size(progress.bytes??0)} {ui("из")} {size(progress.total)}{rate?' · '+size(rate)+ui("/с"):''}</p>{/if}
      <ul>
        {#each Object.entries(stages) as [stage,label],index}
          <li class:accent={stage===progress.stage} class:positive={index<passed}>{#if index<passed}<Check size={14}/>{/if}{ui(label)}</li>
        {/each}
      </ul>
    {:else}
      <p>{error||ui(result?.message||messages[result?.status??'']||(busy?'Проверяем GitHub Releases…':'Доступные обновления проверяются по подписанному манифесту.'))}</p>
      {#if result?.release_notes}<details><summary>{ui("Что нового")}</summary><p class="update-notes">{result.release_notes}</p></details>{/if}
    {/if}
  </section>
  <footer class="actions">
    {#if busy}<button class="secondary" disabled={critical} onclick={()=>invoke('updater_cancel')}>{ui("Отмена")}</button>
    {:else if completed}<button class="primary" onclick={close}><Check size={17}/> {ui("Закрыть")}</button>
    {:else}
      <button class="secondary" onclick={check}>{ui("Проверить")}</button>
      <button class="secondary" onclick={()=>install(true)}><ShieldCheck size={16}/> {ui("Восстановить")}</button>
      {#if result?.status==='update_available'||error||result?.status==='rolled_back'}
        <button class="primary" onclick={()=>install(repairMode)}><ArrowDownToLine size={16}/> {result?.status==='update_available'?ui("Установить"):ui("Повторить")}</button>
      {/if}
    {/if}
  </footer>
  {#if error||result?.status==='rolled_back'}<span class="negative updater-error"><CircleAlert size={16}/> {ui("Проверьте сообщение перед повтором.")}</span>{/if}
  {#if appearanceWarning}<p class="muted">{ui("Размытие Windows недоступно ·")} {appearanceWarning}</p>{/if}
</main>
