import jobPolicy from '../../assets/majestic-farm-capabilities.json';
import type { Locale } from './i18n';

export type FarmMode='manual'|'balance_only'|'truck_report'|'hunter_report';
export type FarmCapability={mode:FarmMode;balance:boolean;report:'truck'|'hunter'|null;reason:string;resources?:boolean;resourcePresets?:string[]};
const manual:FarmCapability={mode:'manual',balance:false,report:null,reason:'unverified_report'};
const norm=(job:string)=>job.trim().toLowerCase();
const capabilities=new Map(Object.entries(jobPolicy as Record<string,FarmCapability>).map(([job,mode])=>[norm(job),mode]));
/** Default deny. The same checked-in evidence policy drives native capture.
 * Unknown names and future unsupported modes never request a screenshot. */
export function farmCapability(job:string):FarmCapability{
  const cap=capabilities.get(norm(job));
  if(!cap)return manual;
  if(cap.mode==='manual'&&cap.report===null&&cap.balance===false)return cap;
  if(cap.mode==='truck_report'&&cap.report==='truck'&&cap.balance===true)return cap;
  if(cap.mode==='hunter_report'&&cap.report==='hunter'&&cap.balance===true)return cap;
  if(cap.mode==='balance_only'&&cap.report===null&&cap.balance===true)return cap;
  return manual;
}
export const canCapture=(job:string)=>farmCapability(job).mode!=='manual';
export const hasResourceCounters=(job:string)=>farmCapability(job).resources===true;
export const resourcePresets=(job:string):string[]=>hasResourceCounters(job)?(farmCapability(job).resourcePresets??[]).filter(name=>typeof name==='string'&&name.trim().length>0):[];


