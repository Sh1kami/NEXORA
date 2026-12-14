<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowDownToLine, History, ShieldCheck } from 'lucide-svelte';
  import { api, message } from './api';
  import { update, messages, type UpdateResult } from './update';
  const controls=[
    ['updates_start','Проверять при запуске',true],['updates_background','Проверять каждые 6 часов',true],
    ['updates_notifications','Показывать уведомления',true],['updates_quiet_game','Не беспокоить во время GTA',true],
    ['updates_preview','Получать предварительные версии',false],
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
  let statusText=$derived(result?.status==='up_to_date'?((result.channel?result.channel==='preview':prefs.updates_preview==='1')
    ?'Установлена актуальная версия предварительного канала.'
    :'Установлена актуальная версия стабильного канала.'):messages[result?.status??'']??messages.error);
  const timestamp=(seconds:number)=>new Intl.DateTimeFormat('ru',{dateStyle:'medium',timeStyle:'short'}).format(seconds*1000);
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
  <h2><ArrowDownToLine size={19}/> Обновления {version}</h2>
  <p class="muted">{prefs.updates_preview==='1'?'Предварительный канал':'Стабильный канал'}{result?.checked_at?' · '+timestamp(result.checked_at):''}</p>
  {#each controls as [key,label,initial]}
    <label class="switch-row"><span>{label}</span><input type="checkbox" role="switch"
      checked={prefs[key]==null?initial:prefs[key]==='1'} onchange={(event)=>void set(key,event.currentTarget.checked)}/></label>
  {/each}
  <div class="actions">
    <button class="secondary" disabled={busy} onclick={()=>run('check')}>Проверить обновления</button>
    {#if result?.status==='update_available'}<button class="primary" onclick={()=>run('install')}>Обновить до {result.latest_version}</button>{/if}
    <button class="secondary" disabled={busy} onclick={()=>run('repair')}><ShieldCheck size={17}/> Восстановить файлы</button>
  </div>
  <div aria-live="polite" aria-atomic="true">
    {#if checking}<p role="status">Проверяем обновления…</p>
    {:else if result}<p role="status">{statusText}{result.status==='update_available'&&result.latest_version?' '+result.latest_version:''}
      {#if result.message&&result.message!==messages[result.status]}<br/><small>{result.message}</small>{/if}
      {result.download_size?' · '+(result.download_size/1048576).toFixed(1)+' МБ':''}</p>{/if}
  </div>
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
  {#if result?.release_notes}<details class="disclosure"><summary>Что нового</summary><p class="update-notes">{result.release_notes}</p></details>{/if}
  <details class="disclosure"><summary><History size={16}/> История обновлений</summary>
    {#each history as item}<p>{timestamp(item.at)} · {item.from??''}{item.to?' → '+item.to:''} · {({updated:'Обновлено',repaired:'Восстановлено',rollback:'Выполнен откат'} as Record<string,string>)[item.result]??item.result}</p>
    {:else}<p class="muted">История пока пуста.</p>{/each}
  </details>
</section>
