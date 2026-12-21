<script lang="ts">
  import {ArrowRight, BookOpen, Clock3, Goal, House, Layers3, Package} from 'lucide-svelte';
  import {tr,type Locale} from './i18n';
  let {locale,go,close}:{locale:Locale;go:(page:string)=>void;close:()=>void}=$props();
  const steps=[{page:'home',text:'guideHome',icon:House},{page:'goals',text:'guideGoals',icon:Goal},{page:'trade',text:'guideTrade',icon:Package},{page:'farm',text:'guideFarm',icon:Clock3},{page:'legal',text:'guideRules',icon:BookOpen},{page:'widgets',text:'guideWidgets',icon:Layers3}];
  let index=$state(0);
  let step=$derived(steps[index]);
  const t=(key:string)=>tr(locale,key);
  function finish(){go('home');close();}
  function next(){if(index===steps.length-1)finish();else{index++;go(steps[index].page);}}
</script>
<aside class="glass guide" role="region" aria-labelledby="guide-title">
  <div class="guide-icon"><step.icon size={22}/></div>
  <div class="guide-content">
    <header><h2 id="guide-title">{t(step.page)}</h2><span class="muted">{index+1} / {steps.length}</span></header>
    <p>{t(step.text)}</p>
    <progress aria-label={t('guideDone')} max={steps.length} value={index+1}></progress>
  </div>
  <footer class="guide-actions"><button class="text-button" onclick={finish}>{t('guideSkip')}</button><button class="primary" onclick={next}>{t(index===steps.length-1?'guideDone':'continue')}<ArrowRight size={16}/></button></footer>
</aside>
<style>
  .guide{display:grid;grid-template-columns:44px minmax(0,1fr) auto;align-items:center;gap:12px;margin:0 0 14px;padding:12px 16px;border-radius:16px;background:rgb(var(--material) / .92);backdrop-filter:none}
  .guide-icon{display:grid;place-items:center;width:44px;height:44px;border-radius:13px;color:var(--accent);background:color-mix(in srgb,var(--accent) 14%,transparent)}
  .guide-content{min-width:0;display:grid;gap:5px}
  .guide header{display:flex;align-items:center;gap:9px;flex-wrap:wrap}
  .guide h2,.guide p{margin:0}
  .guide h2{font-size:1rem}
  .guide p{font-size:.85rem;line-height:1.4}
  .guide progress{width:min(180px,100%);height:5px;accent-color:var(--accent)}
  .guide-actions{display:flex;align-items:center;gap:8px;flex-wrap:wrap;justify-content:flex-end}
  .guide-actions button{white-space:nowrap}
  @media(max-width:750px){.guide{grid-template-columns:40px minmax(0,1fr)}.guide-actions{grid-column:2;justify-content:flex-start}}
</style>
