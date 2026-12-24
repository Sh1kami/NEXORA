<script lang="ts">
  import { Crown, Gem, Heart } from 'lucide-svelte';
  import { knownSupportRank, publicIdentityStyle, parseIdentityStyle, defaultIdentityStyle, type PlayerCosmetics, type IdentityStyle } from './identity-cosmetics';
  import type { Locale } from './i18n';
  let {nickname,cosmetics,locale,prefix='',compact=false,previewStyle}:{
    nickname:string;cosmetics?:PlayerCosmetics|null;locale:Locale;prefix?:string;compact?:boolean;
    /** Local editor preview only. Public callers must use verified cosmetics. */
    previewStyle?:IdentityStyle|null
  }=$props();
  let supporter=$derived(knownSupportRank(cosmetics?.supporter));
  let owner=$derived(cosmetics?.owner===true);
  let style=$derived((previewStyle!==undefined?parseIdentityStyle(previewStyle):publicIdentityStyle(cosmetics))??defaultIdentityStyle());
  const labels={
    ru:{owner:'Владелец',supporter:'Поддержка',silver:'Серебро',gold:'Золото',diamond:'Алмаз',legendary:'Легенда'},
    uk:{owner:'Власник',supporter:'Підтримка',silver:'Срібло',gold:'Золото',diamond:'Діамант',legendary:'Легенда'},
    en:{owner:'Owner',supporter:'Supporter',silver:'Silver',gold:'Gold',diamond:'Diamond',legendary:'Legendary'},
    kk:{owner:'Иесі',supporter:'Қолдау',silver:'Күміс',gold:'Алтын',diamond:'Гауһар',legendary:'Аңыз'},
  } as const;
  let words=$derived(labels[locale]??labels.en);
</script>

