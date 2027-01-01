<script lang="ts">
  import {onMount} from 'svelte';
  import {Camera, ScanLine, Clock3, X} from 'lucide-svelte';
  import {api,message,money,type Workspace} from './api';
  import {tr,type Locale} from './i18n';
  import {uiText} from './ui-text';
  import {farmJobs, isFarmJob, jobLabel, startFarm, reconcile, type FormSpec} from './forms';
  import {farmCapability, canCapture, farmJobGuidance, farmText, type FarmCapability} from './farm-mode';
  import {farmUiText,requiresReview,unknownCapture,type CaptureSnapshot} from './farm-ui-state';
  type Region={x:number;y:number;width:number;height:number};
  type Slot={account:string;region:Region|null;track:boolean};
  type Config={slots:Slot[];interval:number;maxDelta:number;delivery:boolean;reportRegion:Region|null};
  type Observation={account:string;value?:string;stable?:boolean;review?:boolean;unreadable?:boolean;error?:string};
  type HunterPayout={id:string;session:string;amount:string;observedAt:number;format:'hunter';recorded:boolean;pending?:number};
  type AggregateObservation={state:'partial'|'review'|'pending'|'baseline'|'recorded'|'unchanged'|'already-recorded';visible?:string};
  type CaptureStatus={config:Config;session:string|null;activeJob:string|null;ready:boolean;capability:FarmCapability;status?:{rows?:Observation[];aggregate?:AggregateObservation|null;error?:string;trip?:{recorded?:boolean;error?:string};payout?:HunterPayout|null}};
  type Preview={region:Region;image:string};

  let {w,locale,open,onCaptureState}:{w:Workspace;locale:Locale;open:(spec:FormSpec)=>void;onCaptureState:(snapshot:CaptureSnapshot)=>void}=$props();
  const t=(key:string)=>tr(locale,key);
  const defaults=():Config=>({slots:[],interval:3,maxDelta:1_000_000,delivery:false,reportRegion:null});
  let config=$state<Config>(defaults());
  let verified=$state(false);
  let loading=$state(false);
  let payout=$state<HunterPayout|null>(null);
  let hunterMethod=$state<'hud'|'report'>('hud');
  let statusRequest=0;
  let poll:ReturnType<typeof setInterval>|undefined;
  let active=$state('');
  let selectedSession=$state('');
  let job=$state('');
  let activeJob=$state('');
  let observations=$state<Observation[]>([]);
  let aggregate=$state<AggregateObservation|null>(null);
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
  let capability=$derived(farmCapability(job));
  let truck=$derived(capability.mode==='truck_report');
  let hunter=$derived(capability.mode==='hunter_report');
  let configLocked=$derived(hunter&&!!active&&activeJob===job);
  let ready=$derived(verified&&(config.slots.some(slot=>slot.track&&slot.region)||truck&&(config.delivery||!!config.reportRegion)||hunter&&hunterMethod==='report'&&!!config.reportRegion));

  async function status(initial=false){
    const requested=job, requestedServer=w.server;
    if(!canCapture(requested))return;
    const request=++statusRequest;loading=true;
    try{
      const result=await api.farmCapture<CaptureStatus>('status',{job:requested});
      if(request!==statusRequest||job!==requested||w.server!==requestedServer)return;
      if(result.capability?.mode!==farmCapability(requested).mode){verified=false;onCaptureState(unknownCapture(w.server));return;}
      const loadConfig=initial||!verified&&!dirty;
      verified=true;
      active=result.session??'';activeJob=result.activeJob??'';
      const hasDetail=Boolean(active&&activeJob.trim().toLowerCase()===requested.trim().toLowerCase());
      const receipt=hasDetail?result.status:undefined;
      const knownPayout=receipt?.payout;
      onCaptureState({server:requestedServer,verified:true,activeSession:active,detailSession:hasDetail?active:'',review:requiresReview(receipt),
        recordedPayout:knownPayout?.recorded===true&&knownPayout.session===active&&typeof knownPayout.amount==='string'&&/^\d{1,19}$/.test(knownPayout.amount)&&Number.isSafeInteger(knownPayout.observedAt)?{amount:knownPayout.amount,observedAt:knownPayout.observedAt}:undefined});
      if(loadConfig){
        config=result.config;hunterMethod=config.reportRegion?'report':'hud';
        selectedSession=activeJob===job?active:jobSessions[0]?.id??'';dirty=false;
      }
      observations=activeJob===job?result.status?.rows??[]:[];
      aggregate=activeJob===job?result.status?.aggregate??null:null;
      const candidate=result.status?.payout;
      payout=hunter&&activeJob===job&&candidate?.format==='hunter'&&candidate.session===active&&typeof candidate.amount==='string'?candidate:null;
      if(activeJob===job&&result.status?.error)error=message(result.status.error);
      if(truck&&activeJob===job&&result.status?.trip?.error)error=message(result.status.trip.error);
    }catch(cause){if(request===statusRequest){verified=false;onCaptureState(unknownCapture(w.server));error=message(cause);}}
    finally{if(request===statusRequest)loading=false;}
  }
  function selectJob(next:string){
    clearInterval(poll);statusRequest++;job=next;config=defaults();verified=false;loading=false;
    active='';activeJob='';selectedSession='';observations=[];aggregate=null;payout=null;error='';dirty=false;
    onCaptureState(unknownCapture(w.server));
    if(!canCapture(next))return;
    void status(true);
    poll=setInterval(()=>{if(!document.hidden&&!busy&&!loading)void status()},2000);
  }
  onMount(()=>{
    selectJob(sessions.find(item=>canCapture(item.title))?.title??sessions[0]?.title??(w.favoriteFarm==='Автобусник'?'Водитель автобуса':w.favoriteFarm)??'');
    return()=>{clearInterval(poll);statusRequest++;};
  });
  function setHunterMethod(method:'hud'|'report'){
    if(configLocked||busy||method===hunterMethod)return;
    hunterMethod=method;
    if(method==='hud')config.reportRegion=null;
    else config.slots=[];
    config.delivery=false;dirty=true;payout=null;
  }
  function addSlot(){
    const account=w.accounts.find(item=>item.available&&['Банк','Наличные'].includes(item.name)&&!config.slots.some(slot=>slot.account===item.id));
    if(!account||config.slots.length>=2||configLocked||!capability.balance||(hunter&&hunterMethod!=='hud'))return;
    config.slots=[...config.slots,{account:account.id,track:true,region:null}];dirty=true;
  }
  async function chooseRegion(index:number|'report'){
    if(busy||configLocked||!verified||!canCapture(job))return;
    busy=true;error='';notice=t('captureCountdown');
    try{preview=await api.farmCapture<Preview>('preview',{job});selecting=index;selection=null;startPoint=null;zoom=1;previewDialog?.showModal();}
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
    if(!verified||configLocked||!canCapture(job))return;
    busy=true;error='';
    try{await api.farmCapture('save',{...config,job});dirty=false;await status();}
    catch(cause){error=message(cause);}
    finally{busy=false;}
  }
  async function enable(session:string){
    if(session&&(!verified||!canCapture(job)||dirty||!ready))return;
    busy=true;error='';
    try{await api.farmCapture('activate',{session});await status();}
    catch(cause){error=message(cause);}
    finally{busy=false;}
  }
  async function confirmPayout(){
    const candidate=payout;
    if(!hunter||!candidate||candidate.recorded||!active||candidate.session!==active||busy)return;
    busy=true;error='';
    try{await api.farmCapture('confirm-payout',{session:candidate.session,id:candidate.id});await status();}
    catch(cause){error=message(cause);}
    finally{busy=false;}
  }
