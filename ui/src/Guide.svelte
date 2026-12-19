<script lang="ts">
  import {onMount} from 'svelte';
  import {ArrowRight, BookOpen, Clock3, Goal, House, Layers3, Package} from 'lucide-svelte';
  import {tr,type Locale} from './i18n';
  let {locale,go,close}:{locale:Locale;go:(page:string)=>void;close:()=>void}=$props();
  const steps=[{page:'home',text:'guideHome',icon:House},{page:'goals',text:'guideGoals',icon:Goal},{page:'trade',text:'guideTrade',icon:Package},{page:'farm',text:'guideFarm',icon:Clock3},{page:'legal',text:'guideRules',icon:BookOpen},{page:'widgets',text:'guideWidgets',icon:Layers3}];
  let index=$state(0);
  let dialog:HTMLDialogElement;
  let step=$derived(steps[index]);
  const t=(key:string)=>tr(locale,key);
  function finish(){go('home');close();}
  function next(){if(index===steps.length-1)finish();else{index++;go(step.page);}}
  onMount(()=>dialog.showModal());
</script>
<dialog class="dialog glass guide" aria-labelledby="guide-title" bind:this={dialog} oncancel={(event)=>{event.preventDefault();finish();}}>
  <div class="guide-icon"><step.icon size={29}/></div>
  <header><p class="muted">{index+1} / {steps.length}</p><h2 id="guide-title">{t(step.page)}</h2></header>
  <p>{t(step.text)}</p>
  <progress aria-label={t('guideDone')} max={steps.length} value={index+1}></progress>
  <footer class="dialog-actions"><button class="secondary" onclick={finish}>{t('guideSkip')}</button><button class="primary" onclick={next}>{t(index===steps.length-1?'guideDone':'continue')}<ArrowRight size={16}/></button></footer>
</dialog>
<style>
  .guide{display:none;max-width:min(480px,calc(100vw - 28px));gap:14px}
  .guide[open]{display:grid}
  .guide-icon{display:grid;place-items:center;width:58px;height:58px;border-radius:17px;color:var(--accent);background:color-mix(in srgb,var(--accent) 14%,transparent)}
  .guide progress{width:100%}
  .guide header{display:grid;gap:4px}
</style>
