<script lang="ts">
  import { ArrowDownLeft, ArrowUpRight, PackagePlus, Tag } from 'lucide-svelte';
  import type { Workspace } from './api';
  import { entry, stock, type FormSpec } from './forms';
  import { tr, type Locale } from './i18n';

  const uid=$props.id();
  let { w, open, simple = false, locale='ru' }: { w: Workspace; open: (form: FormSpec) => void; simple?: boolean; locale?: Locale } = $props();
</script>

<div class="quick-row" class:quick-simple={simple} role="group" aria-label={tr(locale,'quickActions')}>
  <button class={simple ? 'glass simple-income' : 'primary'} aria-label={tr(locale,'credit')} aria-describedby={simple?uid+'-income-hint':undefined} onclick={() => open(entry(w, 'income'))}><ArrowDownLeft size={17}/> {#if simple}<span class="quick-copy"><strong>{tr(locale,'credit')}</strong><small id={uid+'-income-hint'}>{tr(locale,'simpleIncomeHint')}</small></span>{:else}{tr(locale,'credit')}{/if}</button>
  <button class={simple ? 'glass simple-expense' : 'secondary'} aria-label={tr(locale,'debit')} aria-describedby={simple?uid+'-expense-hint':undefined} onclick={() => open(entry(w, 'expense'))}><ArrowUpRight size={17}/> {#if simple}<span class="quick-copy"><strong>{tr(locale,'debit')}</strong><small id={uid+'-expense-hint'}>{tr(locale,'simpleExpenseHint')}</small></span>{:else}{tr(locale,'debit')}{/if}</button>
  <button class={simple ? 'glass' : 'secondary'} aria-label={tr(locale,'buy')} aria-describedby={simple?uid+'-buy-hint':undefined} onclick={() => open(stock(w, false))}><PackagePlus size={17}/> {#if simple}<span class="quick-copy"><strong>{tr(locale,'buy')}</strong><small id={uid+'-buy-hint'}>{tr(locale,'simpleBuyHint')}</small></span>{:else}{tr(locale,'buy')}{/if}</button>
  <button class={simple ? 'glass' : 'secondary'} aria-label={tr(locale,'sell')} aria-describedby={simple?uid+'-sell-hint':undefined} onclick={() => open(stock(w, true))}><Tag size={17}/> {#if simple}<span class="quick-copy"><strong>{tr(locale,'sell')}</strong><small id={uid+'-sell-hint'}>{tr(locale,'simpleSellHint')}</small></span>{:else}{tr(locale,'sell')}{/if}</button>
</div>