</script>

<section id="farm-capture-settings" class="glass card capture-settings" data-job-mode={capability.mode} tabindex="-1">
  <header class="between"><div><h2>{#if capability.mode==='manual'}<Clock3 size={20}/>{:else}<ScanLine size={20}/>{/if} {farmText(locale,'modeTitle')}</h2><p class="muted">{farmText(locale,'modeIntro')}</p></div>
    {#if active&&verified}<span class="positive">{farmText(locale,'active')} · {jobLabel(locale,activeJob)}</span>{/if}</header>
  <label for="capture-job">{t('captureJob')}</label>
  <select id="capture-job" value={job} disabled={busy||dirty} onchange={event=>selectJob(event.currentTarget.value)}>
    <option value="">{t('select')}</option>
    {#each farmJobs as group}<optgroup label={uiText(locale,group.label)}>{#each group.jobs as [name]}<option value={name}>{jobLabel(locale,name)}</option>{/each}</optgroup>{/each}
    {#each customJobs as name}<option value={name}>{name}</option>{/each}
  </select>
  {#if job}
  <div class="farm-mode-summary">
    <strong>{farmText(locale,capability.mode==='manual'?'manual':'available')} · {jobLabel(locale,job)}</strong>
    <p class="muted">{farmJobGuidance(locale,job)}</p>
    {#if capability.mode==='manual'}<p>{farmText(locale,'noCapture')}</p>{/if}
    {#if !w.farm.some(item=>item.title===job&&(item.state==='Running'||item.state==='Paused'))}
      <button class="secondary" onclick={()=>open(startFarm(w,job))}>{farmText(locale,'startSelected')}</button>
    {/if}
  </div>
  {#if capability.mode!=='manual'}
  {#if loading&&!verified}<p class="muted" role="status">{farmText(locale,'checking')}</p>
  {:else if !verified}<p class="muted">{farmText(locale,'captureUnavailable')}</p><button class="secondary" onclick={()=>status(true)}>{farmText(locale,'retry')}</button>
  {:else}
  <details class="disclosure" oninput={()=>dirty=true}>
    <summary>{farmUiText(locale,'how')} · {t('captureConfigure')}</summary>
    <p class="muted">{t('capturePrivacy')}</p>
    {#if hunter}
      <div class="row-detail">
        <h3>{farmText(locale,'hunterMethod')}</h3>
        <div class="actions">
          <button type="button" class={hunterMethod==='hud'?'primary':'secondary'} aria-pressed={hunterMethod==='hud'} disabled={busy||configLocked} onclick={()=>setHunterMethod('hud')}>{farmText(locale,'hunterHud')}</button>
          <button type="button" class={hunterMethod==='report'?'primary':'secondary'} aria-pressed={hunterMethod==='report'} disabled={busy||configLocked} onclick={()=>setHunterMethod('report')}>{farmText(locale,'hunterWindow')}</button>
        </div><p class="muted">{farmText(locale,'hunterExclusive')}</p>
      </div>
    {/if}
    <fieldset class="capture-fields" disabled={busy||configLocked}>
    {#if !hunter||hunterMethod==='hud'}
    <p class="muted">{t('capturePairHint')}</p>
    <div class="stack">
      {#each config.slots as slot,index}
        <div class="row-detail capture-slot">
          <div class="between">
            <label for={'capture-account-'+index}>{t('captureHudLine')} {index+1}</label>
            <button class="icon-button" aria-label={t('close')} onclick={()=>{config.slots=config.slots.filter((_,i)=>i!==index);dirty=true;}}><X size={17}/></button>
          </div>
          <select id={'capture-account-'+index} bind:value={slot.account} onchange={()=>dirty=true}>
            {#each w.accounts.filter(account=>account.id===slot.account||(account.available&&['Банк','Наличные'].includes(account.name))) as account}<option value={account.id}>{account.name}</option>{/each}
          </select>
          <div class="actions"><button class="secondary" disabled={busy} onclick={()=>chooseRegion(index)}><Camera size={16}/> {t('captureSelectRegion')}</button>
            {#if slot.region}<span class="muted">{slot.region.width}×{slot.region.height}</span>{/if}</div>
          <label class="check"><input type="checkbox" bind:checked={slot.track} onchange={()=>dirty=true}/>{t('captureUseForFarm')}</label>
        </div>
      {/each}
    </div>
    <div class="actions"><button class="secondary" disabled={config.slots.length>=2||config.slots.length>=w.accounts.filter(item=>item.available&&['Банк','Наличные'].includes(item.name)).length} onclick={addSlot}>{t('captureAddAccount')}</button></div>
    {/if}
    {#if truck||hunter&&hunterMethod==='report'}<div class="row-detail">
      <h3>{hunter?farmText(locale,'hunterReport'):t('captureTripReport')}</h3><p class="muted">{hunter?farmText(locale,'hunterReportDetail'):t('captureTripDescription')}</p>
      <div class="actions"><button class="secondary" disabled={busy} onclick={()=>chooseRegion('report')}>{t('captureSelectRegion')}</button>
        {#if config.reportRegion}<span class="muted">{config.reportRegion.width}×{config.reportRegion.height}</span><button class="text-button" onclick={()=>{config.reportRegion=null;dirty=true;}}>{t('captureRemoveRegion')}</button>{/if}
      </div>
    </div>{/if}
    {#if truck}<label class="switch-row"><span>{t('captureDelivery')}</span><input type="checkbox" role="switch" bind:checked={config.delivery} onchange={()=>dirty=true}/></label>{/if}
    <div class="field-line"><label for="capture-interval">{t('captureInterval')}</label><input id="capture-interval" type="number" min="3" max="30" bind:value={config.interval}/></div>
    {#if !hunter||hunterMethod==='hud'}<div class="field-line"><label for="capture-limit">{t('captureLimit')}</label><input id="capture-limit" type="number" min="1" max="100000000" bind:value={config.maxDelta}/></div>{/if}
    </fieldset>
    <div class="actions"><button class="primary" disabled={busy||configLocked||!dirty||config.slots.some(slot=>!slot.region||!slot.account)} onclick={save}>{t('save')}</button>{#if dirty}<button class="secondary" disabled={busy} onclick={()=>status(true)}>{t('cancel')}</button>{/if}</div>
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
  {#if payout&&hunter&&payout.session===active}
    <div class="row-detail hunter-payout" aria-live="polite">
      <div class="between"><strong>{farmText(locale,'hunterPayout')}</strong><strong class="positive">{money(payout.amount)}</strong></div>
      {#if typeof payout.pending==='number'&&payout.pending>1}<small class="muted">{farmText(locale,'hunterPending')}: {payout.pending}</small>{/if}
      {#if payout.recorded}<p class="positive">{farmText(locale,'hunterRecorded')}</p>
      {:else}<p class="muted">{farmText(locale,'hunterPayoutNote')}</p><button class="primary" disabled={busy} onclick={confirmPayout}>{farmText(locale,'hunterConfirm')}</button>{/if}
    </div>
  {/if}
  {/if}
  {/if}
  {#if aggregate&&capability.balance}
    <div class="glass row-detail" aria-live="polite">
      {#if aggregate.visible&&aggregate.state!=='pending'}<div class="between"><span>{t('capturePairTotal')}</span><strong>{money(aggregate.visible)}</strong></div>{/if}
      {#if aggregate.state==='partial'||aggregate.state==='review'}
        <p class="muted">{t(aggregate.state==='partial'?'capturePairPartial':'capturePairReview')}</p>
        <button class="secondary" onclick={()=>open(reconcile(w))}>{uiText(locale,'Сверить баланс')}</button>
      {/if}
    </div>
  {/if}
  {#if observations.length&&capability.mode!=='manual'}<div class="stack">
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
  <p class="muted">{selecting==='report'&&hunter?farmText(locale,'hunterReportDetail'):t(selecting==='report'?'captureReportDrag':'captureDrag')}</p>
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
  .capture-fields{border:0;padding:0;margin:0;min-width:0;display:grid;gap:12px}
  .farm-mode-summary,.hunter-payout{display:grid;gap:8px;padding:14px;border:1px solid var(--line);border-radius:14px;background:var(--field)}
  .farm-mode-summary button,.hunter-payout button{justify-self:start}
  .farm-mode-summary p{line-height:1.5}
  .capture-settings :global(.capture-fields[disabled]){opacity:.8}
  .capture-dialog{width:min(920px,94vw)}
  .capture-viewport{max-height:48vh;overflow:auto;scrollbar-width:none;border-radius:12px}
  .capture-viewport::-webkit-scrollbar{display:none}
  .capture-preview{position:relative;cursor:crosshair;touch-action:none;user-select:none;overflow:hidden;border-radius:12px}
  .capture-preview img{display:block;width:100%;height:auto;pointer-events:none}
  .capture-mark{position:absolute;border:2px solid var(--accent);background:#a997fa33;pointer-events:none}
</style>
