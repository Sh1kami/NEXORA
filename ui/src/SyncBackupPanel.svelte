<script lang="ts">
  import {Cloud, CloudCheck, RefreshCw, ShieldCheck} from 'lucide-svelte';
  import type {Locale} from './i18n';
  import {context,scopeOf,googleConnected,endpointMismatch} from './manual-sync';
  import {syncBackupState,syncAndBackup} from './sync-backup-state';
  let {locale,cloud,google,disabled=false,onDone}:{locale:Locale;cloud:unknown;google:unknown;disabled?:boolean;onDone:()=>Promise<void>}=$props();
  const copy={
    ru:{automatic:'Автосинхронизация: каждую минуту, пока приложение запущено.',title:'Облачная синхронизация',description:'Копия для восстановления профиля и финансовых записей хранится на вашем Google Диске.',details:'Подробнее о копии',sync:'Синхронизировать',cloud:'Синхронизируем…',profile:'Сохраняем копию…',journal:'Сохраняем копию…',complete:'Данные синхронизированы. Копия сохранена на Google Диске.',pending:'Не все изменения синхронизированы. Неподтверждённые данные не включены в копию.',catchup:'Загрузка облачной истории ещё не завершена. Повторите синхронизацию.',partial:'Облако синхронизировано, но резервное копирование завершено не полностью. Повторите синхронизацию.',unavailable:'Подключите Google и облачный профиль для синхронизации.',failed:'Синхронизация не подтверждена. Проверьте подключение и повторите попытку.',identity:'Профиль изменился. Копирование остановлено.',connection:'Google недоступен или отключён.',queued:'В очереди',conflicts:'Конфликты',blocked:'Заблокировано',cloudOk:'Облако подтверждено',profileOk:'Копия доступа подтверждена',journalOk:'Журнал подтверждён',earlier:'Ранее',last:'Последние подтверждённые операции',cloudFail:'Облако не подтверждено.',profileFail:'Копия доступа не подтверждена.',journalFail:'Журнал не подтверждён.',notFull:'Включает копию доступа к профилю и зашифрованный журнал финансов. Не заменяет полную локальную резервную копию.'},
    uk:{automatic:'Автосинхронізація: щохвилини, поки застосунок працює.',title:'Хмарна синхронізація',description:'Копія для відновлення профілю й фінансових записів зберігається на вашому Google Диску.',details:'Докладніше про копію',sync:'Синхронізувати',cloud:'Синхронізуємо…',profile:'Зберігаємо копію…',journal:'Зберігаємо копію…',complete:'Дані синхронізовано. Копію збережено на Google Диску.',pending:'Не всі зміни синхронізовано. Непідтверджені дані не включено в копію.',catchup:'Завантаження хмарної історії ще не завершено. Повторіть синхронізацію.',partial:'Хмару синхронізовано, але резервне копіювання завершено не повністю. Повторіть синхронізацію.',unavailable:'Підключіть Google і хмарний профіль для синхронізації.',failed:'Синхронізацію не підтверджено. Перевірте з’єднання й повторіть спробу.',identity:'Профіль змінився. Копіювання зупинено.',connection:'Google недоступний або відключений.',queued:'У черзі',conflicts:'Конфлікти',blocked:'Заблоковано',cloudOk:'Хмару підтверджено',profileOk:'Копію доступу підтверджено',journalOk:'Журнал підтверджено',earlier:'Раніше',last:'Останні підтверджені операції',cloudFail:'Хмару не підтверджено.',profileFail:'Копію доступу не підтверджено.',journalFail:'Журнал не підтверджено.',notFull:'Містить копію доступу до профілю та зашифрований фінансовий журнал. Не замінює повну локальну резервну копію.'},
    en:{automatic:'Automatic cloud sync every minute while the app is running.',title:'Cloud sync',description:'A recovery copy of your profile and finance records is stored in your Google Drive.',details:'About the backup',sync:'Sync',cloud:'Syncing…',profile:'Saving backup…',journal:'Saving backup…',complete:'Data synced. Backup saved in Google Drive.',pending:'Some changes remain unsynced. Unconfirmed data are not included in the backup.',catchup:'Cloud history has not finished downloading. Run sync again.',partial:'Cloud sync completed, but backup did not fully finish. Run sync again.',unavailable:'Connect Google and the cloud profile to sync.',failed:'Sync was not confirmed. Check the connection and try again.',identity:'The profile changed. Backup stopped.',connection:'Google is unavailable or disconnected.',queued:'Pending',conflicts:'Conflicts',blocked:'Blocked',cloudOk:'Cloud confirmed',profileOk:'Recovery copy confirmed',journalOk:'Journal confirmed',earlier:'Earlier',last:'Last confirmed operations',cloudFail:'Cloud sync not confirmed.',profileFail:'Recovery copy not confirmed.',journalFail:'Journal not confirmed.',notFull:'Includes a profile access recovery copy and an encrypted finance journal. Does not replace a full local backup.'},
    kk:{automatic:'Қолданба жұмыс істегенде бұлтпен әр минут сайын синхрондалады.',title:'Бұлттық синхрондау',description:'Профиль мен қаржы жазбаларын қалпына келтіруге арналған көшірме Google Дискіңізде сақталады.',details:'Көшірме туралы',sync:'Синхрондау',cloud:'Синхрондалуда…',profile:'Көшірме сақталуда…',journal:'Көшірме сақталуда…',complete:'Деректер синхрондалды. Көшірме Google Дискіне сақталды.',pending:'Кей өзгерістер синхрондалмаған. Расталмаған деректер көшірмеге кірмейді.',catchup:'Бұлттағы тарих әлі толық жүктелмеді. Синхрондауды қайталаңыз.',partial:'Бұлт синхрондалды, бірақ көшірме толық сақталмады. Қайта синхрондаңыз.',unavailable:'Google және бұлт профилін қосыңыз.',failed:'Синхрондау расталмады. Байланысты тексеріп, қайта көріңіз.',identity:'Профиль өзгерді. Көшіру тоқтатылды.',connection:'Google қолжетімсіз немесе ажыратылған.',queued:'Кезекте',conflicts:'Қайшылықтар',blocked:'Бұғатталған',cloudOk:'Бұлт расталды',profileOk:'Көшірме расталды',journalOk:'Журнал расталды',earlier:'Бұрын',last:'Соңғы расталған әрекеттер',cloudFail:'Бұлт расталмады.',profileFail:'Көшірме расталмады.',journalFail:'Журнал расталмады.',notFull:'Профильге қолжетімділік көшірмесі мен шифрланған қаржы журналы кіреді. Толық жергілікті сақтық көшірмені алмастырмайды.'},
  } as const;
  let text=$derived(copy[locale]??copy.en);
  let connection=$derived(context(cloud));
  let ready=$derived(!!connection?.enabled&&connection.staged&&googleConnected(google));
  let report=$derived($syncBackupState.report?.scope===scopeOf(cloud)||$syncBackupState.report?.scope===null?$syncBackupState.report:null);
  let marks=$derived($syncBackupState.marks[scopeOf(cloud)??'']);
  const formatted=(stamp:number)=>new Date(stamp).toLocaleString(locale,{day:'numeric',month:'short',hour:'2-digit',minute:'2-digit'});
  async function begin(){
    if(disabled||!ready||$syncBackupState.busy)return;
    await syncAndBackup();
    try{await onDone()}catch{/* A failed view refresh does not change the verified result. */}
  }
