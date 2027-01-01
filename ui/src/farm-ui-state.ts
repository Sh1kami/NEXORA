import type {Locale} from './i18n';
export type CaptureSnapshot={server:string;verified:boolean;activeSession:string;detailSession:string;review:boolean;recordedPayout?:{amount:string;observedAt:number}};
export type CaptureUiState='off'|'enabled'|'review'|'unknown';
export type SessionLike={id:string;state:string;needsConfirmation?:boolean};
export const unknownCapture=(server:string):CaptureSnapshot=>({server,verified:false,activeSession:'',detailSession:'',review:false});
export function captureUiState(session:SessionLike,eligible:boolean,server:string,snapshot:CaptureSnapshot):CaptureUiState{
 if(!eligible)return 'off';
 if(snapshot.server!==server||!snapshot.verified)return 'unknown';
 if(snapshot.activeSession!==session.id)return 'off';
 if(snapshot.review)return 'review';
 return snapshot.detailSession===session.id?'enabled':'unknown';
}
export type ReviewEvidence={aggregate?:{state?:string}|null;rows?:Array<{review?:boolean;unreadable?:boolean;error?:string}>;error?:string;trip?:{error?:string};payout?:{recorded?:boolean}|null};
export function requiresReview(status:ReviewEvidence|null|undefined):boolean{
 if(!status)return false;
 return Boolean(status.error||status.trip?.error||status.rows?.some(row=>row.review||row.unreadable||row.error)||['partial','review','pending'].includes(status.aggregate?.state??'')||(status.payout&&status.payout.recorded!==true));
}
export function manualIncomeAllowed(state:CaptureUiState,server:string,snapshot:CaptureSnapshot,otherEligible:boolean):boolean{
 if(state!=='off')return false;
 // Capture can post combined account balance to a different running session.
 // Do not promote manual entry until the existing status confirms capture off.
 if(snapshot.server===server&&snapshot.verified&&snapshot.activeSession)return false;
 if(otherEligible&&(snapshot.server!==server||!snapshot.verified))return false;
 return true;
}
export function farmPrimary(session:SessionLike,state:CaptureUiState):'confirm'|'resume'|'income'|'journal'|'none'{
 if(session.needsConfirmation)return 'confirm';
 if(session.state==='Paused')return 'resume';
 if(session.state==='Running')return state==='off'?'income':'journal';
 return 'none';
}
const labels={
 startAnother:['Начать ещё одну','Почати ще одну','Start another session','Тағы бір сессияны бастау'],
 off:['Автоучёт: выкл.','Автооблік: вимк.','Capture: off','Автоесеп: өшірулі'],
 enabled:['Автоучёт: включён','Автооблік: увімк.','Capture: on','Автоесеп: қосулы'],
 review:['Автоучёт: нужна сверка','Автооблік: потрібна звірка','Capture: review needed','Автоесеп: тексеру қажет'],
 unknown:['Автоучёт: статус не проверен','Автооблік: стан не перевірено','Capture: status unverified','Автоесеп: күйі тексерілмеген'],
 journal:['Сверить с журналом','Звірити з журналом','Check journal','Журналмен салыстыру'],
 journalIntro:['Недавние операции текущего сервера. Это не список выплат только этой сессии.','Нещодавні операції поточного сервера. Це не перелік виплат лише цієї сесії.','Recent operations on this server, not exclusively this session’s payouts.','Ағымдағы сервердің соңғы операциялары. Бұл тек осы сессия төлемдері емес.'],
 journalEmpty:['Нет недавних операций','Немає нещодавніх операцій','No recent operations','Соңғы операциялар жоқ'],
 journalError:['Не удалось загрузить журнал. Сверьте записи перед ручным вводом.','Не вдалося завантажити журнал. Звірте записи перед ручним введенням.','Could not load the journal. Check records before manual entry.','Журнал жүктелмеді. Қолмен енгізу алдында жазбаларды тексер.'],
 journalLoading:['Загружаем журнал…','Завантажуємо журнал…','Loading journal…','Журнал жүктелуде…'],
 journalRule:['Перед ручной записью убедитесь, что выплата ещё не учтена. Остановите автоучёт через его настройки; таймер сессии продолжит работать.','Перед ручним записом переконайтеся, що виплату ще не враховано. Зупиніть автооблік у його налаштуваннях; таймер сесії продовжить працювати.','Before manual entry, ensure the payout has not already been recorded. Stop capture in its settings; the session timer keeps running.','Қолмен жазар алдында төлем әлі есептелмегенін тексер. Автоесепті оның баптауынан тоқтат; сессия таймері жалғасады.'],
 otherCapture:['Проверьте автоучёт всех активных сессий: общий баланс может быть записан другой сессией.','Перевірте автооблік усіх активних сесій: загальний баланс може бути записаний іншою сесією.','Check capture in every active session: another session may record the combined balance.','Барлық белсенді сессияның автоесебін тексер: жиынтық баланс басқа сессияға жазылуы мүмкін.'],
 settings:['Настройки автоучёта','Налаштування автообліку','Capture settings','Автоесеп баптаулары'],
 how:['Как работает учёт','Як працює облік','How tracking works','Есеп қалай жұмыс істейді'],
 lastPayout:['Последняя подтверждённая выплата','Остання підтверджена виплата','Last confirmed payout','Соңғы расталған төлем'],
 lastTripReport:['Последний отчёт рейса (не подтверждает запись дохода)','Останній звіт рейсу (не підтверджує запис доходу)','Last trip report (does not confirm income posting)','Соңғы рейс есебі (кіріс жазбасын растамайды)'],
 payoutUnknown:['Последнюю выплату проверьте в журнале','Останню виплату перевірте в журналі','Check the journal for the last payout','Соңғы төлемді журналдан тексер'],
 sessionIncome:['Учтено за сессию','Враховано за сесію','Recorded this session','Сессияда есептелді'],
 finishSummary:['Итог сессии перед завершением','Підсумок сесії перед завершенням','Session total before finishing','Аяқтау алдындағы сессия қорытындысы']
} as const;
const ix:Record<Locale,number>={ru:0,uk:1,en:2,kk:3};
export const farmUiText=(locale:Locale,key:keyof typeof labels)=>labels[key][ix[locale]];
