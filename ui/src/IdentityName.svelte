<script lang="ts">
  import { Crown, Gem, Heart } from 'lucide-svelte';
  import { knownSupportRank, type PlayerCosmetics } from './identity-cosmetics';
  import type { Locale } from './i18n';
  let {nickname,cosmetics,locale,prefix='',compact=false}:{
    nickname:string;cosmetics?:PlayerCosmetics|null;locale:Locale;prefix?:string;compact?:boolean
  }=$props();
  let supporter=$derived(knownSupportRank(cosmetics?.supporter));
  let owner=$derived(cosmetics?.owner===true);
  const labels={
    ru:{owner:'Владелец',supporter:'Поддержка',silver:'Серебро',gold:'Золото',diamond:'Алмаз',legendary:'Легенда'},
    uk:{owner:'Власник',supporter:'Підтримка',silver:'Срібло',gold:'Золото',diamond:'Діамант',legendary:'Легенда'},
    en:{owner:'Owner',supporter:'Supporter',silver:'Silver',gold:'Gold',diamond:'Diamond',legendary:'Legendary'},
    kk:{owner:'Иесі',supporter:'Қолдау',silver:'Күміс',gold:'Алтын',diamond:'Гауһар',legendary:'Аңыз'},
  } as const;
  let words=$derived(labels[locale]??labels.en);
</script>

<span class="identity" class:compact data-rank={supporter??'none'} class:owner>
  <span class="identity-text" title={nickname}>{prefix}{nickname}</span>
  {#if owner}
    <span class="identity-badge owner-badge" title={words.owner}><Crown size={12} aria-hidden="true"/><span class="badge-label">{words.owner}</span></span>
  {/if}
  {#if supporter}
    <span class="identity-badge supporter-badge" title={words[supporter]}>
      {#if supporter==='diamond'||supporter==='legendary'}<Gem size={12} aria-hidden="true"/>{:else}<Heart size={12} aria-hidden="true"/>{/if}
      <span class="badge-label">{words[supporter]}</span>
    </span>
  {/if}
</span>

<style>
  .identity{--rank-color:#80dccc;display:inline-flex;align-items:center;flex-wrap:wrap;gap:.32rem;min-width:0;max-width:100%;vertical-align:middle;line-height:1.28}
  .identity[data-rank="supporter"]{--rank-color:#80dccc}
  .identity[data-rank="silver"]{--rank-color:#cbd9eb}
  .identity[data-rank="gold"]{--rank-color:#f2ca82}
  .identity[data-rank="diamond"]{--rank-color:#9dd8ff}
  .identity[data-rank="legendary"]{--rank-color:#ccafff}
  .identity-text{min-width:0;max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:0 1 auto}
  .identity:not([data-rank="none"]) .identity-text{color:var(--rank-color);text-shadow:0 0 12px color-mix(in srgb,var(--rank-color) 20%,transparent)}
  .identity.owner .identity-text{color:#f0db9e;text-shadow:0 0 12px #efd89b33}
  .identity-badge{--badge-color:var(--rank-color);display:inline-flex;align-items:center;gap:4px;flex:none;white-space:nowrap;font-size:.65rem;font-weight:650;letter-spacing:.015em;line-height:1.25;padding:.23rem .38rem;color:var(--badge-color);border:1px solid color-mix(in srgb,var(--badge-color) 30%,transparent);border-radius:7px;background:color-mix(in srgb,var(--badge-color) 9%,transparent)}
  .owner-badge{--badge-color:#f0db9e}
  .compact{flex-wrap:nowrap;gap:.25rem}
  .compact .identity-badge{padding:.2rem;border-radius:6px}
  .compact .badge-label{position:absolute;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;border:0}
  @media (max-width:440px){.identity-badge{padding:.18rem .28rem;font-size:.62rem}}
  @media (forced-colors:active){.identity-badge,.identity-text{color:CanvasText!important;text-shadow:none!important}.identity-badge{border-color:CanvasText}}
</style>
