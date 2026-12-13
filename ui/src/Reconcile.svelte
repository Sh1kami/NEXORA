<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, X } from 'lucide-svelte';
  import { api, amount, money, message, type Workspace } from './api';
  let { w,close,saved }: {w:Workspace;close:()=>void;saved:()=>Promise<void>}=$props();
  let dialog:HTMLDialogElement;
  type Allocation={reason:string;account:string;target:string;amount:string};
  let balances=$state<Record<string,string>>({});
  let rows=$state<Allocation[]>([]);
  let error=$state('');
  let busy=$state(false);
  let threshold=$state(200);
  let filled=$derived(w.accounts.filter(account=>/^-?\d+$/.test(balances[account.id]?.trim()??'')));
  let differences=$derived(filled.map(account=>({id:account.id,amount:amount(balances[account.id])-amount(account.balance)})));
  let needs=$derived(differences.some(value=>value.amount>BigInt(threshold)||value.amount< -BigInt(threshold)));
  onMount(()=>{dialog.showModal();void api.preferences().then(prefs=>{threshold=Number(prefs.reconciliation_threshold??200)}).catch(()=>{})});
  function suggest(){
    const left=differences.filter(v=>v.amount<0n).map(v=>({...v}));
    const right=differences.filter(v=>v.amount>0n).map(v=>({...v}));
    const next:Allocation[]=[];
    for(const debit of left){
      for(const credit of right){
        const transfer=-debit.amount<credit.amount?-debit.amount:credit.amount;
        if(transfer<=0n)continue;
        next.push({reason:'transfer',account:debit.id,target:credit.id,amount:String(transfer)});
        debit.amount+=transfer;credit.amount-=transfer;
      }
    }
    for(const value of [...left,...right])if(value.amount!==0n)next.push({reason:'adjustment',account:value.id,target:'',amount:String(value.amount)});
    rows=next;
  }
  async function submit(event:SubmitEvent){
    event.preventDefault();busy=true;error='';
    try{
      await api.action('reconcile-multiple',{reports:filled.map(account=>({account:account.id,expected:account.balance,actual:balances[account.id]})),allocations:rows});
      close();await saved();
    }catch(cause){error=message(cause)}finally{busy=false}
  }
</script>
<dialog class="dialog glass" bind:this={dialog} onclose={close}>
  <form onsubmit={submit}>
    <header class="dialog-header"><div><h2>Сверка нескольких счетов</h2><p>Оставьте пустыми счета, которые сейчас не сверяете.</p></div><button class="icon-button" type="button" aria-label="Закрыть" onclick={close}><X size={20}/></button></header>
    {#each w.accounts as account (account.id)}
      <label class="form-field row-detail"><span>{account.name} · {money(account.balance)}</span><input aria-label={'Фактический баланс '+account.name} inputmode="numeric" placeholder="Фактический баланс, $" bind:value={balances[account.id]}/></label>
    {/each}
    {#if needs||rows.length}
      <p class="muted">Распределите расхождения по операциям. Для корректировки отрицательная сумма означает списание.</p>
      <button type="button" class="text-button" onclick={suggest}>Предложить переводы</button>
      {#each rows as row,index}
        <div class="form-grid row-detail">
          <label class="form-field">Причина<select bind:value={row.reason}><option value="adjustment">Корректировка</option><option value="unrecorded">Доход или расход</option><option value="transfer">Перевод</option></select></label>
          <label class="form-field">Счёт<select bind:value={row.account}>{#each filled as account}<option value={account.id}>{account.name}</option>{/each}</select></label>
          {#if row.reason==='transfer'}<label class="form-field">Счёт зачисления<select bind:value={row.target} required><option value="">Выберите</option>{#each filled as account}<option value={account.id}>{account.name}</option>{/each}</select></label>{/if}
          <label class="form-field">Сумма<input inputmode="numeric" bind:value={row.amount} required/></label>
          <button type="button" class="text-button" onclick={()=>rows.splice(index,1)}>Убрать строку</button>
        </div>
      {/each}
      <button type="button" class="secondary" onclick={()=>rows.push({reason:'adjustment',account:filled[0]?.id??'',target:'',amount:''})}><Plus size={16}/> Правило сверки</button>
    {/if}
    {#if error}<p class="notice error" role="alert">{error}</p>{/if}
    <footer class="dialog-actions"><button type="button" class="secondary" onclick={close}>Отмена</button><button class="primary" disabled={busy||!filled.length}>Подтвердить</button></footer>
  </form>
</dialog>
