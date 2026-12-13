<script lang="ts">
  import { onMount } from 'svelte';
  import { CircleAlert, X } from 'lucide-svelte';
  import { api, money, message, type Workspace, type Payload, type Money } from './api';
  import type { Field, FormSpec } from './forms';
  let { spec, workspace, onClose, onSaved, onMulti }: {spec:FormSpec;workspace:Workspace;onClose:()=>void;onSaved:()=>Promise<void>;onMulti:()=>void}=$props();
  let dialog:HTMLDialogElement;

  let values=$state<Record<string,string|boolean>>({});
  let busy=$state(false);
  let error=$state('');
  let quoted=$state<{cost:Money;proceeds:Money;commission:Money;profit:Money;gross:Money}|null>(null);
  let impacts=$state<{name:string;before:Money;after:Money}[]|null>(null);
  const id=crypto.randomUUID();
  function initial(field:Field) {return spec.values?.[field.key] ?? field.value ?? (field.type==='check'?false:'')}
  onMount(()=> {
    values=Object.fromEntries([...spec.fields,...(spec.extra??[])].map(field=>[field.key,initial(field)]));
    dialog.showModal();
    queueMicrotask(()=>dialog.querySelector<HTMLElement>("input:not([type=checkbox]),select,textarea")?.focus());
  });
  function change() {quoted=null;impacts=null;error=''}
  async function submit(event:SubmitEvent) {
    event.preventDefault();busy=true;error='';
    try {
      const payload:Payload={requestId:id,...spec.values,...values};
      if(spec.name==='reconcile') {
        payload.expected=workspace.accounts.find(account=>account.id===values.account)?.balance;
      }
      if(spec.name==='stock-sell') {
        if (!quoted) {quoted=await api.action('stock-quote',payload);return;}
        payload.quotedCost=quoted.cost;
      }
      if(spec.name==='trade-edit' && !impacts) {impacts=await api.action('trade-impact',payload);return;}
      await api.action(spec.name,payload);
      onClose();
      await onSaved();
    } catch(cause){error=message(cause)}
    finally{busy=false}
  }
</script>

<dialog bind:this={dialog} class="dialog glass" onclose={onClose} oncancel={(event)=>{if(busy) event.preventDefault()}}>
  <form onsubmit={submit}>
    <header class="dialog-header"><div><h2>{spec.title}</h2>{#if spec.description}<p>{spec.description}</p>{/if}</div>
      <button type="button" class="icon-button" aria-label="Закрыть" disabled={busy} onclick={onClose}><X size={20}/></button>
    </header>
    <div class="form-grid">
      {#each spec.fields as field,index (field.key)}
        {@render renderField(field,index===0)}
      {/each}
    </div>
    {#if spec.extra?.length}
      <details class="disclosure"><summary>Дополнительные параметры</summary><div class="form-grid">
        {#each spec.extra as field (field.key)}{@render renderField(field,false)}{/each}
      </div></details>
    {/if}
    {#if quoted}<section class="quote">
      <div>Себестоимость <strong>{money(quoted.cost)}</strong></div>
      <div>Комиссия <strong>{money(quoted.commission)}</strong></div>
      <div>Зачисление <strong>{money(quoted.proceeds)}</strong></div>
      <div>Чистая прибыль <strong class={Number(quoted.profit)<0?'negative':'positive'}>{money(quoted.profit)}</strong></div>
    </section>{/if}
    {#if impacts}<section class="quote">
      {#each impacts as impact}<div>{impact.name}<strong>{money(impact.before)} → {money(impact.after)}</strong></div>{/each}
      {#if impacts.length===0}<div>Остатки на счетах сохранятся.</div>{/if}
    </section>{/if}
    {#if error}<p class="notice error" role="alert"><CircleAlert size={17}/>{error}</p>{/if}
    {#if spec.name==='reconcile'}<button type="button" class="text-button" onclick={onMulti}>Сверить несколько счетов</button>{/if}
    <footer class="dialog-actions">
      <button type="button" class="secondary" onclick={onClose} disabled={busy}>Отмена</button>
      <button type="submit" class:danger={spec.danger} class="primary" disabled={busy}>
        {busy?'Сохраняем…':spec.name==='stock-sell'&&!quoted?'Проверить расчёт':spec.name==='trade-edit'&&!impacts?'Проверить остатки':spec.submit??'Сохранить'}
      </button>
    </footer>
  </form>
</dialog>

{#snippet renderField(field:Field,focus:boolean)}
  {@const fieldId='form-'+field.key}
  <div class:full-span={!field.half} class="form-field">
    {#if field.type==='check'}
      <label class="check"><input type="checkbox" checked={Boolean(values[field.key])} onchange={(event)=>{values[field.key]=event.currentTarget.checked;change()}}/>{field.label}</label>
    {:else}
      <label for={fieldId}>{field.label}</label>
      {#if field.options}
        <select id={fieldId} required={field.required!==false} value={String(values[field.key]??'')}
          onchange={(event)=>{values[field.key]=event.currentTarget.value;change()}}>
          {#if field.required===false}<option value="">Не выбрано</option>{:else}<option value="" disabled>Выберите</option>{/if}
          {#each field.options as option}<option value={option.value}>{option.label}</option>{/each}
        </select>
      {:else if field.type==='textarea'}
        <textarea id={fieldId} value={String(values[field.key]??'')} placeholder={field.placeholder??''} required={field.required!==false}
          oninput={(event)=>{values[field.key]=event.currentTarget.value;change()}}></textarea>
      {:else}
        <input id={fieldId} type={field.type==='date'?'date':'text'} inputmode={field.type==='number'?'numeric':undefined}
          value={String(values[field.key]??'')} placeholder={field.placeholder??''} required={field.required!==false}
          oninput={(event)=>{values[field.key]=event.currentTarget.value;change()}} />
      {/if}
    {/if}
  </div>
{/snippet}
