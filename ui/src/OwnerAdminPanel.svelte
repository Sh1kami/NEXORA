<script lang="ts">
  import { ShieldCheck, ArrowUpRight } from 'lucide-svelte';
  import { api } from './api';
  import type { Locale } from './i18n';
  import { untrack } from 'svelte';
  let {active,identityKey,locale}:{active:boolean;identityKey:string;locale:Locale}=$props();
  const copy={
    ru:{title:'Админ-панель',description:'Приватная консоль владельца. Открывается отдельным приложением.',open:'Открыть админ-панель',opening:'Проверяем доступ…',missing:'Приватная консоль не установлена в папке владельца.',opened:'Консоль запущена.',failed:'Не удалось запустить приватную консоль.'},
    uk:{title:'Адмін-панель',description:'Приватна консоль власника. Відкривається окремою програмою.',open:'Відкрити адмін-панель',opening:'Перевіряємо доступ…',missing:'Приватну консоль не встановлено в папці власника.',opened:'Консоль запущено.',failed:'Не вдалося запустити приватну консоль.'},
    en:{title:'Admin panel',description:'Private owner console. Opens as a separate application.',open:'Open admin panel',opening:'Verifying access…',missing:'The private console is not installed in the owner’s folder.',opened:'Console launched.',failed:'Could not launch the private console.'},
    kk:{title:'Әкімші панелі',description:'Иесінің жеке консолі. Бөлек қолданбада ашылады.',open:'Әкімші панелін ашу',opening:'Қолжетімділік тексерілуде…',missing:'Жеке консоль иесінің қалтасына орнатылмаған.',opened:'Консоль іске қосылды.',failed:'Жеке консоль іске қосылмады.'},
  } as const;
  let words=$derived(copy[locale]??copy.en);
  type Grant={authorized:true;installed:boolean;launched:boolean;error?:unknown};
  let grant=$state<Grant|null>(null);
  let launching=$state(false);
  let outcome=$state<'opened'|'failed'|null>(null);
  let generation=0;
  let timer:ReturnType<typeof setTimeout>|undefined;

  function verified(value:unknown):Grant|null{
    if(!value||typeof value!=='object')return null;
    const reply=value as Partial<Grant>;
    return reply.authorized===true&&typeof reply.installed==='boolean'&&typeof reply.launched==='boolean'?reply as Grant:null;
  }
  function reset(){
    generation++;clearTimeout(timer);timer=undefined;grant=null;launching=false;outcome=null;
  }
  function schedule(){
    clearTimeout(timer);
    // Only the already authorized owner rechecks periodically; ordinary
    // profiles do not poll Google/Apps Script while sitting on this page.
    timer=setTimeout(()=>void check(),60_000);
  }
  async function check(){
    clearTimeout(timer);timer=undefined;
    if(launching)return;
    const request=++generation;
    grant=null;outcome=null;
    if(!active||!navigator.onLine)return;
    try{
      const reply=verified(await api.cloud('admin-panel-status'));
      if(request!==generation||!active||!navigator.onLine)return;
      grant=reply;
      if(grant)schedule();
    }catch{ /* no verified owner entitlement, no control */ }
  }
  async function launch(){
    if(launching||!active||!grant?.installed||!navigator.onLine)return;
    clearTimeout(timer);timer=undefined;
    const request=++generation;
    launching=true;outcome=null;
    try{
      // No authorization claims, paths, arguments or credentials from JS.
      // The native action independently verifies current identity again.
      const reply=verified(await api.cloud('admin-panel-launch'));
      if(request!==generation||!active||!navigator.onLine)return;
      grant=reply;
      if(reply){outcome=reply.launched?'opened':reply.installed?'failed':null;schedule();}
    }catch{
      if(request===generation)grant=null;
    }finally{if(request===generation)launching=false;}
  }
  $effect(()=>{
    const enabled=active;const identity=identityKey;
    untrack(()=>{
      reset();
      if(enabled&&identity)void check();
    });
    const recheck=()=>{if(active&&identityKey&&!document.hidden)void check();};
    const offline=()=>reset();
    window.addEventListener('focus',recheck);
    window.addEventListener('online',recheck);
    window.addEventListener('offline',offline);
    document.addEventListener('visibilitychange',recheck);
    return ()=>{
      window.removeEventListener('focus',recheck);
      window.removeEventListener('online',recheck);
      window.removeEventListener('offline',offline);
      document.removeEventListener('visibilitychange',recheck);
      generation++;clearTimeout(timer);
    };
  });
</script>

{#if active&&grant}
  <section class="glass card owner-admin" data-testid="owner-admin-panel" aria-labelledby="owner-admin-title">
    <div class="owner-heading"><div class="admin-icon"><ShieldCheck size={23} aria-hidden="true"/></div><div>
      <h2 id="owner-admin-title">{words.title}</h2><p class="muted">{words.description}</p>
    </div></div>
    {#if grant.installed}
      <button type="button" class="primary" disabled={launching} onclick={launch}>{launching?words.opening:words.open}<ArrowUpRight size={17} aria-hidden="true"/></button>
    {:else}
      <p class="muted">{words.missing}</p>
      <code>%LOCALAPPDATA%\NEXORA-Admin-Private\NEXORA-Admin.exe</code>
    {/if}
    {#if outcome}<p role="status" class:failed={outcome==='failed'}>{words[outcome]}</p>{/if}
  </section>
{/if}

<style>
  .owner-admin{display:grid;justify-items:start;gap:.75rem}
  .owner-heading{display:flex;align-items:center;gap:.8rem}
  .admin-icon{flex:none;display:grid;place-items:center;width:44px;height:44px;border-radius:14px;color:var(--accent);border:1px solid var(--accent-line);background:var(--accent-soft)}
  .owner-heading p{margin-top:.25rem}
  .owner-admin button{display:flex;gap:.55rem;align-items:center}
  .owner-admin code{font-size:.78rem;overflow-wrap:anywhere;white-space:normal}
  .failed{color:var(--negative)}
</style>
