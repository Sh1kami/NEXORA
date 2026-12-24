<script lang="ts">
  import {onMount} from 'svelte';
  import {Minus,Plus,Package,Trash2,RefreshCw} from 'lucide-svelte';
  import {api,message,type Farm} from './api';
  import {farmText,resourcePresets} from './farm-mode';
  import {uiText} from './ui-text';
  import {tr,type Locale} from './i18n';
  type Counter={name:string;count:number};
  type Reply={session:string;eligible:boolean;editable:boolean;localOnly:boolean;items:Counter[]};
  let {session,locale,historical=false,onChanged}:{session:Farm;locale:Locale;historical?:boolean;onChanged:(session:string,hasItems:boolean)=>void}=$props();
  const uid=$props.id();
  const t=(key:Parameters<typeof farmText>[1])=>farmText(locale,key);
  const u=(key:string)=>uiText(locale,key);
  let reply=$state<Reply|null>(null);
  let name=$state('');
  let quantity=$state<number|undefined>(1);
  let busy=$state(false);
  let loading=$state(false);
  let error=$state('');
  let clearing=$state<string|null>(null);
  let generation=0;
  let editable=$derived(reply?.editable===true&&(session.state==='Running'||session.state==='Paused')&&!historical);
  let items=$derived.by(()=>{
    const records=reply?.items??[];
    if(!editable)return records;
    const values=new Map(records.map(item=>[item.name.trim().toLowerCase(),item]));
    for(const preset of resourcePresets(session.title)){
      const key=preset.trim().toLowerCase();
      if(!values.has(key))values.set(key,{name:preset,count:0});
    }
    return [...values.values()];
  });
  // Preset names are from the evidence-backed shared policy. Translate known
  // labels for display only; preserve exact persisted/custom names.
  const labels:Record<string,[string,string,string]>={
    'Руда':['Руда','Ore','Кен'],'Брёвна':['Колоди','Logs','Бөренелер'],'Бревна':['Колоди','Logs','Бөренелер'],
    'Шишки':['Шишки','Cones','Бүрлер'],'Древесина':['Деревина','Wood','Ағаш'],
    'Рыба':['Риба','Fish','Балық'],'Грибы':['Гриби','Mushrooms','Саңырауқұлақтар'],
    'Урожай':['Врожай','Harvest','Өнім'],'Мясо':['М’ясо','Meat','Ет'],'Шкуры':['Шкури','Hides','Терілер'],
    'Ингредиенты':['Інгредієнти','Ingredients','Ингредиенттер'],'Ресурсы':['Ресурси','Resources','Ресурстар'],'Находки':['Знахідки','Finds','Табылған заттар'],
    'Блюда':['Страви','Dishes','Тағамдар'],'Предметы':['Предмети','Items','Заттар'],
    'Материалы':['Матеріали','Materials','Материалдар']
  };
  function label(value:string){
    const presets=resourcePresets(session.title);
    const copy=presets.includes(value)?labels[value]:undefined;
    return copy&&locale!=='ru'?copy[locale==='uk'?0:locale==='en'?1:2]:presets.includes(value)?u(value):value;
  }
  function valid(data:Reply):boolean{
    return data?.session===session.id&&data.localOnly===true&&Array.isArray(data.items)&&data.items.every(item=>typeof item.name==='string'&&Number.isInteger(item.count)&&item.count>=0&&item.count<=1_000_000_000);
  }
  function accept(data:Reply){
    if(!valid(data))throw new Error(t('resourceUnavailable'));
    reply=data;onChanged(session.id,data.items.some(item=>item.count>0));
  }
  async function load(){
    if(loading||busy)return;
    const request=++generation;loading=true;error='';
    try{const result=await api.farmCapture<Reply>('resources',{session:session.id});if(request===generation)accept(result);}
    catch(cause){if(request===generation){reply=null;error=message(cause);}}
    finally{if(request===generation)loading=false;}
  }
  onMount(()=>{if(!historical)void load();return()=>{generation++;};});
  function toggle(event:Event){
    if((event.currentTarget as HTMLDetailsElement).open&&!reply&&!loading)void load();
  }
  async function update(item:string,delta:number|null){
    if(!editable||busy)return;
    const normalized=item.trim().replace(/\s+/g,' ');
    if(!normalized||[...normalized].length>64||!/[\p{L}\p{N}]/u.test(normalized)||!/^[-\p{L}\p{N} _.()]+$/u.test(normalized)){
      error=t('resourceNameInvalid');return;
    }
    if(delta!==null&&(!Number.isInteger(delta)||delta===0||Math.abs(delta)>1_000_000))return;
    const request=++generation;busy=true;error='';clearing=null;
    try{
      const data={session:session.id,name:normalized,requestId:crypto.randomUUID(),...(delta===null?{}:{delta})};
      const result=await api.farmCapture<Reply>(delta===null?'resource-clear':'resource-adjust',data);
      if(request===generation)accept(result);
    }catch(cause){
      // Never retry a mutation automatically. A failed response could have
      // followed a successful commit; require a fresh read before editing.
      if(request===generation){reply=null;error=message(cause);}
    }finally{if(request===generation)busy=false;}
  }
  async function addOrSubtract(event:SubmitEvent){
    event.preventDefault();
    const value=Number(quantity);
    if(!Number.isInteger(value)||value<1||value>1_000_000)return;
    const subtract=(event.submitter as HTMLButtonElement|null)?.value==='subtract';
    await update(name,subtract?-value:value);
    if(reply){name='';quantity=1;}
  }
