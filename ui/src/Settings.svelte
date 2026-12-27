<script lang="ts">
  import { sessionLabel, sessionReasonLabel, type CloudSession, type CloudSessionReason } from './cloud-session';
  import {achievementText} from './achievement-details';
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { Cloud, Database, ExternalLink, Gamepad2, KeyRound, LayoutGrid, Settings2, Shield, X } from 'lucide-svelte';
  import { api, message, money, servers, type Workspace } from './api';
  import UpdatePanel from './UpdatePanel.svelte';
  import StaticIdentityEditor from './StaticIdentityEditor.svelte';
  import SyncBackupPanel from './SyncBackupPanel.svelte';
  import { syncBackupState } from './sync-backup-state';
  import { identityText } from './static-identity';
  import { languages, tr, type Locale } from './i18n';
  import { uiText } from './ui-text';
  import { applyAppearance, backdropStrength, palettes, windowOpacity, systemBackdropEnabled, preferredBackdropStrength } from './appearance';
  import { applyNativeBackdrop, nativeBackdropStatus } from './native-backdrop';

  type Widget={enabled:boolean;pinned:boolean;passthrough:boolean;framed:boolean;opacity:number;zoom:number;size:number[];position:number[]|null;background:boolean;outline:boolean;blur:number|null};
  type CloudInfo={available:boolean;enabled:boolean;connected:boolean;staged:boolean;endpoint:string|null;profileEndpoint:string|null;owner:string|null;status:{pending:number;conflicts:number;blocked:number};conflicts:{entity:string;id:string;local:string;remote:string}[];stockRejections:[string,string,number][]};
  let { page,w,refresh,locale,cloudSession,cloudSessionReason,saveLocale,openProfile }: {page:string;w:Workspace;refresh:()=>Promise<void>;locale:Locale;cloudSession:CloudSession;cloudSessionReason?:CloudSessionReason|null;saveLocale:(next:Locale)=>Promise<void>;openProfile:()=>void}=$props();
  const ui=(text:string)=>uiText(locale,text);
  const t=(key:string)=>tr(locale,key);
  const widgetTitles=['Баланс','Выбранная цель','Фарм','Перекуп','Цель','Доходы и расходы','Заработок в час','Игроки','Рейтинги','График капитала'];
  const defaults=():Widget=>({enabled:false,pinned:true,passthrough:false,framed:false,opacity:244,zoom:1,size:[340,174],position:null,background:true,outline:false,blur:null});
  let widgets=$state<Widget[]>(widgetTitles.map(defaults));
  let prefs=$state<Record<string,string|boolean|null>>({});
  let info=$state<CloudInfo|null>(null);
  let google=$state<{available:boolean;connected:boolean}|null>(null);
  let server=$state('');
  let nickname=$state('');
  let busy=$state(false);
  let error=$state('');
  let status=$state('');
  let statusTimer:ReturnType<typeof setTimeout>|undefined;
  let googleLoginRequest=$state<string|null>(null);
  let googleCancelling=$state(false);
  let recoveryCode=$state('');
  let update=$state<{version:string;notes:string;link:string}|null>(null);
  let exported=$state('');
  let confirmRevoke=$state(false);
  let confirmDrivePull=$state(false);
  let syncBusy=$derived($syncBackupState.busy);
  let visibility=$state<Record<string,boolean>>({});
  let switchServer=$state<string|null>(null);
  let helper=$state<HTMLDialogElement>();
  let restore=$state<HTMLDialogElement>();
  let deletionDialog=$state<HTMLDialogElement>();
  let deletionKind=$state<'purge-local'|'delete-account'>('purge-local');
  let deletionConfirmation=$state('');
  let deletionError=$state('');
  let backdropFrame=0;
  const privacyOptions={capital:'Капитал',earnings:'Заработок',trade:'Прибыль перекупа',goals:'Цели',achievements:'Достижения',farmSeconds:'Время фарма',lastWork:'Последняя работа',lastSync:'Последнее обновление'};
  async function preferences(){
    prefs=await api.preferences();
    try {
      const rows=JSON.parse(String(prefs.widgets_layout??'[]')) as Widget[];
      widgets=widgetTitles.map((_,i)=>({...defaults(),...rows[i]}));
    } catch { widgets=widgetTitles.map(defaults); }
  }
  async function cloudInfo(){
    info=await api.cloud<CloudInfo>('status');
  }
  onMount(()=>{
    server=w.server;
    nickname=w.nickname??'';
    void preferences().catch(cause=>error=message(cause));
    if(page==='settings') void cloudInfo().then(loadVisibility).catch(cause=>error=message(cause));
    if(page==='settings') void googleStatus().catch(()=>{});
    const listener=page==='widgets'?listen('nexora-widgets-changed',()=>void preferences().catch(cause=>error=message(cause))):null;
    return ()=>{void listener?.then(stop=>stop()).catch(()=>{});if(backdropFrame)cancelAnimationFrame(backdropFrame);if(statusTimer)clearTimeout(statusTimer);};
  });
  async function run(job:()=>Promise<unknown>,caption='Настройки сохранены'){
    error='';status='';busy=true;if(statusTimer)clearTimeout(statusTimer);
    try {const value=await job();if(statusTimer)clearTimeout(statusTimer);status=ui(typeof value==='string'?value:caption);statusTimer=setTimeout(()=>status='',5000);}catch(cause){error=message(cause)}finally{busy=false}
  }
  async function set(key:string,value:string|boolean){
    prefs[key]=value;
    await run(()=>api.action('preference',{key,value:typeof value==='boolean'?(value?'1':'0'):value}));
  }
  async function setAchievementNotices(event:Event){
    const control=event.currentTarget as HTMLInputElement;
    const value=control.checked?'1':'0';
    control.checked=prefs.achievement_notices!=='0';
    if(busy)return;
    await run(async()=>{await api.action('preference',{key:'achievement_notices',value});prefs.achievement_notices=value;});
    control.checked=prefs.achievement_notices!=='0';
  }
  async function setVisualFx(event:Event){
    const control=event.currentTarget as HTMLInputElement;
    const value=control.checked?'1':'0';
    // A failed native write must not leave a misleading enabled switch.
    control.checked=prefs.ui_fx_enabled!=='0';
    if(busy)return;
    await run(async()=>{
      await api.action('preference',{key:'ui_fx_enabled',value});
      prefs.ui_fx_enabled=value;applyAppearance(prefs);
    });
    control.checked=prefs.ui_fx_enabled!=='0';
  }
  function appearance(key:string,value:string){
    prefs[key]=value;applyAppearance(prefs);
    if(key==='ui_window_opacity')applyBackdrop();
    void set(key,value);
  }
  function previewAppearance(key:string,value:string){
    prefs[key]=value;
    applyAppearance(prefs);
  }
  async function changeGlass(key:string,enabled:boolean){
    const value=enabled?'1':'0';
    if(key==='ui_experimental_glass')document.documentElement.dataset.liquid=enabled?'on':'off';
    await set(key,value);
    if(key==='ui_experimental_glass'||key==='ui_glass_system_blur'){
      applyBackdrop();
    }
  }
  function applyBackdrop(){
    if(backdropFrame)return;
    backdropFrame=requestAnimationFrame(()=>{
      backdropFrame=0;
      void applyNativeBackdrop(backdropStrength(prefs)).catch(cause=>error=message(cause));
    });
  }
  function previewBackdrop(value:string){prefs.ui_backdrop_strength=value;applyBackdrop()}
  async function googleStatus(){google=await api.googleDrive('status');}
  async function syncDone(){await Promise.allSettled([cloudInfo(),googleStatus(),refresh()]);}
  async function loadVisibility(){
    if(!info?.connected||!info.enabled)return;
    visibility=await api.cloud('privacy');

  }
  async function drive(action:string,caption:string){
    if(syncBusy||busy)return;
    await run(async()=>{
      try{
        const result=action==='connect'?await connectGoogle():await api.googleDrive<{backupError?:string;applied?:number;unchanged?:boolean}|null>(action);
        confirmRevoke=false;confirmDrivePull=false;
        if(result?.backupError)return `Google подключён. Копия профиля ещё не сохранена. ${result.backupError}`;
        if(action==='pull-finances'){await refresh();return `${tr(locale,'driveApplied')} · ${result?.applied??0}`;}
        if(action==='publish-finances'&&result?.unchanged)return tr(locale,'driveCurrent');
      }
      finally{
        if(['connect','disconnect','revoke'].includes(action))await syncDone();
        else await googleStatus().catch(()=>{});
      }
    },caption);
  }
  async function connectGoogle(){
    const request=crypto.randomUUID();googleLoginRequest=request;googleCancelling=false;
    try{
      const result=await api.googleDrive<{backupError?:string;applied?:number;unchanged?:boolean}|null>('signin',request);
      if(googleCancelling)throw new Error(ui('Вход Google отменён'));
      return result;
    }finally{googleLoginRequest=null;googleCancelling=false;}
  }
  async function cancelGoogle(){
    if(!googleLoginRequest||googleCancelling)return;
    googleCancelling=true;
    try{await api.googleDrive('cancel',googleLoginRequest);}
    catch(cause){error=message(cause);googleCancelling=false;}
  }
  function confirmDeletion(kind:'purge-local'|'delete-account'){
    deletionKind=kind;
    deletionConfirmation='';
    deletionError='';
    deletionDialog?.showModal();
  }
  async function deleteData(){
    if(busy||syncBusy||deletionConfirmation!=='DELETE')return;
    busy=true;
    deletionError='';
    try{await api.storage(deletionKind,{confirmed:true});}
    catch(cause){deletionError=message(cause);busy=false;}
  }
  async function saveWidgets(){
    await run(async()=>{await api.action('preference',{key:'widgets_layout',value:JSON.stringify(widgets)});await api.native('widgets',{show:true})});
  }
  async function cloudTask(name:string, data:Record<string,unknown>={}){
    if(syncBusy||busy)return;
    await run(async()=>{
      if((name==='enable'||name==='restore')&&!google?.connected){await connectGoogle();await googleStatus();}
      const result=await api.cloud(name,data);
      if(name==='recovery-export')exported=String(result);
      await cloudInfo();
      if(name==='enable'||name==='restore')await loadVisibility();
      if(['enable','disable','sync','restore'].includes(name))await refresh();
      if(name==='restore'){recoveryCode='';restore?.close()}
      if(name==='rotate'){
        try{
          const backup=await api.googleDrive<{copied:boolean}>('backup-linked');
          return backup.copied?'Ключ сменён. Копия доступа в Google Диске обновлена.':'Ключ сменён.';
        }catch(cause){
          await googleStatus().catch(()=>{});
          return 'Ключ сменён. Копию доступа в Google Диске нужно обновить. '+message(cause);
        }
      }
    },name==='sync'?'Синхронизация завершена':'Готово');
  }
