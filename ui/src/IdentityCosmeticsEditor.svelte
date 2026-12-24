<script lang="ts">
  import { Check, RotateCcw, Save, Sparkles } from 'lucide-svelte';
  import IdentityName from './IdentityName.svelte';
  import { api } from './api';
  import type { Locale } from './i18n';
  import { defaultIdentityStyle, parseIdentityStyleState, sameIdentityStyle, stylePayload,
    IDENTITY_GRADIENTS, IDENTITY_GLOWS, IDENTITY_SHIMMERS, IDENTITY_FONTS,
    type IdentityStyle, type IdentityStyleState } from './identity-cosmetics';

  let { nickname, locale, active, identityKey='', onVerifiedStyle }: {
    nickname:string;locale:Locale;active:boolean;identityKey?:string;
    /** Optional own-profile preview; only called with a fresh verified style. */
    onVerifiedStyle?:(style:IdentityStyle|null)=>void;
  }=$props();

  const copy={
    ru:{title:'Оформление никнейма',subtitle:'Настрой вид своего имени в профилях, рейтингах и виджетах.',preview:'Живой предпросмотр',note:'Только оформление · без изменения роли и прав',gradient:'Градиент',glow:'Свечение',shimmer:'Переливание',font:'Шрифт',save:'Сохранить оформление',saving:'Сохраняем…',saved:'Оформление сохранено',reset:'Сбросить',discard:'Отменить изменения',error:'Не удалось сохранить оформление. Повтори попытку.',fx:'Свечение и движение учитывают настройки эффектов и уменьшения анимации.',gradients:{none:'Обычный',aurora:'Аврора',violet:'Сирень',ember:'Закат',ocean:'Океан',mint:'Мята'},glows:{none:'Нет',soft:'Мягкое',bright:'Яркое'},shimmers:{none:'Статично',subtle:'Плавно'},fonts:{default:'Стандартный',inter:'Inter',noto:'Noto Sans',display:'Акцентный'}},
    uk:{title:'Оформлення нікнейму',subtitle:'Налаштуй вигляд свого імені у профілях, рейтингах та віджетах.',preview:'Живий перегляд',note:'Лише оформлення · без зміни ролі й прав',gradient:'Градієнт',glow:'Світіння',shimmer:'Переливання',font:'Шрифт',save:'Зберегти оформлення',saving:'Зберігаємо…',saved:'Оформлення збережено',reset:'Скинути',discard:'Скасувати зміни',error:'Не вдалося зберегти оформлення. Спробуй ще раз.',fx:'Світіння та рух враховують налаштування ефектів і зменшення анімації.',gradients:{none:'Звичайний',aurora:'Аврора',violet:'Бузок',ember:'Захід',ocean:'Океан',mint:'М’ята'},glows:{none:'Немає',soft:'М’яке',bright:'Яскраве'},shimmers:{none:'Статично',subtle:'Плавно'},fonts:{default:'Стандартний',inter:'Inter',noto:'Noto Sans',display:'Акцентний'}},
    en:{title:'Nickname appearance',subtitle:'Personalize your name in profiles, rankings and widgets.',preview:'Live preview',note:'Appearance only · no changes to roles or permissions',gradient:'Gradient',glow:'Glow',shimmer:'Shimmer',font:'Typeface',save:'Save appearance',saving:'Saving…',saved:'Appearance saved',reset:'Reset',discard:'Discard changes',error:'Could not save the appearance. Please try again.',fx:'Glow and motion follow your effects and reduced-motion settings.',gradients:{none:'Default',aurora:'Aurora',violet:'Violet',ember:'Ember',ocean:'Ocean',mint:'Mint'},glows:{none:'Off',soft:'Soft',bright:'Bright'},shimmers:{none:'Still',subtle:'Smooth'},fonts:{default:'Default',inter:'Inter',noto:'Noto Sans',display:'Display'}},
    kk:{title:'Никнейм көрінісі',subtitle:'Профильдерде, рейтингтерде және виджеттерде атыңның көрінісін ретте.',preview:'Алдын ала қарау',note:'Тек көрініс · рөл мен құқықтар өзгермейді',gradient:'Градиент',glow:'Жарқырау',shimmer:'Құбылу',font:'Қаріп',save:'Көріністі сақтау',saving:'Сақталуда…',saved:'Көрініс сақталды',reset:'Қалпына келтіру',discard:'Өзгерістерді болдырмау',error:'Көрініс сақталмады. Қайталап көр.',fx:'Жарқырау және қозғалыс әсерлер мен анимацияны азайту параметрлеріне бағынады.',gradients:{none:'Әдеттегі',aurora:'Аврора',violet:'Күлгін',ember:'Шапақ',ocean:'Мұхит',mint:'Жалбыз'},glows:{none:'Жоқ',soft:'Жұмсақ',bright:'Жарық'},shimmers:{none:'Қозғалыссыз',subtle:'Бірқалыпты'},fonts:{default:'Стандартты',inter:'Inter',noto:'Noto Sans',display:'Айқын'}},
  } as const;
  let words=$derived(copy[locale]??copy.en);
  let grant=$state<IdentityStyleState|null>(null);
  let draft=$state<IdentityStyle>(defaultIdentityStyle());
  let saving=$state(false);
  let status=$state<'saved'|'error'|null>(null);
  let generation=0;
  let dirty=$derived(!sameIdentityStyle(draft,grant?.style??null));

  async function load(enabled:boolean,_nickname:string,_identityKey:string){
    const request=++generation;
    grant=null;draft=defaultIdentityStyle();saving=false;status=null;
    onVerifiedStyle?.(null);
    if(!enabled)return;
    try{
      const reply=parseIdentityStyleState(await api.cloud('identity-style'));
      if(request!==generation)return;
      if(!reply?.entitled)return;
      grant=reply;draft=reply.style??defaultIdentityStyle();
      onVerifiedStyle?.(reply.style);
    }catch{ /* unavailable or legacy server: do not display an unverified editor */ }
  }
  $effect(()=>{
    void load(active,nickname,identityKey);
    return ()=>{generation++;};
  });
  function pick<K extends keyof IdentityStyle>(key:K,value:IdentityStyle[K]){
    draft={...draft,[key]:value};status=null;
  }
  function revert(){draft=grant?.style??defaultIdentityStyle();status=null;}
  function reset(){draft=defaultIdentityStyle();status=null;}
  async function save(){
    if(saving||!dirty||!grant?.entitled||!active)return;
    const request=generation;
    saving=true;status=null;
    try{
      const outgoing=stylePayload(draft);
      const reply=parseIdentityStyleState(await api.cloud('identity-style',{style:outgoing}));
      if(request!==generation)return;
      if(!reply?.entitled){grant=null;onVerifiedStyle?.(null);return;}
      grant=reply;draft=reply.style??defaultIdentityStyle();status='saved';
      onVerifiedStyle?.(reply.style);
    }catch{
      if(request!==generation)return;
      // Recheck authorization before keeping the editor visible. Never keep a
      // cached grant after an outage, account change or revocation.
      try{
        const fresh=parseIdentityStyleState(await api.cloud('identity-style'));
        if(request!==generation)return;
        if(fresh?.entitled){grant=fresh;status='error';onVerifiedStyle?.(fresh.style);}
        else{grant=null;onVerifiedStyle?.(null);}
      }catch{
        if(request===generation){grant=null;onVerifiedStyle?.(null);}
      }
    }finally{if(request===generation)saving=false;}
  }