// Known revenue event categories, not OCR fields or assumed rates. Selling
// resources and unrelated movements in the HUD are never equated to a payout.
const direct=new Set(['Шахтёр','Строитель','Таксист','Мусорщик','Водитель автобуса','Автобусник','Почтальон','Электрик','Инкассатор','Пожарный','Дальнобойщик','Дальнобой'].map(norm));
const sales=new Set(['Собиратель','Рыбак','Кладоискатель','Повар','Фермер','Грибник','Карьерщик','Лесоруб','Сыщик'].map(norm));
const mixed=new Set(['Охотник','Угонщик','Закладчик','Грабитель домов'].map(norm));
const rewards:Record<string,readonly [string,string,string,string]>={
  'Шахтёр':['Выплата после сдачи добытой руды/вагонетки.','Виплата після здавання видобутої руди/вагонетки.','Payment after unloading mined ore/cart.','Өндірілген кенді/арбаны тапсырғаннан кейін төлем.'],
  'Строитель':['Оплата выполненных этапов и доставки материалов.','Оплата виконаних етапів і доставки матеріалів.','Payment for completed work stages and material delivery.','Аяқталған жұмыс кезеңдері мен материал жеткізу төлемі.'],
  'Собиратель':['Доход от фактической продажи собранных ресурсов.','Дохід від фактичного продажу зібраних ресурсів.','Income from actual sales of collected resources.','Жиналған ресурстарды нақты сатудан кіріс.'],
  'Рыбак':['Улов, вес и опыт не деньги; запиши выручку после продажи рыбы.','Улов, вага й досвід не є грошима; запиши виручку після продажу риби.','Catch, weight and XP are not money; record proceeds after fish are sold.','Ауланған балық, салмақ пен тәжірибе ақша емес; сатылғаннан кейін түсімді жаз.'],
  'Таксист':['Запиши фактически полученную оплату поездки и чаевые.','Запиши фактично отриману оплату поїздки й чайові.','Record fare actually received and tips.','Нақты алынған жолақы мен шайпұлды жаз.'],
  'Кладоискатель':['Находки становятся доходом при фактической продаже скупщику.','Знахідки стають доходом при фактичному продажу скупнику.','Finds become income when actually sold to a buyer.','Табылған заттар сатып алушыға нақты сатылғанда кіріс болады.'],
  'Повар':['Учитывай состоявшуюся продажу блюд; сумма в окне до кнопки «Продать» ещё не доход.','Враховуй здійснений продаж страв; сума до натискання «Продати» ще не дохід.','Count completed dish sales, not the quote before pressing Sell.','Тағамның аяқталған сатылымын есепте, сату алдындағы баға кіріс емес.'],
  'Мусорщик':['Выплаты за принятые мешки; учитывай только полученные деньги.','Виплати за прийняті мішки; враховуй лише отримані гроші.','Payments for accepted bags; count only cash received.','Қабылданған қаптар үшін төлем; тек алынған ақшаны есепте.'],
  'Фермер':['Доход после продажи урожая.','Дохід після продажу врожаю.','Income after harvest is sold.','Өнім сатылғаннан кейін кіріс.'],
  'Грибник':['Доход после продажи грибов покупателю или на рынке.','Дохід після продажу грибів покупцеві або на ринку.','Income after mushrooms are sold to a buyer or at market.','Саңырауқұлақ сатып алушыға немесе нарықта сатылғаннан кейін кіріс.'],
  'Карьерщик':['Учитывай фактическую продажу добытых материалов.','Враховуй фактичний продаж видобутих матеріалів.','Count actual sales of extracted materials.','Өндірілген материалдардың нақты сатылымын есепте.'],
  'Водитель автобуса':['Фактическая оплата маршрута; рейтинг остановок и опыт не деньги.','Фактична оплата маршруту; рейтинг зупинок і досвід не є грошима.','Actual route pay; stop ratings and experience are not money.','Бағыттың нақты төлемі; аялдама рейтингі мен тәжірибе ақша емес.'],
  'Охотник':['Награда за выполненный заказ и выручка от мяса/шкур — разные поступления.','Винагорода за виконане замовлення і виручка за м’ясо/шкури — різні надходження.','Completed contract reward and meat/hide sales are separate receipts.','Орындалған тапсырыс сыйақысы мен ет/тері сатылымы бөлек түсімдер.'],
  'Лесоруб':['Выручка после продажи брёвен и других добытых ресурсов.','Виручка після продажу колод та інших видобутих ресурсів.','Proceeds after logs and other collected resources are sold.','Бөрене мен басқа жиналған ресурстар сатылғаннан кейін түсім.'],
  'Почтальон':['Фактическая оплата доставленных посылок.','Фактична оплата доставлених посилок.','Actual payment for delivered parcels.','Жеткізілген сәлемдемелердің нақты төлемі.'],
  'Электрик':['Награда за успешно выполненный вызов.','Винагорода за успішно виконаний виклик.','Reward for completed service calls.','Сәтті орындалған шақыру сыйақысы.'],
  'Инкассатор':['Оплата обслуженных банкоматов.','Оплата обслужених банкоматів.','Payment for serviced ATMs.','Қызмет көрсетілген банкоматтар төлемі.'],
  'Пожарный':['Выплата за завершённый вызов, а не за выезд.','Виплата за завершений виклик, а не за виїзд.','Payment for completed calls, not merely dispatch.','Шақыруға шығу емес, аяқталған шақыру төлемі.'],
  'Дальнобойщик':['Оплата разгрузки по завершённому рейсу; расходы на рейс учитываются отдельно.','Оплата розвантаження за завершений рейс; витрати на рейс враховуються окремо.','Payment after completed delivery unloading; trip expenses are separate.','Аяқталған рейс түсіру төлемі; рейс шығыны бөлек есептеледі.'],
  'Закладчик':['Время и фактически полученные награды; момент расчёта зависит от типа работы.','Час і фактично отримані винагороди; момент розрахунку залежить від виду роботи.','Time and actual in-game rewards; payout timing depends on the task type.','Уақыт пен нақты ойын сыйақысы; төлем уақыты тапсырма түріне байланысты.'],
  'Сыщик':['Полученные предметы — не деньги; выручка считается при продаже.','Отримані предмети — не гроші; виручка рахується під час продажу.','Collected items are not money; proceeds count when sold.','Алынған заттар ақша емес; сатылған кезде түсім есептеледі.'],
  'Грабитель домов':['Записывай реальные денежные находки и фактическую продажу предметов отдельно.','Записуй реальні грошові знахідки й фактичний продаж предметів окремо.','Record actual in-game cash receipts and item sales separately.','Нақты ойын ақшасы мен зат сатылымын бөлек жаз.'],
  'Угонщик':['Записывай фактически полученную награду за сданный транспорт.','Записуй фактично отриману винагороду за зданий транспорт.','Record actual in-game payment for the handed-in vehicle.','Тапсырылған көлік үшін нақты ойын төлемін жаз.'],
};
const rewardEvents=new Map(Object.entries(rewards).map(([name,copy])=>[norm(name),copy]));
rewardEvents.set(norm('Дальнобой'),rewards['Дальнобойщик']);
rewardEvents.set(norm('Автобусник'),rewards['Водитель автобуса']);
function rewardEvent(locale:Locale,job:string){
  return rewardEvents.get(norm(job))?.[locale==='uk'?1:locale==='en'?2:locale==='kk'?3:0]??'';
}
const words={
  manual:['Ручной учёт','Ручний облік','Manual tracking','Қолмен есептеу'],
  available:['Автоучёт доступен','Автооблік доступний','Optional capture available','Автоматты есептеу қолжетімді'],
  active:['Автоучёт включён','Автооблік увімкнено','Capture enabled','Автоматты есептеу қосылды'],
  modeTitle:['Способ учёта работы','Спосіб обліку роботи','Job tracking mode','Жұмыс есебінің тәсілі'],
  modeIntro:['Выбери профессию. Для каждой работы используется только подходящий способ учёта.','Обери професію. Для кожної роботи використовується лише відповідний спосіб обліку.','Choose a job. Only the appropriate tracking method is offered for each job.','Мамандықты таңда. Әр жұмысқа сәйкес есептеу тәсілі ғана ұсынылады.'],
  intro:['Время, фактические доходы и расходы каждой игровой работы.','Час, фактичні доходи та витрати кожної ігрової роботи.','Time, actual income and expenses for every in-game job.','Әр ойын жұмысының уақыты, нақты кірісі мен шығысы.'],
  direct:['Записывай полученные выплаты и расходы этой работы. Таймер считает активное время; паузы не учитываются.','Записуй отримані виплати й витрати цієї роботи. Таймер рахує активний час; паузи не враховуються.','Record the payments received and expenses for this job. The timer counts active time, not breaks.','Осы жұмыстың алынған төлемдері мен шығындарын жаз. Таймер белсенді уақытты санайды, үзілістер есептелмейді.'],
  sales:['Учитывай доход только после фактической продажи или выплаты, а не стоимость собранного товара. Можно поставить таймер на паузу до расчёта и записать деньги до завершения сессии.','Враховуй дохід лише після фактичного продажу чи виплати, а не вартість зібраного товару. Можна призупинити таймер до розрахунку й записати гроші до завершення сесії.','Count income only when a sale or payment actually occurs, not the estimated value of items. Pause the timer while awaiting payment, then record it before finishing.','Кірісті заттың болжамды құнынан емес, нақты сатудан немесе төлемнен кейін есепте. Төлемді күткенде таймерді тоқтатып, сессия аяқталмай ақшаны жаз.'],
  mixed:['Раздельно записывай фактически полученные награды, выручку от продажи и расходы. Не считай ожидаемую стоимость предметов заработком.','Окремо записуй фактично отримані винагороди, виручку від продажу й витрати. Не вважай очікувану вартість предметів заробітком.','Record actual rewards, sales proceeds and expenses separately. Do not count estimated item value as earnings.','Нақты алынған сыйақыны, сату түсімін және шығындарды бөлек жаз. Заттың болжамды құнын табыс деп есептеме.'],
  custom:['Записывай реальные доходы и расходы и пользуйся таймером. Для этой работы нет подтверждённого распознавания отчёта.','Записуй реальні доходи й витрати та користуйся таймером. Для цієї роботи немає підтвердженого розпізнавання звіту.','Use the timer and record actual income and expenses. There is no verified report recognition for this job.','Таймерді қолдан және нақты кіріс пен шығысты жаз. Бұл жұмыс үшін расталған есеп тану жоқ.'],
  noCapture:['Экран не считывается. Деньги вносятся вручную.','Екран не зчитується. Гроші вносяться вручну.','No screen capture. Enter money manually.','Экран оқылмайды. Ақша қолмен енгізіледі.'],
  balance:['После индивидуальной настройки можно читать только выбранные строки баланса HUD. Учитываются все изменения этих счетов во время сессии, не только выплаты данной работы. Это не распознавание задания.','Після індивідуального налаштування можна зчитувати лише вибрані рядки балансу HUD. Враховуються всі зміни цих рахунків під час сесії, не лише виплати цієї роботи. Це не розпізнавання завдання.','After individual calibration, selected HUD balance lines can be read. All changes to those accounts during the session are counted, not just this job’s payouts. This does not recognize job tasks.','Жеке баптаудан кейін HUD балансының таңдалған жолдары оқылады. Сессиядағы осы шоттардың барлық өзгерісі, тек осы жұмыстың төлемдері емес, есептеледі. Бұл тапсырманы тану емес.'],
  truck:['Для дальнобойщика сохранены автоматический учёт выбранного HUD и распознавание отчётов рейсов. Использование необязательно; проверяй журнал перед ручной записью.','Для далекобійника збережено автоматичний облік вибраного HUD і розпізнавання звітів рейсів. Використання необов’язкове; перевіряй журнал перед ручним записом.','Trucking retains selected HUD balance tracking and delivery report recognition. Optional; check the journal before recording a payment manually.','Жүк тасымалдау үшін таңдалған HUD және рейс есептерін тану сақталды. Міндетті емес; қолмен жазар алдында журналды тексер.'],
  hunter:['Для охотника выбери один метод: баланс HUD или итоговый отчёт заказа. Выплата из отчёта записывается только после твоего подтверждения. Продажу добычи учитывай отдельно.','Для мисливця обери один метод: баланс HUD або підсумковий звіт замовлення. Виплата зі звіту записується лише після твого підтвердження. Продаж здобичі враховуй окремо.','For hunting choose one method: HUD balance or completed-order report. A report payout is posted only after your confirmation. Record hunting-resource sales separately.','Аңшылық үшін бір әдісті таңда: HUD балансы немесе аяқталған тапсырыс есебі. Есеп төлемі тек растаудан кейін жазылады. Олжа сатылымын бөлек есепте.'],
  hunterReport:['Отчёт заказа охотника','Звіт замовлення мисливця','Hunter contract report','Аңшы тапсырысының есебі'],
  hunterReportDetail:['Выбери целое окно «Заказ выполнен», включая «Цели выполнены» и итоговую денежную сумму. После включения автоучёта закрой старый отчёт, чтобы следующее выполнение распозналось отдельно.','Вибери все вікно «Замовлення виконано», включно з «Цілі виконані» та підсумковою грошовою сумою. Після ввімкнення автообліку закрий старий звіт, щоб наступне виконання розпізналося окремо.','Select the entire completed-order window, including completed goals and final cash total. After enabling capture close any old report so the next completion is recognized separately.','Тапсырыс орындалған бүкіл терезені, аяқталған мақсаттар мен соңғы ақша сомасын таңда. Автоматты есепті қосқаннан кейін ескі есепті жап, келесі орындалу бөлек танылсын.'],
  hunterPayout:['Распознанная выплата по заказу','Розпізнана виплата за замовленням','Observed contract payout','Тапсырыстың танылған төлемі'],
  hunterPayoutNote:['Проверь фактическое получение и журнал. Подтверди только если эта выплата ещё не записана.','Перевір фактичне отримання й журнал. Підтвердь лише якщо цю виплату ще не записано.','Verify actual receipt and your journal. Confirm only if this payout is not already recorded.','Нақты төлем мен журналды тексер. Төлем әлі жазылмаса ғана раста.'],
  hunterConfirm:['Подтвердить полученную выплату','Підтвердити отриману виплату','Confirm received payout','Алынған төлемді растау'],
  hunterRecorded:['Выплата учтена','Виплату враховано','Payout recorded','Төлем есептелді'],
  hunterMethod:['Метод учёта охотника','Метод обліку мисливця','Hunter tracking method','Аңшының есептеу әдісі'],
  hunterHud:['Баланс HUD','Баланс HUD','HUD balance','HUD балансы'],
  hunterWindow:['Итоговый отчёт','Підсумковий звіт','Completion report','Қорытынды есеп'],
  hunterExclusive:['Смена метода уберёт несовместимые области только из черновика. Сохрани настройки, чтобы применить. Метод активной сессии не меняется.','Зміна методу прибере несумісні ділянки лише з чернетки. Збережи налаштування, щоб застосувати. Метод активної сесії не змінюється.','Changing the method removes incompatible regions only from the draft. Save to apply. An active session’s method cannot be changed.','Әдісті өзгерту үйлеспейтін аймақтарды тек жобадан жояды. Қолдану үшін сақта. Белсенді сессияның әдісі өзгермейді.'],
  captureUnavailable:['Настройки автоучёта не подтверждены. Ручной режим остаётся доступен.','Налаштування автообліку не підтверджені. Ручний режим залишається доступним.','Capture settings could not be verified. Manual tracking remains available.','Автоматты есептеу баптаулары расталмады. Қолмен есептеу қолжетімді.'],
  retry:['Проверить настройки ещё раз','Перевірити налаштування ще раз','Check settings again','Баптауларды қайта тексеру'],
  configured:['Настройки этой работы проверены. Можно оставить автоучёт выключенным.','Налаштування цієї роботи перевірені. Можна залишити автооблік вимкненим.','This job is configured. Capture can remain off.','Осы жұмыс бапталған. Автоматты есептеуді сөндірулі қалдыруға болады.'],
  unconfigured:['Сначала настрой области именно этой работы на странице «Фарм». Ручной учёт доступен уже сейчас.','Спочатку налаштуй ділянки саме цієї роботи на сторінці «Фарм». Ручний облік доступний уже зараз.','Configure this job’s own regions on the Farming page first. Manual tracking is available now.','Алдымен Фарм бетінде осы жұмыстың аймақтарын бапта. Қолмен есептеу қазір қолжетімді.'],
  checking:['Проверяем настройки работы…','Перевіряємо налаштування роботи…','Checking job settings…','Жұмыс баптаулары тексерілуде…'],
  enableCapture:['Включить настроенный автоучёт','Увімкнути налаштований автооблік','Enable configured capture','Бапталған автоматты есептеуді қосу'],
  startSelected:['Начать выбранную работу','Почати обрану роботу','Start selected job','Таңдалған жұмысты бастау'],
  income:['Записать доход фарма','Записати дохід фарму','Record farm income','Фарм кірісін жазу'],
  expense:['Записать расход фарма','Записати витрату фарму','Record farm expense','Фарм шығысын жазу'],
  linked:['Операция будет привязана к этой сессии. Записывай только фактические, ещё не учтённые деньги.','Операцію буде прив’язано до цієї сесії. Записуй лише фактичні, ще не враховані гроші.','This transaction is linked to this session. Enter only actual money not already recorded.','Операция осы сессияға байланыстырылады. Тек нақты, әлі есептелмеген ақшаны жаз.'],
  finishManual:['Записанные доходы и расходы сохранятся. Можно завершить без дополнительной сверки. Укажи остаток только если все неучтённые изменения выбранного счёта относятся к этой работе.','Записані доходи й витрати збережуться. Можна завершити без додаткової звірки. Вкажи залишок лише якщо всі невраховані зміни рахунку належать цій роботі.','Recorded income and expenses are retained. Finish without reconciliation if desired. Enter the remaining balance only if all unrecorded changes belong to this job.','Жазылған кіріс пен шығын сақталады. Қосымша салыстырусыз аяқтауға болады. Қалдықты тек есептелмеген барлық өзгеріс осы жұмысқа қатысты болса енгіз.'],
  verifyJournal:['При включённом HUD проверь журнал перед ручной записью, чтобы не учесть выплату дважды.','За увімкненого HUD перевір журнал перед ручним записом, щоб не врахувати виплату двічі.','If HUD capture is enabled, check the journal before recording manually to avoid duplicates.','HUD қосылғанда төлемді екі рет есептемеу үшін қолмен жазар алдында журналды тексер.'],
  linkedQuick:['Относится к сессии','Належить до сесії','Linked to session','Сессияға байланысты'],
  resources:['Добыча и предметы','Здобич і предмети','Resources and items','Ресурстар мен заттар'],
  resourceLocal:['Ручные количества на этом компьютере. Это не деньги и не оценка стоимости.','Ручні кількості на цьому комп’ютері. Це не гроші й не оцінка вартості.','Manual counts on this computer. These are not money or estimated prices.','Осы компьютердегі қолмен енгізілген мөлшерлер. Бұл ақша немесе құн бағасы емес.'],
  resourceName:['Название предмета','Назва предмета','Item name','Заттың атауы'],
  resourceQty:['Количество','Кількість','Quantity','Саны'],
  resourceNameInvalid:['Название до 64 символов: буквы, цифры, пробелы, - _ . ( )','Назва до 64 символів: літери, цифри, пробіли, - _ . ( )','Name up to 64 characters: letters, digits, spaces, - _ . ( )','Атау 64 таңбаға дейін: әріптер, сандар, бос орындар, - _ . ( )'],
  hunterPending:['Отчётов ожидают подтверждения','Звітів очікують підтвердження','Reports awaiting confirmation','Растауды күткен есептер'],
  resourceAdd:['Прибавить','Додати','Add','Қосу'],
  resourceSubtract:['Вычесть','Відняти','Subtract','Азайту'],
  resourceClear:['Обнулить','Обнулити','Clear count','Нөлдеу'],
  resourceClearAsk:['Обнулить этот ручной счётчик? Денежные записи не изменятся.','Обнулити цей ручний лічильник? Грошові записи не зміняться.','Clear this manual counter? Financial records will not change.','Осы қолмен есептегішті нөлдеу керек пе? Ақша жазбалары өзгермейді.'],
  resourceNoData:['Пока нет записанных предметов.','Поки немає записаних предметів.','No recorded items yet.','Жазылған заттар әзірге жоқ.'],
  resourceLoading:['Загружаем счётчики…','Завантажуємо лічильники…','Loading counters…','Есептегіштер жүктелуде…'],
  resourceUnavailable:['Не удалось проверить счётчики. Обнови данные перед следующей записью.','Не вдалося перевірити лічильники. Онови дані перед наступним записом.','Could not verify counters. Refresh before recording again.','Есептегіштерді тексеру мүмкін болмады. Келесі жазба алдында жаңарт.'],
  resourceReadonly:['Счётчики сохранены только для просмотра.','Лічильники збережені лише для перегляду.','Counters are preserved for viewing only.','Есептегіштер тек көру үшін сақталған.'],
  resourceOpen:['Счётчики добычи','Лічильники здобичі','Resource counters','Ресурс есептегіштері'],
} as const;
type Word=keyof typeof words;
export function farmText(locale:Locale,key:Word){
  return words[key][locale==='uk'?1:locale==='en'?2:locale==='kk'?3:0];
}
export function farmJobGuidance(locale:Locale,job:string):string {
  const key=norm(job);
  const prefix=rewardEvent(locale,job);
  let guidance:string;
  switch(farmCapability(job).mode){
    case 'truck_report':guidance=farmText(locale,'truck');break;
    case 'hunter_report':guidance=farmText(locale,'hunter');break;
    case 'balance_only':guidance=farmText(locale,'balance');break;
    default:guidance=farmText(locale,direct.has(key)?'direct':sales.has(key)?'sales':mixed.has(key)?'mixed':'custom');
  }
  return [prefix,guidance].filter(Boolean).join(' ');
}
