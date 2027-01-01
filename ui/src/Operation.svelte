<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { CircleAlert, ImagePlus, X } from 'lucide-svelte';
  import { api, money, message, type Workspace, type Payload, type Money } from './api';
  import { parseEntryAmount, type EntryAmountIssue } from './entry-form';
  import { farmJobs, isFarmJob, jobLabel, type Field, type FormSpec } from './forms';
  import { farmCapability, canCapture, farmText, farmJobGuidance } from './farm-mode';
  import type { Locale } from './i18n';
  import { uiText } from './ui-text';
  import FarmSessionSummary from './FarmSessionSummary.svelte';
  import {summaryText} from './farm-session-report';
  let { spec, workspace, locale, onClose, onSaved, onMulti, onHistory }: {spec:FormSpec;workspace:Workspace;locale:Locale;onClose:()=>void;onSaved:(announce?:boolean)=>Promise<void>;onMulti:()=>void;onHistory:()=>void}=$props();
  const t=(text:string)=>uiText(locale,text);
  let dialog:HTMLDialogElement;
  let opener:HTMLElement|null=null;
  let closing=false;

  let values=$state<Record<string,string|boolean>>({});
  let busy=$state(false);
  let error=$state('');
  let amountIssue=$state<EntryAmountIssue|null>(null);
  let entryType=$derived(spec.name==='entry'&&(spec.values?.type==='income'||spec.values?.type==='expense')?spec.values.type:null);
  let savedFarm=$state<{server:string;id:string;completed:boolean}|null>(null);
  let savedEntry=$state<{type:'income'|'expense';amount:bigint;server:string}|null>(null);
  const isEntryAmount=(field:Field)=>Boolean(entryType&&field.key==='amount');
  const amountErrorText=(issue:EntryAmountIssue)=>t(issue==='positive'?'Введите сумму больше нуля.':'Введите целую сумму в допустимом диапазоне.');
  function checkEntryAmount(){
    const result=parseEntryAmount(values.amount);
    amountIssue=result.error;
    return result;
  }
  function closeDialog(restore=true,after=onClose){
    if(closing)return;
    closing=true;
    if(dialog.open)dialog.close();
    after();
    if(restore)queueMicrotask(()=>{
      if(opener?.isConnected&&!document.querySelector('dialog[open]'))opener.focus({preventScroll:true});
    });
  }
  function dismiss(){if(!busy)closeDialog();}
  let quoted=$state<{cost:Money;proceeds:Money;commission:Money;profit:Money;gross:Money}|null>(null);
  let impacts=$state<{name:string;before:Money;after:Money}[]|null>(null);
  let photoFile=$state<File|null>(null);
  let savedProduct=$state<string|null>(null);
  let customJob=$state(false);
  let captureReady=$state(false);
  let captureChecking=$state(false);
  let captureRequest=0;
  let selectedJob=$derived(String(values.title??''));
  let selectedCapability=$derived(farmCapability(selectedJob));
  let finishSession=$derived(spec.name==='farm-state'&&spec.values?.state==='2'?workspace.farm.find(s=>s.id===spec.values?.id):undefined);
  let linkedSession=$derived(spec.name==='entry'&&spec.values?.session?workspace.farm.find(s=>s.id===spec.values?.session):undefined);
  const id=crypto.randomUUID();
  function initial(field:Field) {return spec.values?.[field.key] ?? field.value ?? (field.type==='check'?false:'')}
  onMount(()=> {
    opener=document.activeElement instanceof HTMLElement?document.activeElement:null;
    values=Object.fromEntries([...spec.fields,...(spec.extra??[])].map(field=>[field.key,initial(field)]));
    if(spec.name==='farm-start'){
      customJob=Boolean(values.title)&&!isFarmJob(String(values.title))&&!canCapture(String(values.title));
      void chooseFarmJob(String(values.title??''),true);
    }
    if(spec.name==='farm-summary-view'&&typeof spec.values?.id==='string')savedFarm={server:workspace.server,id:spec.values.id,completed:false};
    dialog.showModal();
    queueMicrotask(()=>{
      const first=dialog.querySelector<HTMLElement>("input:not([type=checkbox]),select,textarea");
      first?.focus();
      if(entryType&&first instanceof HTMLInputElement&&first.value==='0')first.select();
    });
    return ()=>{captureRequest++;};
  });
  function change() {quoted=null;impacts=null;error=''}
  async function chooseFarmJob(job:string,initial=false){
    const request=++captureRequest;
    values.title=job;values.autoCapture=false;captureReady=false;captureChecking=false;
    if(!initial)change();
    if(customJob||!canCapture(job))return;
    captureChecking=true;
    try{
      const status=await api.farmCapture<{ready:boolean;capability?:{mode:string}}>('status',{job});
      if(request!==captureRequest||values.title!==job||customJob)return;
      captureReady=status.ready===true&&status.capability?.mode===farmCapability(job).mode;
      // Preserve the familiar calibrated trucker default only. Other jobs
      // require explicit opt-in; merely selecting a job never starts capture.
      values.autoCapture=captureReady&&farmCapability(job).mode==='truck_report';
    }catch{/* Manual tracking remains available when capture is unavailable. */}
    finally{if(request===captureRequest)captureChecking=false;}
  }
  function choosePhoto(file?:File){
    if(!file){photoFile=null;return;}
    if(file.size>16*1024*1024||!['image/jpeg','image/png','image/webp'].includes(file.type)){
      photoFile=null;error=t('Выбери PNG, JPEG или WebP до 16 МБ.');return;
    }
    error='';photoFile=file;
  }
  function imageBytes(file:File):Promise<string>{
    return new Promise((resolve,reject)=>{
      const reader=new FileReader();
      reader.onload=()=>resolve(String(reader.result).split(',')[1]);
      reader.onerror=()=>reject(reader.error);
      reader.readAsDataURL(file);
    });
  }
  async function pastePhoto(){
    if(busy)return;
    try{
      const image=await api.photo('clipboard','','');
      if(!image)throw new Error(t('В буфере обмена нет фотографии.'));
      const blob=await (await fetch(image)).blob();
      choosePhoto(new File([blob],'clipboard.webp',{type:'image/webp'}));
    }catch(cause){error=message(cause);}
  }
  function pasteIntoForm(event:ClipboardEvent){
    if(spec.name!=='stock-buy'||busy)return;
    const file=Array.from(event.clipboardData?.files??[]).find(item=>item.type.startsWith('image/'));
    if(file){event.preventDefault();choosePhoto(file);}
  }
  const grouped = new Intl.NumberFormat('ru-RU');
  function groupMoney(field:Field){
    if(field.type!=='number'||!field.label.includes('$'))return;
    if(isEntryAmount(field)){
      const result=parseEntryAmount(values[field.key]);
      if(result.error===null)values[field.key]=grouped.format(result.amount);
      return;
    }
    const number=String(values[field.key]??'').replace(/[\s\u202f\u00a0]/g,'');
    if(/^-?\d+$/.test(number))values[field.key]=grouped.format(BigInt(number));
  }
  async function submit(event:SubmitEvent) {
    event.preventDefault();
    if(busy||savedEntry||savedFarm)return;
    const entryAmount=entryType?checkEntryAmount():null;
    if(entryAmount?.error){dialog.querySelector<HTMLElement>('#form-amount')?.focus();return;}
    // Lock this dialog before any await; retries retain the original requestId.
    busy=true;error='';
    const submittedServer=workspace.server;
    const submittedType=entryType;
    try {
      const payload:Payload={requestId:id,...spec.values,...values};
      if(spec.name==='farm-start')payload.autoCapture=!customJob&&canCapture(selectedJob)&&captureReady&&values.autoCapture===true;
      if(linkedSession)payload.session=linkedSession.id;
      if(spec.name==='farm-state'&&spec.values?.state==='2')payload.expectedServer=submittedServer;
      if(spec.name==='reconcile') {
        payload.expected=workspace.accounts.find(account=>account.id===values.account)?.balance;
      }
      if(spec.name==='stock-sell') {
        if (!quoted) {quoted=await api.action('stock-quote',payload);return;}
        payload.quotedCost=quoted.cost;
      }
      if(spec.name==='trade-edit' && !impacts) {impacts=await api.action('trade-impact',payload);return;}
      if(spec.name==='stock-buy'&&photoFile){
        if(!savedProduct){savedProduct=await api.action<string>(spec.name,payload);await onSaved();}
        await api.photo('put','trade',savedProduct,await imageBytes(photoFile));
        closeDialog();
        return;
      }
      if(!savedProduct)await api.action(spec.name,payload);
      if(spec.name==='farm-state'&&spec.values?.state==='2'&&typeof spec.values.id==='string'){
        // Successful native transition only. Read the report independently:
        // a failed refresh must never offer the finish action a second time.
        savedFarm={server:submittedServer,id:spec.values.id,completed:true};
        try{await onSaved(false)}catch{/* The report has its own retryable read. */}
        busy=false;
        await tick();dialog.querySelector<HTMLElement>('[data-farm-finish]')?.focus();
        return;
      }
      if((submittedType==='income'||submittedType==='expense')&&entryAmount&&entryAmount.error===null){
        // Only an acknowledged native operation can enter this state.
        // Never offer resubmission after that acknowledgement.
        savedEntry={type:submittedType,amount:entryAmount.amount,server:submittedServer};
        try{await onSaved(false)}
        catch{error=t('Операция записана, но список не удалось обновить.');}
        busy=false;
        await tick();
        dialog.querySelector<HTMLElement>('[data-entry-finish]')?.focus();
        return;
      }
      closeDialog();
      await onSaved();
    } catch(cause){error=(savedProduct?t('Покупка записана. Фото можно прикрепить повторно.')+' ':'')+message(cause)}
    finally{busy=false}
  }
