<script lang="ts">
  import {onMount} from 'svelte';
  import {Trophy,X} from 'lucide-svelte';
  import {api} from './api';
  import {achievementInfo,achievementText} from './achievement-details';
  import {languages,tr,type Locale} from './i18n';
  const query=new URL(location.href).searchParams;
  const requested=query.get('locale')??'ru';
  const locale:Locale=Object.hasOwn(languages,requested)?requested as Locale:'ru';
  const info=achievementInfo(query.get('id')??'',locale);
  let closed=$state(false);
  function dismiss(){
    if(closed)return;
    closed=true;
    void api.native('close').catch(()=>{});
  }
  onMount(()=>{
    document.documentElement.lang=locale;
    if(!info){dismiss();return;}
    const timer=setTimeout(dismiss,20_000);
    return ()=>clearTimeout(timer);
  });
</script>

{#if info&&!closed}
  <aside class="achievement-notice" aria-label={achievementText(locale,'unlocked')}>
    <div class="achievement-notice-icon"><Trophy size={28} aria-hidden="true"/></div>
    <div class="achievement-notice-copy" role="status">
      <small>NEXORA · {achievementText(locale,'unlocked')}</small>
      <h1>{info.title}</h1>
    </div>
    <button type="button" aria-label={tr(locale,'close')} title={tr(locale,'close')} onclick={dismiss}><X size={18} aria-hidden="true"/></button>
  </aside>
{/if}
<style>
  .achievement-notice{height:100%;width:100%;display:grid;grid-template-columns:48px minmax(0,1fr) 30px;align-items:center;gap:12px;padding:14px;border:1px solid #c4b8ee88;border-radius:22px;background:radial-gradient(ellipse at 0 0,#7967b73d,transparent 70%),linear-gradient(140deg,#222136ed,#111219ee);box-shadow:inset 0 1px #ffffff24,inset 0 -1px #cec0f022;color:#f1f2f6;user-select:none}
  .achievement-notice-icon{display:grid;place-items:center;width:48px;height:48px;border-radius:14px;background:#cbb8ff25;border:1px solid #cbb8ff55;color:#d7c6ff}
  .achievement-notice-copy{min-width:0;pointer-events:none}
  .achievement-notice-copy small{display:block;color:#d7c6ff;font-weight:600;line-height:1.3;font-size:11px;margin-bottom:6px}
  .achievement-notice-copy h1{font-size:17px;font-weight:650;line-height:1.3;overflow-wrap:anywhere}
  button{align-self:start;min-height:30px;width:30px;min-width:30px;padding:0;border-radius:50%;color:#d5cdf5;opacity:0;transition:opacity 140ms}
  .achievement-notice:hover button,button:focus-visible{opacity:1}
  button:hover{background:#cbb8ff22}
  @media(prefers-reduced-motion:reduce){button{transition:none}}
  @media(pointer:coarse){button{opacity:1}}
</style>