</script>
<div class="sync-panel" data-testid="manual-sync-panel">
  <div class="sync-copy"><span class="sync-icon"><Cloud size={22}/></span>
    <div><strong>{text.title}</strong><p class="muted">{text.description}</p>{#if connection?.enabled&&connection.staged&&connection.connected}<p class="muted" data-testid="automatic-cloud-sync">{text.automatic}</p>{/if}</div>
  </div>
  <button type="button" class="primary sync-button" disabled={disabled||!ready||$syncBackupState.busy} onclick={begin}>
    <RefreshCw size={17} class={$syncBackupState.busy?'sync-spin':''}/>{text.sync}
  </button>
  {#if $syncBackupState.busy&&$syncBackupState.phase}
    <p class="muted" role="status" aria-live="polite">{text[$syncBackupState.phase]}</p>
  {:else if report}
    <p class:positive={report.outcome==='complete'} class:sync-warning={report.outcome!=='complete'} role="status" aria-live="polite">{report.reason==='catchup'?text.catchup:text[report.outcome]}
      {#if report.reason==='identity'} {text.identity}{:else if report.reason==='connection'} {text.connection}{/if}
      {#if report.failedAt==='profile'} {text.profileFail}{:else if report.failedAt==='journal'} {text.journalFail}{/if}
    </p>
    {#if report.counts&&(report.counts.pending||report.counts.conflicts||report.counts.blocked)}
      <p class="muted">{text.queued}: {report.counts.pending} · {text.conflicts}: {report.counts.conflicts} · {text.blocked}: {report.counts.blocked}</p>
    {/if}
  {:else if !ready}
    <p class="muted">{endpointMismatch(cloud)?text.identity:text.unavailable}</p>
  {:else if $syncBackupState.report&&$syncBackupState.report.scope!==null}
    <p class="muted" role="status">{text.identity}</p>
  {/if}
  <details class="sync-details">
    <summary>{text.details}</summary>
    <small class="muted">{text.notFull}</small>
    {#if marks}
    <small class="muted">{text.last}</small>
    <div class="sync-marks">
      {#if marks.cloudAt}<span class:prior={!!report&&!report.cloudAt}><CloudCheck size={14}/>{report&&!report.cloudAt?text.earlier+': ':''}{text.cloudOk} · {formatted(marks.cloudAt)}</span>{/if}
      {#if marks.profileAt}<span class:prior={!!report&&!report.profileAt}><ShieldCheck size={14}/>{report&&!report.profileAt?text.earlier+': ':''}{text.profileOk} · {formatted(marks.profileAt)}</span>{/if}
      {#if marks.journalAt}<span class:prior={!!report&&!report.journalAt}><ShieldCheck size={14}/>{report&&!report.journalAt?text.earlier+': ':''}{text.journalOk} · {formatted(marks.journalAt)}</span>{/if}
    </div>
    {/if}
  </details>
</div>
<style>
  .sync-panel{display:grid;gap:10px;padding:14px;border:1px solid var(--line);border-radius:16px;background:rgba(var(--material),.18);min-width:0}
  .sync-copy{display:flex;align-items:flex-start;gap:12px}.sync-copy p,.sync-panel p{margin:3px 0}.sync-icon{display:grid;place-items:center;width:42px;height:42px;border-radius:13px;background:color-mix(in srgb,var(--accent) 14%,transparent);color:var(--accent);flex:0 0 auto}
  .sync-button{justify-content:center;min-height:42px}.sync-marks{display:flex;flex-wrap:wrap;gap:9px;color:var(--positive);font-size:.8rem}.sync-marks span{display:flex;align-items:center;gap:4px}
  .sync-details{color:var(--muted);font-size:.82rem}.sync-details summary{cursor:pointer;color:var(--accent);font-weight:550}.sync-details>small{display:block;margin-top:8px}.sync-details .sync-marks{margin-top:5px}
  .sync-warning{color:#f4cc88}.sync-marks .prior{color:var(--muted);opacity:.85}
  @media(prefers-reduced-motion:no-preference){:global(:root[data-fx=on]) .sync-button :global(.sync-spin){animation:spin 1.4s linear infinite}}@keyframes spin{to{transform:rotate(360deg)}}
</style>