</script>

<dialog bind:this={dialog} class="dialog glass operation-dialog" class:entry-dialog={spec.name==='entry'} aria-labelledby="operation-dialog-title" onpaste={pasteIntoForm} onclose={()=>closeDialog()} oncancel={(event)=>{event.preventDefault();dismiss()}}>
  <form onsubmit={submit}>
    <header class="dialog-header"><div><h2 id="operation-dialog-title">{savedFarm?summaryText(locale,savedFarm.completed?'complete':'title'):t(savedEntry?(savedEntry.type==='income'?'Доход записан':'Расход записан'):spec.title)}</h2><small class="operation-context">{savedFarm?savedFarm.server:savedEntry?savedEntry.server:workspace.server}</small>{#if spec.description&&!savedEntry&&!savedFarm}<p>{['reconcile','reconcile-total'].includes(spec.name)||(spec.fields.length===0&&['entry-edit','farm-state'].includes(spec.name))?t(spec.description):spec.description}</p>{/if}</div>
      <button type="button" class="icon-button" aria-label={t('Закрыть')} disabled={busy} onclick={dismiss}><X size={20}/></button>
    </header>
    {#if savedFarm}
      <FarmSessionSummary server={savedFarm.server} sessionId={savedFarm.id} activeServer={workspace.server} {locale}/>
      <footer class="dialog-actions"><button type="button" class="primary" data-farm-finish disabled={busy} onclick={dismiss}>{t('Закрыть')}</button></footer>
    {:else if savedEntry}
      <div class="entry-result" role="status">
        <strong class:positive={savedEntry.type==='income'} class:negative={savedEntry.type==='expense'}>{savedEntry.type==='income'?'+':'−'}{money(savedEntry.amount)}</strong>
        <span class="muted">{t('Операция сохранена')}</span>
      </div>
      {#if error}<p class="notice error" role="alert"><CircleAlert size={17}/>{error}</p>{/if}
      <footer class="dialog-actions">
        {#if workspace.server===savedEntry.server}<button type="button" class="secondary" disabled={busy} onclick={()=>closeDialog(false,onHistory)}>{t('Открыть историю')}</button>{/if}
        <button type="button" data-entry-finish class="primary" disabled={busy} onclick={dismiss}>{t('Закрыть')}</button>
      </footer>
    {:else}
    {#if linkedSession}<p class="muted farm-form-hint">{farmText(locale,'linked')} · {jobLabel(locale,linkedSession.title)}</p>{/if}

    {#if !savedProduct}<div class="form-grid">
      {#each spec.fields as field,index (field.key)}
        {#if field.key==='autoCapture'&&spec.name==='farm-start'}
          {#if !customJob&&selectedCapability.mode!=='manual'}
            <div class="full-span farm-form-capture">
              <label class="check"><input type="checkbox" checked={values.autoCapture===true} disabled={busy||captureChecking||!captureReady} onchange={(event)=>{values.autoCapture=event.currentTarget.checked;change()}}/>{farmText(locale,'enableCapture')}</label>
              <small class="muted">{farmText(locale,captureChecking?'checking':captureReady?'configured':'unconfigured')}</small>
            </div>
          {/if}
        {:else}{@render renderField(field,index===0)}{/if}
      {/each}
    </div>{/if}
    {#if spec.extra?.length&&!savedProduct}
      <details class="disclosure"><summary>{t('Дополнительные параметры')}</summary><div class="form-grid">
        {#each spec.extra as field (field.key)}{@render renderField(field,false)}{/each}
      </div></details>
    {/if}
    {#if spec.name==='stock-buy'}
      <label class="purchase-photo" ondragover={(event)=>event.preventDefault()} ondrop={(event)=>{event.preventDefault();if(!busy)choosePhoto(event.dataTransfer?.files[0]);}}>
        <ImagePlus size={19}/><span>{photoFile?.name??t('Добавить фото товара')}</span>
        <input aria-label={t('Добавить фото товара')} type="file" accept="image/png,image/jpeg,image/webp" disabled={busy}
          onchange={(event)=>choosePhoto(event.currentTarget.files?.[0])}/>
      </label>
      <button type="button" class="secondary" disabled={busy} onclick={pastePhoto}>{t('Вставить фото из буфера')}</button>
    {/if}
    {#if quoted}<section class="quote">
      <div>{t('Себестоимость')} <strong>{money(quoted.cost)}</strong></div>
      <div>{t('Комиссия')} <strong>{money(quoted.commission)}</strong></div>
      <div>{t('Зачисление')} <strong>{money(quoted.proceeds)}</strong></div>
      <div>{t('Чистая прибыль')} <strong class={Number(quoted.profit)<0?'negative':'positive'}>{money(quoted.profit)}</strong></div>
    </section>{/if}
    {#if impacts}<section class="quote">
      {#each impacts as impact}<div>{impact.name}<strong>{money(impact.before)} → {money(impact.after)}</strong></div>{/each}
      {#if impacts.length===0}<div>{t('Остатки на счетах сохранятся.')}</div>{/if}
    </section>{/if}
    {#if error}<p class="notice error" role="alert"><CircleAlert size={17}/>{error}</p>{/if}
    {#if spec.name==='reconcile'}<button type="button" class="text-button" disabled={busy} onclick={()=>closeDialog(false,onMulti)}>{t('Сверить несколько счетов')}</button>{/if}
    <footer class="dialog-actions">
      <button type="button" class="secondary" onclick={dismiss} disabled={busy}>{t('Отмена')}</button>
      <button type="submit" class:danger={spec.danger} class="primary" disabled={busy}>
        {t(busy?'Сохраняем…':savedProduct?'Сохранить фото':spec.name==='stock-sell'&&!quoted?'Проверить расчёт':spec.name==='trade-edit'&&!impacts?'Проверить остатки':entryType==='income'?'Записать доход':entryType==='expense'?'Записать расход':spec.submit??'Сохранить')}
      </button>
    </footer>
    {/if}
  </form>
</dialog>

{#snippet renderField(field:Field,focus:boolean)}
  {@const fieldId='form-'+field.key}
  <div class:full-span={!field.half} class="form-field">
    {#if field.type==='check'}
      {#if field.key==='showWidget'}<label class="switch-row"><span>{t(field.label)}</span><input type="checkbox" role="switch" disabled={busy} checked={Boolean(values[field.key])} onchange={(event)=>{values[field.key]=event.currentTarget.checked;change()}}/></label>
      {:else}<label class="check"><input type="checkbox" disabled={busy} checked={Boolean(values[field.key])} onchange={(event)=>{values[field.key]=event.currentTarget.checked;change()}}/>{t(field.label)}</label>{/if}
    {:else}
      <label for={fieldId}>{t(field.label)}</label>
      {#if field.type==='farm-job'}
        <select id={fieldId} disabled={busy} required value={customJob?'__custom':String(values[field.key]??'')}
          onchange={(event)=>{customJob=event.currentTarget.value==='__custom';void chooseFarmJob(customJob?'':event.currentTarget.value)}}>
          <option value="" disabled>{t('Выберите')}</option>
          {#each farmJobs as group}
            <optgroup label={t(group.label)}>
              {#each group.jobs as [name]}<option value={name}>{t(name)}</option>{/each}
            </optgroup>
          {/each}
          {#if !customJob&&selectedJob&&!isFarmJob(selectedJob)&&canCapture(selectedJob)}<option value={selectedJob}>{selectedJob}</option>{/if}
          <option value="__custom">{t('Другая работа')}</option>
        </select>
        {#if customJob}<input aria-label={t('Название работы')} placeholder={t('Название работы')} disabled={busy} required value={String(values[field.key]??'')} oninput={(event)=>{values[field.key]=event.currentTarget.value;captureRequest++;captureReady=false;captureChecking=false;values.autoCapture=false;change()}}/>{/if}
        {#if selectedJob||customJob}
          <div class="farm-form-mode" data-mode={customJob?'manual':selectedCapability.mode}>
            <strong>{farmText(locale,customJob||selectedCapability.mode==='manual'?'manual':'available')}</strong>
            <p class="muted">{customJob?farmText(locale,'custom'):farmJobGuidance(locale,selectedJob)}</p>
            {#if customJob||selectedCapability.mode==='manual'}<small>{farmText(locale,'noCapture')}</small>{/if}
          </div>
        {/if}
      {:else if field.options}
        <select id={fieldId} disabled={busy} required={field.required!==false} value={String(values[field.key]??'')}
          onchange={(event)=>{values[field.key]=event.currentTarget.value;change()}}>
          {#if field.required===false}<option value="">{t('Не выбрано')}</option>{:else}<option value="" disabled>{t('Выберите')}</option>{/if}
          {#each field.options as option}<option value={option.value}>{['reason','priority','category'].includes(field.key)?t(option.label):option.label}</option>{/each}
        </select>
      {:else if field.type==='textarea'}
        <textarea id={fieldId} disabled={busy} value={String(values[field.key]??'')} placeholder={t(field.placeholder??'')} required={field.required!==false}
          oninput={(event)=>{values[field.key]=event.currentTarget.value;change()}}></textarea>
      {:else}
        <input id={fieldId} type={field.type==='date'?'date':'text'} inputmode={field.type==='number'?'numeric':undefined}
          value={String(values[field.key]??'')} placeholder={t(isEntryAmount(field)?'Введите сумму':field.placeholder??'')}
          disabled={busy} required={!isEntryAmount(field)&&field.required!==false}
          aria-required={isEntryAmount(field)?true:undefined}
          aria-invalid={isEntryAmount(field)&&amountIssue!==null?true:undefined}
          aria-describedby={isEntryAmount(field)&&amountIssue!==null?'entry-amount-error':undefined}
          onblur={()=>{groupMoney(field);if(isEntryAmount(field))checkEntryAmount()}}
          oninput={(event)=>{values[field.key]=event.currentTarget.value;change();if(isEntryAmount(field)&&amountIssue!==null)checkEntryAmount()}} />
        {#if isEntryAmount(field)&&amountIssue!==null}<small class="entry-amount-error" id="entry-amount-error" role="alert">{amountErrorText(amountIssue)}</small>{/if}
      {/if}
    {/if}
  </div>
{/snippet}

<style>
  .entry-amount-error{color:var(--negative);font-size:.78rem;line-height:1.4;overflow-wrap:anywhere}
  .entry-result{display:grid;justify-items:center;gap:8px;padding:18px 6px;text-align:center}
  .entry-result strong{font-size:clamp(1.5rem,3vw,2.1rem);font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
</style>