</script>

{#if active&&grant?.entitled}
  <section class="glass card style-editor" data-testid="identity-style-editor" aria-labelledby="nickname-style-title">
    <header class="editor-heading">
      <div class="editor-icon"><Sparkles size={22} aria-hidden="true"/></div>
      <div><h2 id="nickname-style-title">{words.title}</h2><p class="muted">{words.subtitle}</p></div>
    </header>
    <div class="style-preview">
      <div class="preview-caption"><span class="live-dot"></span>{words.preview}</div>
      <div class="preview-name"><IdentityName {nickname} {locale} previewStyle={draft}/></div>
      <div class="preview-note">{words.note}</div>
    </div>
    <div class="preset-layout">
      <fieldset disabled={saving}>
        <legend>{words.gradient}</legend>
        <div class="gradient-options">
          {#each IDENTITY_GRADIENTS as value (value)}
            <button type="button" class="preset gradient-preset" class:chosen={draft.gradient===value}
              aria-pressed={draft.gradient===value} onclick={()=>pick('gradient',value)}>
              <span class="gradient-swatch" data-gradient={value}><span>Aa</span></span>
              <span>{words.gradients[value]}</span>
              {#if draft.gradient===value}<Check size={13} aria-hidden="true"/>{/if}
            </button>
          {/each}
        </div>
      </fieldset>
      <div class="preset-side">
        <fieldset disabled={saving}>
          <legend>{words.glow}</legend>
          <div class="inline-options">
            {#each IDENTITY_GLOWS as value (value)}
              <button type="button" class="preset small-preset" class:chosen={draft.glow===value}
                aria-pressed={draft.glow===value} onclick={()=>pick('glow',value)}>{words.glows[value]}</button>
            {/each}
          </div>
        </fieldset>
        <fieldset disabled={saving}>
          <legend>{words.shimmer}</legend>
          <div class="inline-options">
            {#each IDENTITY_SHIMMERS as value (value)}
              <button type="button" class="preset small-preset" class:chosen={draft.shimmer===value}
                aria-pressed={draft.shimmer===value} onclick={()=>pick('shimmer',value)}>{words.shimmers[value]}</button>
            {/each}
          </div>
        </fieldset>
      </div>
      <fieldset class="font-field" disabled={saving}>
        <legend>{words.font}</legend>
        <div class="font-options">
          {#each IDENTITY_FONTS as value (value)}
            <button type="button" class="preset font-preset" class:chosen={draft.font===value}
              data-font={value} aria-pressed={draft.font===value} onclick={()=>pick('font',value)}>
              <span class="font-sample">Aa · Аб</span><span>{words.fonts[value]}</span>
              {#if draft.font===value}<Check size={13} aria-hidden="true"/>{/if}
            </button>
          {/each}
        </div>
      </fieldset>
    </div>
    <p class="muted fx-note">{words.fx}</p>
    <div class="editor-actions">
      <button class="primary" type="button" disabled={saving||!dirty} onclick={()=>void save()}><Save size={16} aria-hidden="true"/> {saving?words.saving:words.save}</button>
      <button class="secondary" type="button" disabled={saving} onclick={reset}><RotateCcw size={15} aria-hidden="true"/> {words.reset}</button>
      {#if dirty}<button class="text-button" type="button" disabled={saving} onclick={revert}>{words.discard}</button>{/if}
    </div>
    {#if status}<p class:error={status==='error'} class="editor-status" role="status">{words[status]}</p>{/if}
  </section>
{/if}

<style>
  .style-editor{display:grid;gap:1rem;overflow:hidden}
  .editor-heading{display:flex;align-items:center;gap:.8rem}
  .editor-heading>div:last-child{min-width:0}
  .editor-heading p{margin-top:.25rem;font-size:.85rem;line-height:1.4}
  .editor-icon{flex:none;display:grid;place-items:center;width:42px;height:42px;border-radius:14px;color:var(--accent);border:1px solid var(--accent-line);background:var(--accent-soft)}
  .style-preview{position:relative;isolation:isolate;display:grid;justify-items:center;text-align:center;gap:.65rem;padding:1.4rem .9rem 1.2rem;border:1px solid var(--line);border-radius:18px;background:radial-gradient(ellipse at 50% 35%,var(--accent-soft),transparent 70%),var(--field);min-width:0}
  .preview-caption{display:flex;align-items:center;gap:.4rem;color:var(--muted);font-size:.72rem;font-weight:650;letter-spacing:.09em;text-transform:uppercase}
  .live-dot{width:6px;height:6px;border-radius:50%;background:var(--positive)}
  .preview-name{max-width:100%;min-width:0;font-size:clamp(1.25rem,3.5vw,2rem);font-weight:800;line-height:1.3;letter-spacing:-.02em}
  .preview-note{font-size:.76rem;color:var(--muted);line-height:1.4}
  .preset-layout{display:grid;grid-template-columns:minmax(0,1.6fr) minmax(0,1fr);gap:1rem}
  fieldset{border:0;margin:0;padding:0;min-width:0}
  legend{font-size:.85rem;font-weight:700;margin-bottom:.55rem;color:var(--text)}
  .preset-side{display:grid;gap:.8rem;align-content:start}
  .gradient-options{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:.5rem}
  .inline-options{display:flex;flex-wrap:wrap;gap:.45rem}
  .font-field{grid-column:1/-1}
  .font-options{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:.5rem}
  .preset{position:relative;text-align:left;display:flex;align-items:center;gap:.4rem;color:var(--text);font-size:.78rem;border:1px solid var(--line);border-radius:12px;background:var(--field);min-width:0;cursor:pointer;transition:background-color .16s,border-color .16s}
  .preset:not(:disabled):hover{border-color:var(--accent-line);background:var(--surface-hover)}
  .preset.chosen{border-color:var(--accent);background:var(--accent-soft)}
  .preset>:global(svg){flex:none;color:var(--accent);margin-left:auto}
  .gradient-preset,.font-preset{padding:.55rem .6rem;display:grid;grid-template-columns:minmax(0,1fr) auto;row-gap:.45rem}
  .gradient-swatch{grid-column:1/-1;display:grid;place-items:center;height:27px;overflow:hidden;border-radius:7px;background:var(--surface-raised);color:#f5f6fb;font-weight:850;letter-spacing:.01em;border:1px solid var(--line)}
  .gradient-swatch[data-gradient="aurora"]{background:linear-gradient(110deg,#72bba6,#678ab5,#ba86b7)}
  .gradient-swatch[data-gradient="violet"]{background:linear-gradient(110deg,#8c69b7,#7770ba,#b386c2)}
  .gradient-swatch[data-gradient="ember"]{background:linear-gradient(110deg,#a16d3d,#be6d6e,#b77f98)}
  .gradient-swatch[data-gradient="ocean"]{background:linear-gradient(110deg,#438cae,#606eb0,#619cbb)}
  .gradient-swatch[data-gradient="mint"]{background:linear-gradient(110deg,#438c72,#6d9555,#438f93)}
  .gradient-swatch span{color:#fff;text-shadow:0 1px 4px #15212dcc}
  .small-preset{padding:.55rem .7rem}
  .font-preset{min-height:62px;align-content:center}
  .font-sample{grid-column:1/-1;font-size:1.02rem;font-weight:600;white-space:nowrap}
  .font-preset[data-font="inter"] .font-sample{font-family:Inter,Noto,Symbols,sans-serif;font-weight:700}
  .font-preset[data-font="noto"] .font-sample{font-family:Noto,Inter,Symbols,sans-serif;letter-spacing:.01em}
  .font-preset[data-font="display"] .font-sample{font-family:Inter,Noto,Symbols,sans-serif;font-weight:850;letter-spacing:.035em}
  .fx-note{font-size:.78rem}
  .editor-actions{display:flex;gap:.55rem;align-items:center;flex-wrap:wrap}
  .editor-status{font-size:.9rem;color:var(--positive)}
  .editor-status.error{color:var(--negative)}
  @media(max-width:870px){.preset-layout{grid-template-columns:1fr}.preset-side{grid-template-columns:1fr 1fr}.font-field{grid-column:auto}}
  @media(max-width:520px){.gradient-options,.font-options{grid-template-columns:repeat(2,minmax(0,1fr))}.preset-side{grid-template-columns:1fr}.editor-actions>*{max-width:100%}.editor-heading{align-items:flex-start}}
  @media(prefers-reduced-motion:reduce){.preset{transition:none}}
  @media(forced-colors:active){.preset.chosen{outline:2px solid Highlight}.gradient-swatch{background:Canvas;color:CanvasText}.gradient-swatch span{color:CanvasText;text-shadow:none}.preview-name{color:CanvasText}}
</style>
