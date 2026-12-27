import type {Locale} from './i18n';
export type Spawn='last_exit'|'family'|'faction';
export type AfkObservation='waiting'|'uncertain'|'connected'|'identity_unverified'|'identity_mismatch'|'character_candidate'|'timeout'|'disconnected_unknown'|'sanction';
export type AfkEvent={at:number;reason:AfkObservation};
export type AfkStatus={enabled:boolean;observation:AfkObservation;spawn:Spawn;journal:AfkEvent[];generation:number};
export const isAlert=(event:unknown):event is AfkEvent=>{
  if(!event||typeof event!=='object')return false;
  const v=event as Partial<AfkEvent>;
  return typeof v.at==='number'&&Number.isFinite(v.at)&&['timeout','disconnected_unknown','sanction','identity_mismatch'].includes(v.reason??'');
};
export function validTarget(id:string,name:string):boolean{
  const n=name.trim().replace(/\s+/g,' '),i=id.trim();
  return (!i||(/^[0-9]{1,12}$/.test(i)&&!/^[0]+$/.test(i)))&&n.length<=64&&(!n||/^[\p{L}\p{N} _.-]+$/u.test(n))&&Boolean(i||n);
}
const copy={
 title:['Контроль подключения','Контроль підключення','Connection monitor','Қосылымды бақылау'],
 hint:['Ручной режим только для наблюдения: NEXORA читает небольшие участки активного окна GTA. Не нажимает кнопки, не входит в игру, не препятствует AFK и не запускается автоматически.','Ручний режим лише для спостереження: NEXORA читає невеликі ділянки активного вікна GTA. Не натискає кнопки, не входить у гру, не протидіє AFK і не запускається автоматично.','Manual observation only: NEXORA reads small areas of the foreground GTA window. It never clicks, signs in, prevents AFK or starts automatically.','Тек қолмен қосылатын бақылау: NEXORA белсенді GTA терезесінің шағын аймақтарын оқиды. Батырма баспайды, ойынға кірмейді, AFK-ға кедергі жасамайды және автоматты қосылмайды.'],
 privacy:['Снимки и распознанный текст не сохраняются и не отправляются. ID, имя, причина и время — только в памяти текущего запуска.','Знімки та розпізнаний текст не зберігаються й не надсилаються. ID, ім’я, причина та час — лише в пам’яті поточного запуску.','No images or OCR text are saved or sent. ID, name, reason and time stay in memory for this app session.','Суреттер мен танылған мәтін сақталмайды және жіберілмейді. ID, есім, себеп пен уақыт осы іске қосу жадында ғана.'],
 id:['Статик персонажа','Статик персонажа','Character static ID','Кейіпкер статигі'],
 name:['Имя персонажа (необязательно при ID)','Ім’я персонажа (необов’язково за наявності ID)','Character name (optional with ID)','Кейіпкер есімі (ID болса міндетті емес)'],
 identityHint:['Укажите точный статик и/или имя. HUD подтверждает только видимый статик; совпадение имени на экране выбора — подсказка, а не подтверждение входа.','Укажіть точний статик та/або ім’я. HUD підтверджує лише видимий статик; збіг імені на екрані вибору — підказка, а не підтвердження входу.','Enter the exact static ID and/or name. HUD confirms only a visible static ID; a matching name on selection is a hint, not proof of sign-in.','Нақты статикті және/немесе есімді енгізіңіз. HUD тек көрінетін статикті растайды; таңдау экранындағы есім сәйкестігі — тек белгі.'],
 spawn:['Предпочтительное место появления (для ручного выбора)','Бажане місце появи (для ручного вибору)','Preferred spawn (manual selection)','Қалаулы пайда болу орны (қолмен таңдау)'],
 last_exit:['Последний выход','Останній вихід','Last exit','Соңғы шығу'],
 family:['Семья','Сім’я','Family','Отбасы'],
 faction:['Фракция','Фракція','Faction','Фракция'],
 fallback:['Если предпочтительное место недоступно, вручную выберите последний выход.','Якщо бажане місце недоступне, вручну оберіть останній вихід.','If the preferred spawn is unavailable, manually choose Last exit.','Қалаулы орын қолжетімсіз болса, соңғы шығуды қолмен таңдаңыз.'],
 enable:['Включить наблюдение','Увімкнути спостереження','Enable observation','Бақылауды қосу'],
 disable:['Выключить наблюдение','Вимкнути спостереження','Stop observation','Бақылауды өшіру'],
 armedTarget:['Цель уже задана для этого сеанса. Параметры скрыты до остановки. Место появления','Ціль уже задано для цього сеансу. Параметри приховано до зупинки. Місце появи','Target already set for this session. Inputs hidden until stopped. Spawn','Мақсат осы сеанс үшін қойылған. Тоқтағанша баптаулар жасырылған. Пайда болу орны'],
 unknownState:['Состояние неизвестно. Можно остановить наблюдение.','Стан невідомий. Можна зупинити спостереження.','State unknown. You may stop observation.','Күй белгісіз. Бақылауды тоқтатуға болады.'],
 off:['Выключено','Вимкнено','Off','Өшірулі'],
 waiting:['Ожидание активного окна GTA','Очікування активного вікна GTA','Waiting for foreground GTA','Белсенді GTA терезесін күту'],
 uncertain:['Экран не подтверждён / загрузка / распознавание недоступно','Екран не підтверджений / завантаження / розпізнавання недоступне','Unconfirmed screen / loading / OCR unavailable','Экран расталмаған / жүктелуде / тану қолжетімсіз'],
 connected:['HUD и статик совпадают','HUD і статик збігаються','HUD and static ID match','HUD және статик сәйкес'],
 identity_unverified:['HUD обнаружен, персонаж не подтверждён','HUD виявлено, персонажа не підтверджено','HUD detected; character unconfirmed','HUD табылды, кейіпкер расталмады'],
 identity_mismatch:['Другой статик — наблюдение остановлено','Інший статик — спостереження зупинено','Different static ID — observation stopped','Басқа статик — бақылау тоқтады'],
 character_candidate:['Возможный персонаж виден; проверьте вручную','Можливого персонажа видно; перевірте вручну','Possible character visible — verify manually','Ықтимал кейіпкер көрінеді — қолмен тексеріңіз'],
 timeout:['Соединение разорвано: Timed out','З’єднання розірвано: Timed out','Connection lost: Timed out','Байланыс үзілді: Timed out'],
 disconnected_unknown:['Соединение разорвано: причина не подтверждена','З’єднання розірвано: причина не підтверджена','Connection lost: reason unconfirmed','Байланыс үзілді: себебі расталмаған'],
 sanction:['Возможное ограничение доступа — наблюдение остановлено','Можливе обмеження доступу — спостереження зупинено','Possible access restriction — observation stopped','Ықтимал қолжетімділік шектеуі — бақылау тоқтады'],
 stopped:['Наблюдение остановлено. Разберитесь с причиной и при необходимости включите его вручную.','Спостереження зупинено. Перевірте причину й за потреби увімкніть його вручну.','Observation stopped. Review the reason and re-enable manually if appropriate.','Бақылау тоқтады. Себебін тексеріп, қажет болса қолмен қосыңыз.'],
 journal:['Журнал текущего запуска','Журнал поточного запуску','Current session journal','Ағымдағы іске қосу журналы'],
 empty:['Подтверждённых событий пока нет.','Підтверджених подій поки немає.','No confirmed events yet.','Расталған оқиға әлі жоқ.'],
 clear:['Очистить журнал','Очистити журнал','Clear journal','Журналды тазарту'],
 retry:['Повторить','Повторити','Retry','Қайталау'],
 unavailable:['Контроль недоступен. Повторите проверку.','Контроль недоступний. Повторіть перевірку.','Monitor unavailable. Retry the check.','Бақылау қолжетімсіз. Қайта тексеріңіз.'],
 open:['Открыть настройки','Відкрити налаштування','Open settings','Баптауларды ашу'],
 dismiss:['Закрыть','Закрити','Dismiss','Жабу'],
} as const;
export function afkText(locale:Locale,key:keyof typeof copy){return copy[key][locale==='uk'?1:locale==='en'?2:locale==='kk'?3:0];}
