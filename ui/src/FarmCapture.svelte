<script lang="ts">
  import {onMount} from 'svelte';
  import {Camera, ScanLine, X, Github} from 'lucide-svelte';
  import {api,message,money,type Workspace} from './api';
  import {tr,type Locale} from './i18n';
  import {uiText} from './ui-text';
  import {farmJobs, isFarmJob, jobLabel} from './forms';
  type Region={x:number;y:number;width:number;height:number};
  type Slot={account:string;region:Region|null;track:boolean};
  type Config={slots:Slot[];interval:number;maxDelta:number;delivery:boolean;reportRegion:Region|null};
  type Observation={account:string;value?:string;stable?:boolean;review?:boolean;unreadable?:boolean;error?:string};
  type CaptureStatus={config:Config;session:string|null;activeJob:string|null;ready:boolean;status?:{rows?:Observation[];error?:string;trip?:{recorded?:boolean;error?:string}}};
  type Preview={region:Region;image:string};

  let {w,locale}:{w:Workspace;locale:Locale}=$props();
  const t=(key:string)=>tr(locale,key);
  let config=$state<Config>({slots:[],interval:3,maxDelta:1_000_000,delivery:false,reportRegion:null});
  let active=$state('');
  let selectedSession=$state('');
  let job=$state('');
  let activeJob=$state('');
  let observations=$state<Observation[]>([]);
  let busy=$state(false);
  let error=$state('');
  let notice=$state('');
  let dirty=$state(false);
  let preview=$state<Preview|null>(null);
  let selecting=$state<number|'report'|null>(null);
  let startPoint=$state<{x:number;y:number}|null>(null);
  let selection=$state<{x:number;y:number;width:number;height:number}|null>(null);
  let previewDialog=$state<HTMLDialogElement>();
  let zoom=$state(1);
  let sessions=$derived(w.farm.filter(item=>item.state==='Running'&&!item.needsConfirmation));
  let jobSessions=$derived(sessions.filter(item=>item.title===job));
  let customJobs=$derived([...new Set([...sessions.map(item=>item.title),w.favoriteFarm??''].filter(name=>name&&!isFarmJob(name)))]);
  let truck=$derived(job.toLowerCase().includes('дальноб'));
  let ready=$derived(config.slots.some(slot=>slot.track&&slot.region)||truck&&(config.delivery||!!config.reportRegion));

  async function status(initial=false){
    try{
      const requested=job;
      const result=await api.farmCapture<CaptureStatus>('status',{job:requested});
      active=result.session??'';activeJob=result.activeJob??'';
      if(initial&&requested===job){config=result.config;selectedSession=activeJob===job?active:jobSessions[0]?.id??'';dirty=false;}
      observations=activeJob===job?result.status?.rows??[]:[];
      if(activeJob===job&&result.status?.error)error=message(result.status.error);
      if(truck&&activeJob===job&&result.status?.trip?.error)error=message(result.status.trip.error);
    }catch(cause){error=message(cause);}
  }
  onMount(()=>{
    job=sessions[0]?.title??w.favoriteFarm??'';
    void status(true);
    const timer=setInterval(()=>{if(!document.hidden&&!busy)void status()},2000);
    return()=>clearInterval(timer);
  });
  function addSlot(){
    const account=w.accounts.find(item=>!config.slots.some(slot=>slot.account===item.id));
    if(!account||config.slots.length>=2)return;
    config.slots=[...config.slots,{account:account.id,track:config.slots.length===0,region:null}];dirty=true;
  }
  async function chooseRegion(index:number|'report'){
    if(busy)return;
    busy=true;error='';notice=t('captureCountdown');
    try{preview=await api.farmCapture<Preview>('preview');selecting=index;selection=null;startPoint=null;zoom=1;previewDialog?.showModal();}
    catch(cause){error=message(cause);}
    finally{busy=false;notice='';}
  }
  function point(event:PointerEvent){
    const box=(event.currentTarget as HTMLElement).getBoundingClientRect();
    return {x:Math.max(0,Math.min(1,(event.clientX-box.left)/box.width)),y:Math.max(0,Math.min(1,(event.clientY-box.top)/box.height))};
  }
  function down(event:PointerEvent){
    if(event.button!==0)return;
    event.preventDefault();(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    startPoint=point(event);selection=null;
  }
  function move(event:PointerEvent){
    if(!startPoint)return;
    const end=point(event);
    selection={x:Math.min(startPoint.x,end.x),y:Math.min(startPoint.y,end.y),width:Math.abs(startPoint.x-end.x),height:Math.abs(startPoint.y-end.y)};
  }
  function up(event:PointerEvent){move(event);startPoint=null;}
  function accept(){
    if(!selection||!preview||selecting===null)return;
    const bounds=preview.region;
    const region={x:bounds.x+Math.floor(selection.x*bounds.width),y:bounds.y+Math.floor(selection.y*bounds.height),
      width:Math.floor(selection.width*bounds.width),height:Math.floor(selection.height*bounds.height)};
    if(selecting==='report'){
      if(region.width<100||region.height<100||region.width>1920||region.height>1600){error=t('captureReportRegionError');return;}
      config.reportRegion=region;
    }else{
      if(region.width<20||region.height<12||region.width>1024||region.height>512){error=t('captureRegionError');return;}
      config.slots[selecting].region=region;
    }
    dirty=true;previewDialog?.close();
  }
  async function save(){
    busy=true;error='';
    try{await api.farmCapture('save',{...config,job});dirty=false;await status();}
    catch(cause){error=message(cause);}
    finally{busy=false;}
  }
  async function enable(session:string){
    busy=true;error='';
    try{await api.farmCapture('activate',{session});await status();}
    catch(cause){error=message(cause);}
    finally{busy=false;}
  }
</script>

<section class="glass card capture-settings">
  <header class="between"><div><h2><ScanLine size={20}/> {t('captureTitle')}</h2><p class="muted">{t('captureDescription')}</p></div>
    {#if active}<span class="positive">{t('captureActive')}</span>{/if}</header>
  <label for="capture-job">{t('captureJob')}</label>
  <select id="capture-job" value={job} disabled={busy||dirty} onchange={event=>{job=event.currentTarget.value;error='';void status(true)}}>
    <option value="">{t('select')}</option>
    {#each farmJobs as group}<optgroup label={uiText(locale,group.label)}>{#each group.jobs as [name]}<option value={name}>{jobLabel(locale,name)}</option>{/each}</optgroup>{/each}
    {#each customJobs as name}<option value={name}>{name}</option>{/each}
  </select>
  {#if job}
  {#if !truck}<details class="capture-help"><summary>{t('captureJobLimited')}</summary><p class="muted">{t('captureJobHelp')}</p><button type="button" class="secondary" onclick={()=>api.farmSuggestion(job).catch(cause=>error=message(cause))}><Github size={16}/>{t('captureJobSuggest')}</button></details>{/if}
  <details class="disclosure" oninput={()=>dirty=true}>
    <summary>{t('captureConfigure')}</summary>
    <p class="muted">{t('capturePrivacy')}</p>
    <div class="stack">
      {#each config.slots as slot,index}
        <div class="row-detail capture-slot">
          <div class="between">
            <label for={'capture-account-'+index}>{t('accounts')} {index+1}</label>
            <button class="icon-button" aria-label={t('close')} onclick={()=>{config.slots=config.slots.filter((_,i)=>i!==index);dirty=true;}}><X size={17}/></button>
          </div>
          <select id={'capture-account-'+index} bind:value={slot.account} onchange={()=>dirty=true}>
            {#each w.accounts as account}<option value={account.id}>{account.name}</option>{/each}
          </select>
          <div class="actions"><button class="secondary" disabled={busy} onclick={()=>chooseRegion(index)}><Camera size={16}/> {t('captureSelectRegion')}</button>
            {#if slot.region}<span class="muted">{slot.region.width}×{slot.region.height}</span>{/if}</div>
          <label class="check"><input type="checkbox" bind:checked={slot.track} onchange={()=>dirty=true}/>{t('captureUseForFarm')}</label>
        </div>
      {/each}
    </div>
    <div class="actions"><button class="secondary" disabled={config.slots.length>=2||config.slots.length>=w.accounts.length} onclick={addSlot}>{t('captureAddAccount')}</button></div>
    {#if truck}<div class="row-detail">
      <h3>{t('captureTripReport')}</h3><p class="muted">{t('captureTripDescription')}</p>
      <div class="actions"><button class="secondary" disabled={busy} onclick={()=>chooseRegion('report')}>{t('captureSelectRegion')}</button>
        {#if config.reportRegion}<span class="muted">{config.reportRegion.width}×{config.reportRegion.height}</span><button class="text-button" onclick={()=>{config.reportRegion=null;dirty=true;}}>{t('captureRemoveRegion')}</button>{/if}
      </div>
    </div>
    <label class="switch-row"><span>{t('captureDelivery')}</span><input type="checkbox" role="switch" bind:checked={config.delivery} onchange={()=>dirty=true}/></label>{/if}
    <div class="field-line"><label for="capture-interval">{t('captureInterval')}</label><input id="capture-interval" type="number" min="3" max="30" bind:value={config.interval}/></div>
    <div class="field-line"><label for="capture-limit">{t('captureLimit')}</label><input id="capture-limit" type="number" min="1" max="100000000" bind:value={config.maxDelta}/></div>
    <div class="actions"><button class="primary" disabled={busy||!dirty||config.slots.some(slot=>!slot.region||!slot.account)} onclick={save}>{t('save')}</button>{#if dirty}<button class="secondary" disabled={busy} onclick={()=>status(true)}>{t('cancel')}</button>{/if}</div>
  </details>
  {#if active}
    <div class="actions"><button class="secondary" disabled={busy} onclick={()=>enable('')}>{t('captureStop')}</button></div>
  {:else}
    <div class="field-line">
      <label for="capture-session">{t('captureSession')}</label><select id="capture-session" bind:value={selectedSession}>
        <option value="">{t('select')}</option>{#each jobSessions as session}<option value={session.id}>{jobLabel(locale,session.title)}</option>{/each}
      </select>
      <button class="primary" disabled={busy||dirty||!selectedSession||!ready} onclick={()=>enable(selectedSession)}>{t('captureStart')}</button>
    </div>
  {/if}
  {/if}
  {#if observations.length}<div class="stack">
    {#each observations as row}
      <div class="between"><span>{w.accounts.find(item=>item.id===row.account)?.name??row.account}</span>
        <strong class:negative={row.review||row.unreadable||Boolean(row.error)}>{row.review?t('captureReview'):row.error??(row.unreadable?t('captureUnreadable'):row.value?money(row.value):'…')} </strong></div>
    {/each}
  </div>{/if}
  {#if notice}<p class="notice" role="status">{notice}</p>{/if}
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
</section>

<dialog class="dialog glass capture-dialog" bind:this={previewDialog} onclose={()=>{preview=null;selecting=null;selection=null;}}>
  <header class="dialog-header"><h2>{t('captureSelectRegion')}</h2><button class="icon-button" aria-label={t('close')} onclick={()=>previewDialog?.close()}><X size={18}/></button></header>
  <p class="muted">{t(selecting==='report'?'captureReportDrag':'captureDrag')}</p>
  {#if preview}
    <label class="field-line"><span>{t('captureZoom')} · {Math.round(zoom*100)}%</span><input type="range" min="1" max="3" step="0.25" bind:value={zoom}/></label>
    <div class="capture-viewport"><div class="capture-preview" style:width={(zoom*100)+'%'} role="presentation" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={()=>startPoint=null}>
      <img src={preview.image} alt={t('capturePreview')} draggable="false"/>
      {#if selection}<div class="capture-mark" style:left={selection.x*100+'%'} style:top={selection.y*100+'%'} style:width={selection.width*100+'%'} style:height={selection.height*100+'%'}></div>{/if}
    </div></div>
    {#if error}<p class="notice error" role="alert">{error}</p>{/if}
    <footer class="dialog-actions"><button class="secondary" onclick={()=>previewDialog?.close()}>{t('cancel')}</button><button class="primary" disabled={!selection} onclick={accept}>{t('save')}</button></footer>
  {/if}
</dialog>

<style>
  .capture-settings{display:grid;gap:12px;margin-top:16px}
  .capture-settings h2{display:flex;align-items:center;gap:8px}
  .capture-slot{display:grid;gap:8px}
  .capture-dialog{width:min(920px,94vw)}
  .capture-viewport{max-height:48vh;overflow:auto;scrollbar-width:none;border-radius:12px}
  .capture-viewport::-webkit-scrollbar{display:none}
  .capture-preview{position:relative;cursor:crosshair;touch-action:none;user-select:none;overflow:hidden;border-radius:12px}
  .capture-preview img{display:block;width:100%;height:auto;pointer-events:none}
  .capture-mark{position:absolute;border:2px solid var(--accent);background:#a997fa33;pointer-events:none}
</style>