</script>

{#if page==='widgets'}
  <header class="page-heading"><h1>{ui("Виджеты")}</h1><p>{ui("Оставь важные цифры рядом с игрой.")}</p></header>
  <div class="actions page-actions">
    <button class="secondary" onclick={()=>run(()=>api.native('widgets',{show:true}),ui("Виджеты показаны"))}>{ui("Показать")}</button>
    <button class="secondary" onclick={()=>run(()=>api.native('widgets',{show:false}),ui("Виджеты скрыты"))}>{ui("Скрыть")}</button>
    <button class="secondary" onclick={()=>{widgets.forEach(item=>item.passthrough=false);void saveWidgets()}}>{ui("Включить щелчки во всех")}</button>
  </div>
  <div class="field-line"><label for="widget-goal">{ui("Цель для отдельного виджета")}</label>
    <select id="widget-goal" value={String(prefs.widget_goal??'')} onchange={(event)=>{void set('widget_goal',event.currentTarget.value)}}>
      <option value="">{ui("Главная цель")}</option>{#each w.goals.filter(goal=>!goal.archived&&!goal.completed) as goal}<option value={goal.id}>{goal.name}</option>{/each}
    </select></div>
  <div class="stack">
    {#each widgets as widget,index}
      <article class="glass card widget-setting">
        <label class="switch-row"><span><LayoutGrid size={17}/> {ui(widgetTitles[index])}</span><input type="checkbox" role="switch" bind:checked={widget.enabled} onchange={saveWidgets} disabled={busy}/></label>
        {#if widget.enabled}
          <div class="widget-controls">
            <label class="check"><input type="checkbox" bind:checked={widget.pinned} onchange={saveWidgets}/> {ui("Поверх окон")}</label>
            <label class="check"><input type="checkbox" bind:checked={widget.passthrough} onchange={saveWidgets}/> {ui("Пропускать щелчки")}</label>
            <label class="check"><input type="checkbox" bind:checked={widget.background} onchange={saveWidgets}/> {ui("Фон виджета")}</label>
            {#if !widget.background}<label class="check"><input type="checkbox" bind:checked={widget.outline} onchange={saveWidgets}/> {ui('Обводка без фона')}</label>{/if}
            <label>{ui("Непрозрачность")} <input type="range" min="0" max="255" bind:value={widget.opacity} onchange={saveWidgets} disabled={!widget.background}/></label>
            <label class="check"><input type="checkbox" checked={widget.blur===null} onchange={(event)=>{widget.blur=event.currentTarget.checked?null:Number(prefs.ui_backdrop_strength??40);void saveWidgets();}} disabled={!widget.background}/> {ui("Общее размытие")}</label>
            {#if widget.blur!==null}<label>{ui("Размытие")} {widget.blur}% <input type="range" min="0" max="100" bind:value={widget.blur} onchange={saveWidgets} disabled={!widget.background}/></label>{/if}
            <label>{ui("Масштаб")} <input type="range" min=".8" max="1.6" step=".05" bind:value={widget.zoom} onchange={saveWidgets}/></label>
            <label>{ui('Размер виджета')}<select value={[.8,1,1.3].includes(widget.zoom)?String(widget.zoom):'custom'} onchange={(event)=>{widget.zoom=Number(event.currentTarget.value);void saveWidgets();}}><option value="0.8">{ui('Маленький')}</option><option value="1">{ui('Обычный')}</option><option value="1.3">{ui('Большой')}</option><option value="custom" disabled>{ui('Свой размер')}</option></select></label>
          </div>
        {/if}
      </article>
    {/each}
  </div>
{:else}
  <header class="page-heading"><h1>{ui("Настройки")}</h1><p>{ui("Профиль, приложение и данные.")}</p></header>
  {#if !w.advanced}
    <section class="glass card settings-card simple-account-card" aria-label={t('simpleAccountTitle')}>
      <div class="simple-account-main"><div class="simple-account-icon"><Cloud size={24}/></div><div><h2>{t('simpleAccountTitle')}</h2>
        <p class="simple-account-state"><span class="status-dot" class:positive={cloudSession==='online'}></span>
          {sessionLabel(locale,cloudSession)}</p>
        <p class="muted">{cloudSession==='online'?t('simpleAccountCloudHint'):t('simpleAccountLocalHint')}</p>
      </div></div>
      {#if info?.enabled&&info.staged}<SyncBackupPanel {locale} cloud={info} {google} disabled={busy||!!switchServer||cloudSession!=='online'} onDone={syncDone}/>{/if}
      <button class="primary" onclick={openProfile}>{cloudSession==='online'?t('simpleAccountManage'):identityText(locale,'signIn')}</button>
    </section>
  {/if}
  <section class="glass card settings-card">
    <h2><Settings2 size={19}/> {w.advanced?ui("Профиль и приложение"):t('simplePlayerSettings')}</h2>
    <label class="switch-row"><span>{achievementText(locale,'notices')}</span><input type="checkbox" role="switch" checked={prefs.achievement_notices!=='0'} disabled={busy} onchange={setAchievementNotices}/></label>
    <small class="muted">{achievementText(locale,'noticeHint')}</small>
    <div class="field-line"><label for="settings-server">{ui("Игровой сервер")}</label><select id="settings-server" bind:value={server}>
      {#if !servers.includes(w.server)}<option value={w.server}>{w.server}</option>{/if}
      {#each servers as option}<option value={option}>{option}</option>{/each}</select>
      <button class="secondary" disabled={server===w.server||busy||syncBusy} onclick={()=>switchServer=server}>{ui("Переключить")}</button></div>
    {#if switchServer&&switchServer!==w.server}{#key switchServer}<StaticIdentityEditor server={switchServer} cloudActive={w.cloudActive} {locale} switchMode onDone={async()=>{switchServer=null;await refresh()}} onCancel={()=>switchServer=null}/>{/key}{/if}
    <form class="field-line" onsubmit={(event)=>{event.preventDefault();void run(async()=>{await api.cloud('rename',{nickname});await refresh();},ui("Никнейм сохранён"));}}>
      <label for="settings-nickname">{ui("Игровой никнейм")}</label><input id="settings-nickname" bind:value={nickname} minlength="3" maxlength="32" required autocomplete="nickname"/>
      <button class="secondary" type="submit" disabled={busy||syncBusy||nickname.trim()===w.nickname}>{ui("Сохранить никнейм")}</button>
    </form>
    <label class="switch-row"><span>{ui("Сворачивать в трей при закрытии")}</span><input type="checkbox" role="switch" checked={prefs.close_to_tray!=='0'} onchange={(event)=>set('close_to_tray',event.currentTarget.checked)}/></label>
    <div class="actions"><button class="secondary" onclick={()=>helper?.showModal()}><Gamepad2 size={17}/> {ui("Игровой помощник")}</button>
      <button class="secondary" disabled={busy} onclick={()=>run(()=>api.native('start-menu'),ui("Ярлык открыт. Нажмите его правой кнопкой и выберите закрепление в «Пуске»."))}>{ui("Ярлык в меню «Пуск»")} <ExternalLink size={15}/></button></div>
  </section>
  <section class="glass card settings-card">
    <h2><LayoutGrid size={19}/> {ui("Внешний вид")}</h2>
    <div class="field-line"><label for="settings-language">{t('language')}</label><select id="settings-language" value={locale} onchange={event=>saveLocale(event.currentTarget.value as Locale)}>{#each Object.entries(languages) as [code,label]}<option value={code}>{label}</option>{/each}</select></div>
    <div class="field-line"><label for="theme">{ui("Цветовая гамма")}</label><select id="theme" value={String(prefs.ui_theme??'violet')} onchange={(event)=>appearance('ui_theme',event.currentTarget.value)}>
      {#each Object.entries(palettes) as [id,label]}<option value={id}>{ui(label)}</option>{/each}</select></div>
    <label class="switch-row"><span>{t('visualFx')}</span><input type="checkbox" role="switch" checked={prefs.ui_fx_enabled!=='0'} disabled={busy} onchange={setVisualFx}/></label>
    <p class="muted appearance-glow-hint">{t('visualFxHint')}</p>
    <label class="switch-row"><span>{ui("Уменьшить анимацию")}</span><input type="checkbox" role="switch" checked={prefs.ui_reduced_motion==='1'} onchange={(event)=>{document.documentElement.classList.toggle('reduce-motion',event.currentTarget.checked);void set('ui_reduced_motion',event.currentTarget.checked)}}/></label>
    <label class="switch-row"><span>{ui("Жидкое стекло")}</span><input type="checkbox" role="switch" checked={prefs.ui_experimental_glass!=='0'}
      onchange={(event)=>changeGlass('ui_experimental_glass',event.currentTarget.checked)}/></label>
    <div class="field-line"><label for="scale">{ui("Масштаб интерфейса")}</label><select id="scale" value={String(prefs.ui_zoom??'1')} onchange={(event)=>{document.documentElement.style.setProperty('--ui-scale',event.currentTarget.value);void set('ui_zoom',event.currentTarget.value)}}>
      {#each ['0.85','1','1.15','1.3','1.5'] as scale}<option value={scale}>{Math.round(Number(scale)*100)}%</option>{/each}</select></div>
    <div class="field-line"><label for="window-opacity">{ui("Прозрачность фона окна")}</label><input id="window-opacity" type="range" min="0" max="100" step="1" value={100-windowOpacity(prefs,true)}
      oninput={(event)=>previewAppearance('ui_window_opacity',String(100-event.currentTarget.valueAsNumber))}
      onchange={(event)=>appearance('ui_window_opacity',String(100-event.currentTarget.valueAsNumber))}/>
      <output for="window-opacity">{100-windowOpacity(prefs,true)}%</output></div>
    <label class="switch-row"><span>{ui("Размытие рабочего стола и окон Windows")}</span><input type="checkbox" role="switch" checked={systemBackdropEnabled(prefs,true)}
      onchange={(event)=>changeGlass('ui_glass_system_blur',event.currentTarget.checked)}/></label>
    <div class="field-line"><label for="backdrop-strength">{ui("Сила размытия за окном")}</label><input id="backdrop-strength" type="range" min="0" max="100" value={preferredBackdropStrength(prefs,true)} disabled={!systemBackdropEnabled(prefs,true)}
      oninput={(event)=>previewBackdrop(event.currentTarget.value)} onchange={(event)=>{previewBackdrop(event.currentTarget.value);void set('ui_backdrop_strength',event.currentTarget.value)}}/>
      <output for="backdrop-strength">{preferredBackdropStrength(prefs,true)}%</output></div>
    {#if systemBackdropEnabled(prefs,true)&&$nativeBackdropStatus?.state==='fallback'}
      <p class="muted" role="status">{t('desktopBlurFallback')}</p>
    {:else if systemBackdropEnabled(prefs,true)&&$nativeBackdropStatus?.state==='error'}
      <p class="muted" role="status">{t('desktopBlurError')}</p>
    {/if}
    {#if systemBackdropEnabled(prefs,true)&&windowOpacity(prefs,true)===100}
      <p class="muted">{ui("Увеличьте прозрачность фона окна, чтобы увидеть размытие рабочего стола.")}</p>
    {/if}
    <p class="muted appearance-glow-hint">{t('desktopGlassHint')}</p>
    <details class="disclosure appearance-advanced" open={w.advanced}><summary>{t('simpleAppearanceAdvanced')}</summary>
    <div class="field-line"><label for="background">{ui("Фон окна")}</label><select id="background" value={String(prefs.ui_background??'gradient')} onchange={(event)=>appearance('ui_background',event.currentTarget.value)}>
      <option value="gradient">{ui("Градиент")}</option><option value="solid">{ui("Однотонный")}</option></select></div>
    <label class="switch-row"><span>{ui("Неоновый контур")}</span><input type="checkbox" role="switch" checked={prefs.ui_neon==='1'} disabled={prefs.ui_fx_enabled==='0'} onchange={(event)=>appearance('ui_neon',event.currentTarget.checked?'1':'0')}/></label>
    {#if prefs.ui_neon==='1'}
      <label class="switch-row"><span>{ui("Анимированное свечение")}</span><input type="checkbox" role="switch" checked={prefs.ui_neon_animation==='1'} disabled={prefs.ui_fx_enabled==='0'} onchange={(event)=>appearance('ui_neon_animation',event.currentTarget.checked?'1':'0')}/></label>
    {/if}
    <div class="field-line"><label for="liquid-blur">{ui("Размытие поверхностей интерфейса")}</label><input id="liquid-blur" type="range" min="0" max="100" value={Number(prefs.ui_glass_blur??65)} disabled={prefs.ui_experimental_glass==='0'}
      oninput={(event)=>previewAppearance('ui_glass_blur',event.currentTarget.value)} onchange={(event)=>appearance('ui_glass_blur',event.currentTarget.value)}/>
      <output for="liquid-blur">{prefs.ui_glass_blur??'65'}%</output></div>
    <label class="switch-row"><span>{ui("Снижать нагрузку стекла при запущенной GTA")}</span><input type="checkbox" role="switch" checked={prefs.ui_glass_adaptive==='1'}
      onchange={(event)=>{document.documentElement.dataset.glassAdaptive=event.currentTarget.checked?'1':'0';void set('ui_glass_adaptive',event.currentTarget.checked)}}/></label>
    <div class="field-line"><label for="effects-quality">{ui("Качество эффектов")}</label><select id="effects-quality" value={String(prefs.ui_effects??'balanced')}
      onchange={(event)=>{document.documentElement.dataset.effects=event.currentTarget.value;void set('ui_effects',event.currentTarget.value)}}>
      <option value="high">{ui("Высокое")}</option><option value="balanced">{ui("Сбалансированное")}</option><option value="minimal">{ui("Минимальное")}</option>
    </select></div>
    <p class="muted appearance-glow-hint">{t('pointerGlowHint')}</p>
    <button class="secondary" disabled={busy} onclick={()=>run(async()=>{await api.action('reset-appearance');await preferences();applyAppearance(prefs);applyBackdrop();},'Оформление сброшено')}>{ui('Сбросить настройки интерфейса')}</button>
    </details>
  </section>
  <UpdatePanel {locale}/>
  {#if w.advanced}<section class="glass card settings-card">
    <h2><Cloud size={19}/> {ui("Облачный профиль")}</h2>
    {#if googleLoginRequest}<p role="status" class="muted">{t('googleWaiting')}</p><button class="secondary" disabled={googleCancelling} onclick={cancelGoogle}>{t(googleCancelling?'googleCancelling':'cancel')}</button>{/if}
    <p class="muted">{sessionLabel(locale,cloudSession)}</p>
    {#if cloudSessionReason&&cloudSession!=='online'}<p class="muted" role="status">{sessionReasonLabel(locale,cloudSessionReason)}</p>{/if}
    {#if cloudSession!=='online'&&cloudSession!=='checking'}<button class="primary" onclick={openProfile}>{identityText(locale,'signIn')}</button>{/if}
    {#if info?.staged&&info.enabled}<SyncBackupPanel {locale} cloud={info} {google} disabled={busy||!!switchServer||cloudSession!=='online'} onDone={syncDone}/>
    {:else if info?.available}<button class="primary" disabled={busy||syncBusy} onclick={()=>cloudTask('enable')}>{ui("Подключить облако")}</button>{/if}
    <details class="disclosure"><summary>{ui("Управление аккаунтом")}</summary>
      <div class="actions">
        {#if info?.staged&&info.enabled}<button class="secondary" disabled={busy||syncBusy} onclick={()=>cloudTask('disable')}>{ui("Локальный режим")}</button>{/if}
        {#if !info?.connected}<button class="secondary" disabled={busy||syncBusy} onclick={()=>restore?.showModal()}>{ui("Восстановить профиль")}</button>{/if}
        {#if info?.connected}<button class="secondary" disabled={busy||syncBusy} onclick={()=>cloudTask('recovery-export')}><KeyRound size={16}/> {ui("Файл восстановления")}</button>{/if}
      </div>
      {#if exported}<div class="quote"><p>{ui("Сохраните код отдельно от файла профиля.")}</p><code>{exported}</code><button class="text-button" onclick={()=>exported=''}>{ui("Скрыть код")}</button></div>{/if}
      {#if google?.available}
        <h3>Google Drive</h3>
        {#if google.connected&&cloudSession!=='online'}<p class="muted" role="status">{identityText(locale,'googleGrantStored')}</p>{/if}
        <div class="actions">
          {#if google.connected}
            <button class="text-button" disabled={busy||syncBusy} onclick={()=>drive('disconnect',ui("Аккаунт Google отключён на этом компьютере"))}>{ui("Отключить Google")}</button>
            <button class="text-button" disabled={busy||syncBusy} onclick={()=>drive('connect',ui("Аккаунт Google подключён"))}>{ui("Войти в Google повторно")}</button>
            <button class="text-button" disabled={busy||syncBusy} onclick={()=>confirmRevoke=true}>{ui("Отозвать доступ Google")}</button>
          {:else}
            <button class="secondary" disabled={busy||syncBusy} onclick={()=>drive('connect',ui("Аккаунт Google подключён"))}>{identityText(locale,'signIn')}</button>
          {/if}
        </div>
        {#if google.connected&&confirmRevoke}
          <p class="muted">{ui("Для подключения после отзыва потребуется снова войти в Google. Копия профиля остаётся на Диске.")}</p>
          <div class="actions">
            <button class="secondary" disabled={busy||syncBusy} onclick={()=>drive('revoke',ui("Разрешение Google отозвано"))}>{ui("Подтвердить отзыв")}</button>
            <button class="text-button" disabled={busy||syncBusy} onclick={()=>confirmRevoke=false}>{ui("Отмена")}</button>
          </div>
        {/if}
        {#if google.connected&&info?.connected}
          <details class="disclosure"><summary>{tr(locale,'drivePull')}</summary>
            <p class="muted">{tr(locale,'drivePullConfirmHint')}</p>
            {#if confirmDrivePull}
              <div class="actions"><button class="secondary" disabled={busy||syncBusy} onclick={()=>drive('pull-finances',tr(locale,'driveApplied'))}>{tr(locale,'confirm')}</button>
              <button class="text-button" disabled={busy||syncBusy} onclick={()=>confirmDrivePull=false}>{tr(locale,'cancel')}</button></div>
            {:else}<button class="secondary" disabled={busy||syncBusy} onclick={()=>confirmDrivePull=true}>{tr(locale,'drivePull')}</button>{/if}
          </details>
        {/if}
      {/if}
    </details>
    {#if info?.connected&&info.enabled}<details class="disclosure"><summary>{ui("Видимость профиля")}</summary>
      <div class="actions"><button class="secondary" disabled={busy||syncBusy} onclick={()=>run(loadVisibility,ui("Видимость загружена"))}>{ui("Обновить настройки")}</button></div>
      <div class="profile-privacy-grid">{#each Object.entries(privacyOptions) as [key,label]}<label class="privacy-option switch-row"><span>{ui(label)}</span><input type="checkbox" role="switch" bind:checked={visibility[key]}/></label>{/each}</div>
      <button class="primary privacy-save" disabled={busy||syncBusy} onclick={()=>cloudTask('privacy',{options:visibility})}>{ui("Сохранить видимость")}</button>
      <p class="muted">{identityText(locale,'hint')}</p>
    </details>{/if}
  </section>{/if}
  <section class="glass card settings-card">
    <h2><Database size={19}/> {ui("Данные и резервные копии")}</h2>
    {#if !w.advanced}<p class="muted">{t('simpleBackupHint')}</p>{/if}
    <div class="actions"><button class="secondary" disabled={busy} onclick={()=>run(()=>api.storage('backup'))}>{w.advanced?ui("Сохранить копию"):t('simpleLocalBackup')}</button>
      {#if w.advanced}<button class="secondary" disabled={busy} onclick={()=>run(()=>api.storage('csv'))}>{ui("Экспорт CSV")}</button>
      <button class="secondary" disabled={busy} onclick={()=>run(()=>api.storage('folder'),ui("Папка открыта"))}>{ui("Папка данных")} <ExternalLink size={15}/></button>{/if}</div>
    {#if w.advanced}<details class="disclosure"><summary>{ui("Расширенные технические настройки")}</summary>
      {#if info}<p class="muted">{ui("Очередь ·")} {info.status.pending} {ui("· Конфликты ·")} {info.status.conflicts}</p>
        {#each info.stockRejections as [id,description,value]}<div class="row-detail"><p>{description} · {money(value)}</p><button class="secondary" onclick={()=>cloudTask('dismiss-stock',{id})}>{ui("Отметить обработанной")}</button></div>{/each}
        {#each info.conflicts as conflict}<div class="row-detail"><p>{conflict.entity} · {conflict.id}</p>
          <details><summary>{ui("Версии")}</summary><pre>{conflict.local}</pre><pre>{conflict.remote}</pre></details>
          <button class="secondary" onclick={()=>cloudTask('resolve',{entity:conflict.entity,id:conflict.id,local:true})}>{ui("Принять локальную")}</button>
          <button class="secondary" onclick={()=>cloudTask('resolve',{entity:conflict.entity,id:conflict.id,local:false})}>{ui("Принять облачную")}</button></div>{/each}
      {/if}
      <div class="field-line"><label for="reconcile-threshold">{ui("Порог сверки, $")}</label><input id="reconcile-threshold" inputmode="numeric" value={String(prefs.reconciliation_threshold??'200')} onchange={(event)=>set('reconciliation_threshold',event.currentTarget.value)}/></div>
      <div class="actions"><button class="secondary" disabled={busy} onclick={()=>run(()=>api.storage('check'))}>{ui("Проверить SQLite")}</button>
        {#if info?.connected}<button class="secondary" disabled={busy||syncBusy} onclick={()=>cloudTask('rotate')}>{ui("Сменить ключ")}</button>{/if}</div>
    </details>{/if}
  </section>
  <section class="glass card settings-card">
    <h2><Shield size={19}/> {tr(locale,'deleteDataTitle')}</h2>
    <p class="muted">{tr(locale,'deleteDataDescription')}</p>
    <div class="actions">
      <button class="secondary" disabled={busy||syncBusy} onclick={()=>confirmDeletion('purge-local')}>{tr(locale,'deleteLocal')}</button>
      {#if info?.connected}<button class="danger" disabled={busy||syncBusy} onclick={()=>confirmDeletion('delete-account')}>{tr(locale,'deleteAccount')}</button>{/if}
    </div>
  </section>
  <dialog class="dialog glass" bind:this={deletionDialog} oncancel={(event)=>{if(busy)event.preventDefault();}}>
    <form onsubmit={(event)=>{event.preventDefault();void deleteData();}}>
      <header class="dialog-header"><h2>{tr(locale,deletionKind==='delete-account'?'deleteAccount':'deleteLocal')}</h2>
        <button class="icon-button" type="button" disabled={busy||syncBusy} aria-label={tr(locale,'close')} onclick={()=>deletionDialog?.close()}><X size={20}/></button>
      </header>
      <p>{tr(locale,deletionKind==='delete-account'?'deleteAccountDetails':'deleteLocalDetails')}</p>
      {#if deletionKind==='delete-account'&&!google?.connected}<p class="muted">{tr(locale,'deleteDriveDisconnected')}</p>{/if}
      <label for="deletion-confirmation">{tr(locale,'deleteTypeConfirmation')}</label>
      <input id="deletion-confirmation" autocomplete="off" bind:value={deletionConfirmation} disabled={busy||syncBusy} placeholder="DELETE"/>
      {#if deletionError}<p class="notice error" role="alert">{deletionError}</p>{/if}
      <div class="dialog-actions">
        <button class="secondary" type="button" disabled={busy||syncBusy} onclick={()=>deletionDialog?.close()}>{tr(locale,'cancel')}</button>
        <button class="danger" type="submit" disabled={busy||deletionConfirmation!=='DELETE'}>{tr(locale,'deleteConfirm')}</button>
      </div>
    </form>
  </dialog>
  <dialog class="dialog glass" bind:this={helper}>
    <header class="dialog-header"><h2>{ui("Игровой помощник")}</h2><button class="icon-button" aria-label={ui("Закрыть")} onclick={()=>helper?.close()}><X size={20}/></button></header>
    <label class="switch-row"><span>{ui("Запускать вместе с Windows")}</span><input type="checkbox" role="switch" checked={Boolean(prefs.autostart)} onchange={(event)=>{const enabled=event.currentTarget.checked;void run(async()=>{await api.native('autostart',{enabled});await preferences()})}}/></label>
    <label class="switch-row"><span>{ui("Показывать виджеты при запуске GTA")}</span><input type="checkbox" role="switch" checked={prefs.game_widgets==='1'} onchange={(event)=>set('game_widgets',event.currentTarget.checked)}/></label>
    <label for="hotkey">{ui("Комбинация Alt +")}</label><input id="hotkey" maxlength="1" value={String(prefs.game_hotkey??'N')} onchange={(event)=>set('game_hotkey',event.currentTarget.value.toUpperCase())}/>
    <label for="ai-hotkey">{t('aiHotkey')} · Alt +</label><input id="ai-hotkey" maxlength="1" value={String(prefs.ai_hotkey??'')} placeholder="—" onchange={(event)=>set('ai_hotkey',event.currentTarget.value.toUpperCase())}/>
    <label for="voice-hotkey">{t('voiceHotkey')} · Alt +</label><input id="voice-hotkey" maxlength="1" value={String(prefs.ai_voice_hotkey??'')} placeholder="—" onchange={(event)=>set('ai_voice_hotkey',event.currentTarget.value.toUpperCase())}/>
    <label for="processes">{ui("Игровые процессы")}</label><input id="processes" value={String(prefs.game_processes??'GTA5.exe, GTA5_Enhanced.exe')} onchange={(event)=>set('game_processes',event.currentTarget.value)}/>
    <div class="actions"><button class="secondary" onclick={()=>api.native('quick')}>{ui("Быстрое меню")}</button><button class="primary" onclick={()=>helper?.close()}>{ui("Готово")}</button></div>
  </dialog>
  <dialog class="dialog glass" bind:this={restore}><form onsubmit={(event)=>{event.preventDefault();void cloudTask('restore',{code:recoveryCode})}}>
    <header class="dialog-header"><h2>{ui("Восстановить профиль")}</h2><button class="icon-button" type="button" aria-label={ui("Закрыть")} onclick={()=>restore?.close()}><X size={20}/></button></header>
    <label for="restore-settings-code">{ui("Код восстановления")}</label><input id="restore-settings-code" type="password" bind:value={recoveryCode} required/>
    {#if error}<p class="notice error" role="alert">{error}</p>{/if}
    <button class="primary full" disabled={busy||syncBusy}>{ui("Выбрать файл и восстановить")}</button>
  </form></dialog>
{/if}
{#if error}<p class="notice error" role="alert">{error}</p>{/if}
{#if status}<p class="notice" role="status">{status}</p>{/if}
