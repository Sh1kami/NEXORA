import type { Farm, FarmTrip, Money } from './api';
import type { Locale } from './i18n';

export type SessionEntry={id:string;date:number;kind:2|3;amount:Money;category:string;comment:string};
export type SessionReport={server:string;session:Farm;entries:SessionEntry[];offset:number;hasMore:boolean;resources:{session:string;localOnly:true;items:{name:string;count:number}[]}};
const labels={
  title:['Итоги сессии','Підсумки сесії','Session summary','Сессия қорытындысы'],
  complete:['Сессия завершена','Сесію завершено','Session completed','Сессия аяқталды'],
  details:['Итоги','Підсумки','Summary','Қорытынды'],
  time:['Активное время','Активний час','Active time','Белсенді уақыт'],
  income:['Заработано','Зароблено','Earned','Табыс'],
  expense:['Расходы','Витрати','Expenses','Шығындар'],
  net:['Чистая прибыль','Чистий прибуток','Net earnings','Таза табыс'],
  hourly:['В час','За годину','Per hour','Сағатына'],
  trips:['Записанные рейсы','Записані рейси','Recorded trips','Жазылған рейстер'],
  distance:['Пробег','Пробіг','Distance','Жүріс'],
  payout:['Выплаты по рейсам','Виплати за рейси','Trip payouts','Рейс төлемдері'],
  trip:['Рейс','Рейс','Trip','Рейс'],
  noTrips:['Нет записанных рейсов. Пробег неизвестен.','Немає записаних рейсів. Пробіг невідомий.','No recorded trips. Distance is unknown.','Жазылған рейс жоқ. Жүріс белгісіз.'],
  tripNote:['Выплаты по рейсам уже входят в учтённые суммы, если были записаны. Не складывайте их повторно.','Виплати за рейси вже входять до облікованих сум, якщо були записані. Не додавайте їх повторно.','Trip payouts may already be included in recorded earnings. Do not add them again.','Рейс төлемдері жазылған табысқа кірсе, қайта қоспаңыз.'],
  resources:['Собрано / добыто','Зібрано / здобуто','Collected resources','Жиналған ресурстар'],
  resourceNote:['Ручные счётчики на этом компьютере, не деньги.','Ручні лічильники на цьому комп’ютері, не гроші.','Local manual counts, not money.','Жергілікті қолмен есептелген сан, ақша емес.'],
  noResources:['Нет записанных ресурсов.','Немає записаних ресурсів.','No recorded resources.','Жазылған ресурс жоқ.'],
  entries:['Операции этой сессии','Операції цієї сесії','Session transactions','Осы сессия операциялары'],
  entry:['Операция','Операція','Transaction','Операция'],
  noEntries:['Нет привязанных операций.','Немає прив’язаних операцій.','No linked transactions.','Байланысқан операция жоқ.'],
  more:['Показать ещё','Показати ще','Show more','Тағы көрсету'],
  loading:['Загружаем итоги…','Завантажуємо підсумки…','Loading summary…','Қорытынды жүктелуде…'],
  unavailable:['Не удалось загрузить итоги. Повторите загрузку; завершать сессию снова не нужно.','Не вдалося завантажити підсумки. Повторіть завантаження; завершувати сесію знову не потрібно.','Could not load the summary. Retry loading; do not finish the session again.','Қорытынды жүктелмеді. Қайта жүктеңіз; сессияны қайта аяқтамаңыз.'],
  changed:['Сервер изменился. Откройте итоги на исходном сервере.','Сервер змінився. Відкрийте підсумки на початковому сервері.','Server changed. Open the summary on the original server.','Сервер өзгерді. Бастапқы серверде қорытындыны ашыңыз.'],
  retry:['Повторить загрузку','Повторити завантаження','Retry loading','Қайта жүктеу']
} as const;
export const summaryText=(locale:Locale,key:keyof typeof labels)=>labels[key][{ru:0,uk:1,en:2,kk:3}[locale]];
export const summaryLocale=(locale:Locale)=>({ru:'ru-RU',uk:'uk-UA',en:'en-US',kk:'kk-KZ'}[locale]);
const integer=(value:unknown)=>typeof value==='number'?Number.isSafeInteger(value):typeof value==='string'&&/^-?\d{1,20}$/.test(value);
export function validateSessionReport(value:unknown,server:string,id:string,offset:number):value is SessionReport {
  const report=value as SessionReport|null;
  if(!report||report.server!==server||report.offset!==offset||report.session?.id!==id||report.session.state!=='Finished'||typeof report.session.title!=='string'||!Number.isSafeInteger(report.session.active_seconds)||report.session.active_seconds<0||
   ![report.session.income,report.session.expense,report.session.net].every(integer)||
   (report.session.hourly!==null&&!integer(report.session.hourly))||!Array.isArray(report.session.trips)||
   typeof report.hasMore!=='boolean'||!Array.isArray(report.entries)||report.entries.length>40||
   (report.hasMore&&report.entries.length!==40)||report.resources?.session!==id||report.resources.localOnly!==true||!Array.isArray(report.resources.items))return false;
  if(BigInt(report.session.income)<0n||BigInt(report.session.expense)<0n||
    BigInt(report.session.net)!==BigInt(report.session.income)-BigInt(report.session.expense))return false;
  const ids=new Set<string>();
  for(const row of report.entries){
    if(typeof row.id!=='string'||ids.has(row.id)||!Number.isSafeInteger(row.date)||!(row.kind===2||row.kind===3)||!integer(row.amount)||BigInt(row.amount)<0n||typeof row.comment!=='string'||typeof row.category!=='string')return false;
    ids.add(row.id);
  }
  return report.session.trips.every(t=>typeof t.id==='string'&&Number.isSafeInteger(t.distance_m)&&t.distance_m>=0&&Number.isSafeInteger(t.duration_s)&&t.duration_s>=0&&(t.fuel_ml===null||Number.isSafeInteger(t.fuel_ml)&&t.fuel_ml>=0)&&integer(t.payout)&&typeof t.cargo==='string')&&
    report.resources.items.every(t=>typeof t.name==='string'&&Number.isSafeInteger(t.count)&&t.count>0);
}
export function tripTotals(trips:readonly FarmTrip[]){
  return trips.reduce((result,trip)=>({count:result.count+1,distance:result.distance+BigInt(trip.distance_m),payout:result.payout+BigInt(trip.payout)}),{count:0,distance:0n,payout:0n});
}
export function kilometers(meters:bigint,locale:Locale){
  // Exact three-decimal metre resolution; no floating point totals.
  const format=new Intl.NumberFormat(summaryLocale(locale));
  const decimal=new Intl.NumberFormat(summaryLocale(locale)).formatToParts(1.1).find(p=>p.type==='decimal')?.value??'.';
  const rest=String(meters%1000n).padStart(3,'0').replace(/0+$/,'');
  return format.format(meters/1000n)+(rest?decimal+rest:'')+' km';
}
export function joinSessionEntries(existing:SessionEntry[],newRows:SessionEntry[]){
  const ids=new Set(existing.map(row=>row.id));
  return [...existing,...newRows.filter(row=>{if(ids.has(row.id))return false;ids.add(row.id);return true;})];
}