<span class="identity" class:compact data-rank={supporter??'none'} class:owner
  data-gradient={style.gradient} data-glow={style.glow} data-shimmer={style.shimmer} data-font={style.font}>
  {#if prefix}<span class="identity-prefix">{prefix}</span>{/if}
  <span class="identity-text" title={nickname}>{nickname}</span>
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
  .identity{--rank-color:#80dccc;--identity-color:inherit;--identity-light:#f1f2f6;--identity-gradient:linear-gradient(110deg,#f1f2f6,#fff,#f1f2f6);display:inline-flex;align-items:center;flex-wrap:wrap;gap:.32rem;min-width:0;max-width:100%;vertical-align:middle;line-height:1.28}
  .identity[data-rank="supporter"]{--rank-color:#80dccc}
  .identity[data-rank="silver"]{--rank-color:#cbd9eb}
  .identity[data-rank="gold"]{--rank-color:#f2ca82}
  .identity[data-rank="diamond"]{--rank-color:#9dd8ff}
  .identity[data-rank="legendary"]{--rank-color:#ccafff}
  .identity-prefix{flex:none;color:var(--muted);font-variant-numeric:tabular-nums}
  .identity-text{color:var(--identity-color);min-width:0;max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:0 1 auto}
  .identity:not([data-rank="none"]){--identity-color:var(--rank-color);--identity-light:var(--rank-color)}
  .identity.owner{--identity-color:#f0db9e;--identity-light:#f0db9e}
  .identity[data-gradient="aurora"]{--identity-color:#c4f5ee;--identity-light:#b9f6d6;--identity-gradient:linear-gradient(112deg,#b9f6d6,#a8e8ff,#dcc4ff,#ffcfe6,#b9f6d6)}
  .identity[data-gradient="violet"]{--identity-color:#e1ceff;--identity-light:#d7bfff;--identity-gradient:linear-gradient(112deg,#e6d4ff,#bfb8ff,#ffcafa,#e6d4ff)}
  .identity[data-gradient="ember"]{--identity-color:#ffdbbf;--identity-light:#ffd3af;--identity-gradient:linear-gradient(112deg,#ffe1a8,#ffc1af,#ffcee7,#ffe1a8)}
  .identity[data-gradient="ocean"]{--identity-color:#b8e8ff;--identity-light:#aadfff;--identity-gradient:linear-gradient(112deg,#c5f3ff,#9bcfff,#d4f2ff,#c5f3ff)}
  .identity[data-gradient="mint"]{--identity-color:#cff6d2;--identity-light:#b8f4d3;--identity-gradient:linear-gradient(112deg,#b8f4d3,#e0fcae,#aee8df,#b8f4d3)}
  .identity[data-font="inter"] .identity-text{font-family:Inter,Noto,Symbols,sans-serif;font-weight:700}
  .identity[data-font="noto"] .identity-text{font-family:Noto,Inter,Symbols,sans-serif;font-weight:600;letter-spacing:.01em}
  .identity[data-font="display"] .identity-text{font-family:Inter,Noto,Symbols,sans-serif;font-weight:850;letter-spacing:.035em}
  @supports ((background-clip:text) or (-webkit-background-clip:text)){
    .identity:not([data-gradient="none"]) .identity-text{background-image:var(--identity-gradient);background-clip:text;-webkit-background-clip:text;-webkit-text-fill-color:transparent}
  }
  :global(:root[data-fx="on"]:not([data-effects="minimal"]):not([data-glass-idle="1"]):not([data-glass-adaptive="1"][data-glass-game="1"])) .identity[data-glow="soft"] .identity-text{text-shadow:0 0 .36em color-mix(in srgb,var(--identity-light) 32%,transparent)}
  :global(:root[data-fx="on"]:not([data-effects="minimal"]):not([data-glass-idle="1"]):not([data-glass-adaptive="1"][data-glass-game="1"])) .identity[data-glow="bright"] .identity-text{text-shadow:0 0 .23em color-mix(in srgb,var(--identity-light) 48%,transparent),0 0 .72em color-mix(in srgb,var(--identity-light) 28%,transparent)}
  @media (prefers-reduced-motion:no-preference){
    @supports ((background-clip:text) or (-webkit-background-clip:text)){
      :global(:root[data-fx="on"]:not([data-effects="minimal"]):not(.reduce-motion):not([data-glass-idle="1"]):not([data-glass-adaptive="1"][data-glass-game="1"])) .identity[data-shimmer="subtle"] .identity-text{background-image:var(--identity-gradient);background-size:220% 100%;background-clip:text;-webkit-background-clip:text;-webkit-text-fill-color:transparent;animation:identity-shimmer 5.8s ease-in-out infinite alternate}
      :global(:root[data-fx="on"]:not([data-effects="minimal"]):not(.reduce-motion):not([data-glass-idle="1"]):not([data-glass-adaptive="1"][data-glass-game="1"])) .identity[data-gradient="none"][data-shimmer="subtle"] .identity-text{background-image:linear-gradient(112deg,var(--identity-light) 14%,#fff 36%,var(--identity-light) 58%)}
    }
  }
  @keyframes identity-shimmer{from{background-position:0% 50%}to{background-position:100% 50%}}
  .identity-badge{--badge-color:var(--rank-color);display:inline-flex;align-items:center;gap:4px;flex:none;white-space:nowrap;font-size:.65rem;font-weight:650;letter-spacing:.015em;line-height:1.25;padding:.23rem .38rem;color:var(--badge-color);border:1px solid color-mix(in srgb,var(--badge-color) 30%,transparent);border-radius:7px;background:color-mix(in srgb,var(--badge-color) 9%,transparent)}
  .owner-badge{--badge-color:#f0db9e}
  .compact{flex-wrap:nowrap;gap:.25rem}
  .compact .identity-badge{padding:.2rem;border-radius:6px}
  .compact .badge-label{position:absolute;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;border:0}
  @media (max-width:440px){.identity-badge{padding:.18rem .28rem;font-size:.62rem}}
  @media (forced-colors:active){.identity-badge,.identity-text{color:CanvasText!important;-webkit-text-fill-color:CanvasText!important;text-shadow:none!important;background-image:none!important;animation:none!important}.identity-badge{border-color:CanvasText}}
</style>
