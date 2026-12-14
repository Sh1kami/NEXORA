<script lang="ts">
  import { ArrowDownLeft, ArrowUpRight, PackagePlus, Tag } from 'lucide-svelte';
  import type { Workspace } from './api';
  import { entry, stock, type FormSpec } from './forms';
  import { tr, type Locale } from './i18n';

  let { w, open, simple = false, locale='ru' }: { w: Workspace; open: (form: FormSpec) => void; simple?: boolean; locale?: Locale } = $props();
</script>

<div class="quick-row" class:quick-simple={simple} role="group" aria-label={tr(locale,'quickActions')}>
  <button class={simple ? 'glass' : 'primary'} onclick={() => open(entry(w, 'income'))}><ArrowDownLeft size={17}/> {tr(locale,'credit')}</button>
  <button class={simple ? 'glass' : 'secondary'} onclick={() => open(entry(w, 'expense'))}><ArrowUpRight size={17}/> {tr(locale,'debit')}</button>
  <button class={simple ? 'glass' : 'secondary'} onclick={() => open(stock(w, false))}><PackagePlus size={17}/> {tr(locale,'buy')}</button>
  <button class={simple ? 'glass' : 'secondary'} onclick={() => open(stock(w, true))}><Tag size={17}/> {tr(locale,'sell')}</button>
</div>
