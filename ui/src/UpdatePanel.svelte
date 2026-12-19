<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowDownToLine, History, ShieldCheck } from 'lucide-svelte';
  import { api, message } from './api';
  import { update, messages, type UpdateResult } from './update';
  import { tr, type Locale } from './i18n';
  import { uiText } from './ui-text';
  let {locale}: {locale:Locale}=$props();
  const t=(label:string)=>tr(locale,label);
  const ui=(text:string)=>uiText(locale,text);
  const controls=[
    ['updates_start','updatesStartup',true],['updates_background','updatesPeriodic',true],
    ['updates_notifications','updatesNotify',true],['updates_quiet_game','updatesGameQuiet',true],
    ['updates_preview','updatesPreviews',false],
  ] as const;
  type HistoryRow={at:number;result:string;from?:string;to?:string;notes?:string};
  let result=$state<UpdateResult>();
  let prefs=$state<Record<string,string|boolean|null>>({});
  let history=$state<HistoryRow[]>([]);
  let version=$state('');
  let busy=$state(false);
  let checking=$state(false);
  let error=$state('');
  let manuallyChecked=false;
  let statusText=$derived(result?.status==='up_to_date'?t((result.channel?result.channel==='preview':prefs.updates_preview==='1')
    ?'previewCurrent':'stableCurrent'):result?.status==='update_available'?t('updateReady')
    :ui(messages[result?.status??'']??messages.error));
  const timestamp=(seconds:number)=>new Intl.DateTimeFormat(locale,{dateStyle:'medium',timeStyle:'short'}).format(seconds*1000);
  onMount(()=>{
    void api.preferences().then(value=>prefs=value).catch(()=>{});
    void update('status').then(value=>{
      const status=value as UpdateResult&{history:HistoryRow[];last_check?:UpdateResult};
      version=status.current_version??'';history=status.history??[];
      if(!manuallyChecked)result=status.last_check;
    }).catch(cause=>error=message(cause));
  });
  async function run(name:string){
    if(busy)return;busy=true;error='';
    checking=name==='check';
    if(checking){manuallyChecked=true;result=undefined;}
    try{
      const value=await update(name);
      if(checking)result=value?.status?value:{status:'error',message:'Обновлятор не сообщил результат проверки.'};
    }catch(cause){
      if(checking)result={status:'error',message:message(cause)};
      else error=message(cause);
    }finally{checking=false;busy=false;}
  }
  async function set(key:string,enabled:boolean){
    try{await api.action('preference',{key,value:enabled?'1':'0'});prefs={...prefs,[key]:enabled?'1':'0'};
      if(key==='updates_preview'){manuallyChecked=true;result=undefined;}}
    catch(cause){error=message(cause);}
  }
</script>
<section class="glass card settings-card">
  <h2><ArrowDownToLine size={19}/> {t('updatesTitle')} {version}</h2>
  <p class="muted">{t(prefs.updates_preview==='1'?'channelPreview':'channelStable')}{result?.checked_at?' · '+timestamp(result.checked_at):''}</p>
  {#each controls as [key,label,initial]}
    <label class="switch-row"><span>{t(label)}</span><input type="checkbox" role="switch"
      checked={prefs[key]==null?initial:prefs[key]==='1'} onchange={(event)=>void set(key,event.currentTarget.checked)}/></label>
  {/each}
  <div class="actions">
    <button class="secondary" disabled={busy} onclick={()=>run('check')}>{t('checkUpdate')}</button>
    {#if result?.status==='update_available'}<button class="primary" onclick={()=>run('install')}>{t('updateTo')} {result.latest_version}</button>{/if}
    <button class="secondary" disabled={busy} onclick={()=>run('repair')}><ShieldCheck size={17}/> {t('repairFiles')}</button>
  </div>
  <div aria-live="polite" aria-atomic="true">
    {#if checking}<p role="status">{t('checkingUpdates')}</p>
    {:else if result}<p role="status">{statusText}{result.status==='update_available'&&result.latest_version?' '+result.latest_version:''}
      {#if result.message&&result.message!==messages[result.status]}<br/><small>{result.message}</small>{/if}
      {result.download_size?' · '+(result.download_size/1048576).toFixed(1)+(" "+ui("МБ")):''}</p>{/if}
  </div>
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
  {#if result?.release_notes}<details class="disclosure"><summary>{t('whatsNew')}</summary><p class="update-notes">{result.release_notes}</p></details>{/if}
  <details class="disclosure"><summary><History size={16}/> {t('updateHistory')}</summary>
    {#each history as item}<p>{timestamp(item.at)} · {item.from??''}{item.to?' → '+item.to:''} · {({updated:ui("Обновлено"),repaired:ui("Восстановлено"),rollback:ui("Выполнен откат")} as Record<string,string>)[item.result]??item.result}</p>
    {:else}<p class="muted">{t('updateHistoryEmpty')}</p>{/each}
  </details>
</section>