</script>
{#snippet content()}
  <p class="muted resource-note">{t('resourceLocal')}</p>
  {#if error&&reply}<p class="notice error" role="alert">{error}</p>{/if}
  {#if loading}<p role="status" class="muted">{t('resourceLoading')}</p>
  {:else if !reply}
    {#if error}<p class="notice error" role="alert">{error}</p>{/if}
    <button type="button" class="secondary" disabled={busy} onclick={load}><RefreshCw size={14}/>{t('retry')}</button>
  {:else}
    <div class="resource-list">
      {#each items as item (item.name)}
        <div class="resource-row">
          <span class="resource-name" title={item.name}>{label(item.name)}</span>
          <strong class="resource-amount">{item.count.toLocaleString(locale)}</strong>
          {#if editable}
            <div class="resource-buttons">
              <button type="button" class="icon-button" aria-label={t('resourceSubtract')+' 1 · '+label(item.name)} disabled={busy||item.count===0} onclick={()=>update(item.name,-1)}><Minus size={15}/></button>
              <button type="button" class="icon-button" aria-label={t('resourceAdd')+' 1 · '+label(item.name)} disabled={busy||item.count>=1_000_000_000} onclick={()=>update(item.name,1)}><Plus size={15}/></button>
              {#if item.count>0}<button type="button" class="icon-button" aria-label={t('resourceClear')+' · '+label(item.name)} disabled={busy} onclick={()=>clearing=item.name}><Trash2 size={14}/></button>{/if}
            </div>
          {/if}
        </div>
        {#if clearing===item.name}
          <div class="resource-confirm"><p>{t('resourceClearAsk')}</p><div class="actions"><button type="button" class="secondary" onclick={()=>clearing=null}>{tr(locale,'cancel')}</button><button type="button" class="primary danger" disabled={busy} onclick={()=>update(item.name,null)}>{t('resourceClear')}</button></div></div>
        {/if}
      {:else}<p class="muted">{t('resourceNoData')}</p>{/each}
    </div>
    {#if editable}
      <form class="resource-form" onsubmit={addOrSubtract}>
        <label for={uid+'-resource-name'}>{t('resourceName')}</label>
        <input id={uid+'-resource-name'} list={uid+'-resource-list'} bind:value={name} maxlength="64" required disabled={busy} placeholder={t('resourceName')}/>
        <datalist id={uid+'-resource-list'}>{#each items as item}<option value={item.name}>{label(item.name)}</option>{/each}</datalist>
        <label for={uid+'-resource-quantity'}>{t('resourceQty')}</label>
        <input id={uid+'-resource-quantity'} type="number" min="1" max="1000000" step="1" bind:value={quantity} required disabled={busy}/>
        <div class="actions resource-form-actions">
          <button type="submit" value="add" class="primary" disabled={busy||!name.trim()}><Plus size={15}/>{t('resourceAdd')}</button>
          <button type="submit" value="subtract" class="secondary" disabled={busy||!name.trim()}><Minus size={15}/>{t('resourceSubtract')}</button>
        </div>
      </form>
    {:else}<small class="muted">{t('resourceReadonly')}</small>{/if}
  {/if}
{/snippet}
{#if historical}
  <details class="farm-resource-details" ontoggle={toggle}>
    <summary><Package size={16}/> {t('resources')}</summary>
    {@render content()}
  </details>
{:else}
  <section class="farm-resource-details" aria-label={t('resources')}>
    <h3><Package size={17}/> {t('resources')}</h3>
    {@render content()}
  </section>
{/if}
<style>
  .farm-resource-details{display:grid;gap:10px;border:1px solid var(--line);border-radius:14px;background:var(--field);padding:12px;margin:8px 0;min-width:0}
  .farm-resource-details h3,.farm-resource-details summary{display:flex;align-items:center;gap:7px;margin:0;font-weight:650;font-size:.92rem}
  .farm-resource-details summary{cursor:pointer}
  details.farm-resource-details:not([open]){display:block}
  details.farm-resource-details[open] summary{margin-bottom:10px}
  .resource-note{line-height:1.45;font-size:.8rem}
  .resource-list{display:grid;gap:3px}
  .resource-row{display:flex;align-items:center;gap:10px;min-width:0;padding:5px 0;border-bottom:1px solid var(--line)}
  .resource-name{flex:1;min-width:0;overflow-wrap:anywhere;font-size:.9rem}
  .resource-amount{font-variant-numeric:tabular-nums;white-space:nowrap}
  .resource-buttons{display:flex;gap:4px}
  .resource-buttons button{width:30px;height:30px;min-width:30px;min-height:30px;padding:0}
  .resource-confirm{padding:8px;border:1px solid var(--line);border-radius:10px;display:grid;gap:8px}
  .resource-form{display:grid;grid-template-columns:minmax(80px,1fr) minmax(95px,2fr);align-items:center;gap:6px 8px}
  .resource-form label{font-size:.8rem;color:var(--muted)}
  .resource-form-actions{grid-column:1/-1;justify-content:flex-end}
  @media(max-width:470px){.resource-form{grid-template-columns:1fr}.resource-form-actions{justify-content:flex-start}.resource-form-actions button{flex:1}.resource-row{gap:5px}.resource-buttons{gap:1px}}
</style>
