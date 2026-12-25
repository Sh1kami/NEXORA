<script lang="ts">
  import { ArrowDownLeft, ArrowUpRight, PackagePlus, Tag } from 'lucide-svelte';
  import type { Workspace } from './api';
  import { entry, stock, type FormSpec } from './forms';
  import { tr, type Locale } from './i18n';
  import {friendly,type FriendlyAction} from './friendly-actions';

  const uid=$props.id();
  let { w, open, simple = false, locale='ru' }: { w: Workspace; open: (form: FormSpec) => void; simple?: boolean; locale?: Locale } = $props();
  const f=(key:FriendlyAction)=>friendly(locale,key);
  let hasStock=$derived(w.stock.some(product=>product.units>0));
</script>

<div class="quick-row" class:quick-simple={simple} role="group" aria-label={tr(locale,'quickActions')}>
  <button class={simple ? 'glass simple-income' : 'primary'} aria-label={f('recordIncome')} title={f('incomeHint')}
    aria-describedby={simple?uid+'-income-hint':undefined} onclick={() => open(entry(w, 'income'))}>
    <ArrowDownLeft size={17} aria-hidden="true"/>
    {#if simple}<span class="quick-copy"><strong>{f('recordIncome')}</strong><small id={uid+'-income-hint'}>{f('incomeHint')}</small></span>{:else}{f('recordIncome')}{/if}
  </button>
  <button class={simple ? 'glass simple-expense' : 'secondary'} aria-label={f('recordExpense')} title={f('expenseHint')}
    aria-describedby={simple?uid+'-expense-hint':undefined} onclick={() => open(entry(w, 'expense'))}>
    <ArrowUpRight size={17} aria-hidden="true"/>
    {#if simple}<span class="quick-copy"><strong>{f('recordExpense')}</strong><small id={uid+'-expense-hint'}>{f('expenseHint')}</small></span>{:else}{f('recordExpense')}{/if}
  </button>
  <button class={simple ? 'glass' : 'secondary'} aria-label={f('recordPurchase')} title={f('purchaseHint')}
    aria-describedby={simple?uid+'-buy-hint':undefined} onclick={() => open(stock(w, false))}>
    <PackagePlus size={17} aria-hidden="true"/>
    {#if simple}<span class="quick-copy"><strong>{f('recordPurchase')}</strong><small id={uid+'-buy-hint'}>{f('purchaseHint')}</small></span>{:else}{f('recordPurchase')}{/if}
  </button>
  <button class={simple ? 'glass' : 'secondary'} aria-label={f('recordSale')} title={f(hasStock?'saleHint':'noStock')}
    aria-describedby={simple||!hasStock?uid+'-sell-hint':undefined} disabled={!hasStock} onclick={() => open(stock(w, true))}>
    <Tag size={17} aria-hidden="true"/>
    {#if simple}
      <span class="quick-copy"><strong>{f('recordSale')}</strong><small id={uid+'-sell-hint'}>{f(hasStock?'saleHint':'noStock')}</small></span>
    {:else if !hasStock}
      <span class="quick-unavailable"><span>{f('recordSale')}</span><small id={uid+'-sell-hint'}>{f('emptyStockShort')}</small></span>
    {:else}{f('recordSale')}{/if}
  </button>
</div>

<style>
  .quick-unavailable{display:grid;gap:2px;min-width:0;line-height:1.2}
  .quick-unavailable small{font-size:.72rem;color:var(--muted)}
</style>
