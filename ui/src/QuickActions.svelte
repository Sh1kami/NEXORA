<script lang="ts">
  import { ArrowDownLeft, ArrowUpRight, PackagePlus, Tag } from 'lucide-svelte';
  import type { Workspace } from './api';
  import { entry, stock, type FormSpec } from './forms';

  let { w, open, simple = false }: { w: Workspace; open: (form: FormSpec) => void; simple?: boolean } = $props();
</script>

<div class="quick-row" class:quick-simple={simple} role="group" aria-label="Быстрые действия">
  <button class={simple ? 'glass' : 'primary'} onclick={() => open(entry(w, 'income'))}><ArrowDownLeft size={17}/> Доход</button>
  <button class={simple ? 'glass' : 'secondary'} onclick={() => open(entry(w, 'expense'))}><ArrowUpRight size={17}/> Расход</button>
  <button class={simple ? 'glass' : 'secondary'} onclick={() => open(stock(w, false))}><PackagePlus size={17}/> Покупка</button>
  <button class={simple ? 'glass' : 'secondary'} onclick={() => open(stock(w, true))}><Tag size={17}/> Продажа</button>
</div>
