import type {Locale} from './i18n';
export const privacyKeys=['capital','available','earnings','expense','farm','hourly','trade','goals','achievements','farmSeconds','lastWork','lastSync','goalProgress'] as const;
export type PrivacyKey=typeof privacyKeys[number];
export type PrivacyOptions=Record<PrivacyKey,boolean>;
export function ownerId(value:unknown):string|null{
 return typeof value==='string'&&/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(value)?value.toLowerCase():null;
}
export function parsePrivacy(value:unknown,complete=false):PrivacyOptions {
 if(!value||typeof value!=='object'||Array.isArray(value))throw Error('Invalid privacy receipt');
 const obj=value as Record<string,unknown>;
 if(Object.keys(obj).some(k=>!privacyKeys.includes(k as PrivacyKey)||typeof obj[k]!=='boolean')||complete&&Object.keys(obj).length!==privacyKeys.length)throw Error('Invalid privacy receipt');
 return Object.fromEntries(privacyKeys.map(k=>[k,Object.hasOwn(obj,k)&&obj[k]===true])) as PrivacyOptions;
}
export const privacyEqual=(a:PrivacyOptions,b:PrivacyOptions)=>privacyKeys.every(k=>a[k]===b[k]);
type Four=readonly [string,string,string,string];
const index:Record<Locale,number>={ru:0,uk:1,en:2,kk:3};
const fields={
 capital:['Общий капитал','Загальний капітал','Total capital','Жалпы капитал'],
 available:['Доступный баланс','Доступний баланс','Available balance','Қолжетімді қалдық'],
 earnings:['Учитываемые доходы','Обліковані доходи','Recorded earnings','Есептелген кіріс'],
 expense:['Учитываемые расходы','Обліковані витрати','Recorded expenses','Есептелген шығын'],
 farm:['Заработок от фарма','Заробіток від фарму','Farming earnings','Фарм табысы'],
 hourly:['Средний заработок в час','Середній заробіток за годину','Average hourly earnings','Орташа сағаттық табыс'],
 trade:['Прибыль перекупа','Прибуток від перепродажу','Resale profit','Қайта сату пайдасы'],
 goals:['Количество целей','Кількість цілей','Goal count','Мақсат саны'],
 achievements:['Количество достижений','Кількість досягнень','Achievement count','Жетістік саны'],
 farmSeconds:['Время фарма','Час фарму','Farming time','Фарм уақыты'],
 lastWork:['Название последней работы','Назва останньої роботи','Last work title','Соңғы жұмыс атауы'],
 lastSync:['Время последней синхронизации','Час останньої синхронізації','Last sync time','Соңғы синхрондау уақыты'],
 goalProgress:['Прогресс отдельно опубликованных целей','Прогрес окремо оприлюднених цілей','Progress of separately published goals','Жеке жарияланған мақсаттардың орындалуы']
} as const satisfies Record<PrivacyKey,Four>;
const copy={
title:['Конфиденциальность профиля','Конфіденційність профілю','Profile privacy','Профиль құпиялығы'],
intro:['Выберите, какие показатели видят другие игроки в профиле и рейтингах. Выключенные показатели не публикуются; настройки не меняются, пока вы не сохраните выбор.','Оберіть, які показники бачать інші гравці в профілі й рейтингах. Вимкнені показники не публікуються; зміни набудуть чинності лише після збереження.','Choose which metrics other players can see in your profile and rankings. Disabled metrics remain hidden; settings change only when you save.','Басқа ойыншылар профиль мен рейтингте қандай көрсеткіш көретінін таңда. Өшірілген көрсеткіштер жарияланбайды; өзгеріс тек сақтағанда күшіне енеді.'],
identity:['Никнейм, сервер, заявленный игровой статик и отдельно опубликованные цели управляются отдельно. Эти переключатели не скрывают их.','Нікнейм, сервер, заявлений ігровий статик та окремо оприлюднені цілі керуються окремо. Ці перемикачі їх не приховують.','Nickname, server, claimed game ID, and separately published goals are managed separately. These switches do not hide them.','Лақап ат, сервер, мәлімделген ойын ID және жеке жарияланған мақсаттар бөлек басқарылады. Бұл ауыстырғыштар оларды жасырмайды.'],
load:['Загружаем текущие настройки…','Завантажуємо поточні налаштування…','Loading current settings…','Ағымдағы баптаулар жүктелуде…'],
save:['Сохранить выбор','Зберегти вибір','Save choices','Таңдауды сақтау'],
later:['Оставить как есть / позже','Залишити як є / пізніше','Keep as is / later','Өзгеріссіз қалдыру / кейін'],
retry:['Загрузить заново','Завантажити знову','Reload','Қайта жүктеу'],
error:['Не удалось подтвердить текущие настройки. Изменения не подтверждены. Загрузите их заново.','Не вдалося підтвердити поточні налаштування. Зміни не підтверджено. Завантажте їх знову.','Could not verify current settings. Changes are unconfirmed. Reload them.','Ағымдағы баптаулар расталмады. Өзгерістер расталған жоқ. Қайта жүкте.'],
saved:['Выбор сохранён и проверен','Вибір збережено й перевірено','Choices saved and verified','Таңдау сақталып, расталды'],
online:['Доступно после подтверждённого облачного входа','Доступно після підтвердженого хмарного входу','Available after confirmed cloud sign-in','Расталған бұлттық кіруден кейін қолжетімді'],
} as const satisfies Record<string,Four>;
export const privacyField=(locale:Locale,key:PrivacyKey)=>fields[key][index[locale]];
export const privacyText=(locale:Locale,key:keyof typeof copy)=>copy[key][index[locale]];
export async function reviewMarker(owner:string,hash:(data:Uint8Array)=>Promise<ArrayBuffer>=data=>crypto.subtle.digest('SHA-256',new Uint8Array(data))){
 if(!ownerId(owner))throw Error('Invalid profile');
 const digest=await hash(new TextEncoder().encode('nexora-privacy-review-v1:'+owner.toLowerCase()));
 return 'nexora.privacy-review.v1:'+Array.from(new Uint8Array(digest),n=>n.toString(16).padStart(2,'0')).join('');
}
export type StorageLike=Pick<Storage,'getItem'|'setItem'>;
export function reviewed(storage:StorageLike,key:string):boolean{
 try{return storage.getItem(key)==='1';}catch{return false;}
}
export function markReviewed(storage:StorageLike,key:string){try{storage.setItem(key,'1');}catch{}}
