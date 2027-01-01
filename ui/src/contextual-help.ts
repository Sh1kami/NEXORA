import type {Locale} from './i18n';
type Four=readonly [string,string,string,string];
const ix:Record<Locale,number>={ru:0,uk:1,en:2,kk:3};
export const helpEntries={
home:[1,['Здесь собраны итоговый баланс и быстрые действия. Открой нужный раздел для подробностей.','Тут підсумковий баланс і швидкі дії. Відкрий потрібний розділ для деталей.','See your balance and quick actions here. Open a section for details.','Мұнда жиынтық баланс пен жылдам әрекеттер бар. Толық ақпарат үшін бөлімді аш.']],
accounts:[1,['Проверь счета, общий остаток и сверяй записанные суммы с фактическими.','Перевір рахунки, загальний залишок і звіряй записані суми з фактичними.','Review accounts and reconcile recorded amounts with actual balances.','Шоттар мен қалдықты тексеріп, жазылған сомаларды нақты қалдықпен салыстыр.']],
history:[1,['Просматривай журнал операций и проверяй, как менялся баланс.','Переглядай журнал операцій і перевіряй зміни балансу.','Review transaction records and check how the balance changed.','Операциялар журналын қарап, баланс өзгерісін тексер.']],
income:[1,['Записывай полученные деньги и проверяй сохранённые поступления.','Записуй отримані гроші та перевіряй збережені надходження.','Record money received and review existing income records.','Алынған ақшаны жазып, сақталған кірістерді тексер.']],
expense:[1,['Записывай потраченные деньги и проверяй сохранённые расходы.','Записуй витрачені гроші та перевіряй збережені витрати.','Record money spent and review existing expense records.','Жұмсалған ақшаны жазып, сақталған шығындарды тексер.']],
analytics:[1,['Используй графики капитала и прибыли для оценки записанных финансов.','Використовуй графіки капіталу та прибутку для оцінки записаних фінансів.','Use capital and profit charts to review recorded finances.','Жазылған қаржыны бағалау үшін капитал мен пайда графиктерін қолдан.']],
goals:[1,['Выбери цель накопления и следи за её прогрессом.','Обери ціль накопичення та стеж за її прогресом.','Choose a savings goal and follow your progress.','Жинақ мақсатын таңдап, оның орындалуын бақыла.']],
trade:[1,['Учитывай покупки и продажи; проверяй записанные сделки и остатки.','Обліковуй купівлі й продажі; перевіряй записані угоди та залишки.','Track purchases and sales; review recorded deals and quantities.','Сатып алу мен сатуды есепке алып, мәмілелер мен қалдықтарды тексер.']],
vexora:[1,['Этот раздел доступен только при подтверждённом доступе. Здесь отображается анализ рынка и виртуальные сделки.','Розділ доступний лише за підтвердженого доступу. Тут аналіз ринку й віртуальні угоди.','This section requires confirmed access. It contains market analysis and virtual trades.','Бұл бөлім расталған рұқсатпен ғана ашылады. Мұнда нарық талдауы мен виртуалды мәмілелер бар.']],
stock:[1,['Просматривай товары и остаток на складе; отделяй партии от отдельных сделок.','Переглядай товари й залишок на складі; відокремлюй партії від окремих угод.','Review stock and distinguish batches from individual deals.','Қоймадағы тауар мен қалдықты қарап, партияларды жеке мәмілелерден ажырат.']],
farm:[1,['Отмечай рабочие сессии и проверяй записанное время и заработок.','Позначай робочі сесії та перевіряй записаний час і заробіток.','Record work sessions and review recorded time and earnings.','Жұмыс сессияларын белгілеп, жазылған уақыт пен табысты тексер.']],
assets:[1,['Веди учёт транспорта и другого имущества.','Веди облік транспорту та іншого майна.','Keep track of vehicles and other property.','Көлік пен басқа мүлікті есепке ал.']],
rentals:[1,['Проверяй договоры аренды и связанные с ними платежи.','Перевіряй договори оренди та пов’язані з ними платежі.','Review rental agreements and their associated payments.','Жалдау шарттары мен оларға қатысты төлемдерді тексер.']],
players:[1,['Просматривай только сведения, доступные в публичных профилях.','Переглядай лише відомості з відкритих профілів.','Browse information available in public player profiles.','Тек ашық ойыншы профильдеріндегі мәліметтерді қара.']],
rankings:[1,['Сравнивай доступные показатели в рейтингах игроков.','Порівнюй доступні показники в рейтингах гравців.','Compare available player ranking metrics.','Ойыншылар рейтингіндегі қолжетімді көрсеткіштерді салыстыр.']],
achievements:[1,['Просматривай свои достижения и прогресс.','Переглядай власні досягнення й прогрес.','Review your milestones and progress.','Жетістіктерің мен ілгерілеуіңді қара.']],
supporters:[1,['Здесь можно узнать о способах поддержки проекта, если раздел доступен.','Тут можна дізнатись про способи підтримки проєкту, якщо розділ доступний.','Learn about supporting the project when this section is available.','Бөлім қолжетімді болса, жобаны қолдау жолдарын біл.']],
legal:[1,['Выбирай соответствующий сервер и проверяй правила и законы GTA RP.','Обирай відповідний сервер і перевіряй правила та закони GTA RP.','Select the relevant server and review GTA RP rules and laws.','Тиісті серверді таңдап, GTA RP ережелері мен заңдарын тексер.']],
assistant:[1,['Задавай вопросы по игре. Перепроверяй важные ответы по официальным источникам.','Став запитання про гру. Важливі відповіді звіряй з офіційними джерелами.','Ask questions about the game. Verify important answers against official sources.','Ойын туралы сұрақ қой. Маңызды жауаптарды ресми дереккөздермен тексер.']],
profile:[1,['Проверяй состояние аккаунта и синхронизации в этом разделе.','Перевіряй стан акаунта й синхронізації в цьому розділі.','Review account and sync status in this section.','Осы бөлімде аккаунт пен синхрондау күйін тексер.']],
about:[1,['Здесь указана версия приложения и доступны ссылки на помощь.','Тут вказано версію застосунку й доступні посилання на допомогу.','Find the app version and help links here.','Қосымша нұсқасы мен көмек сілтемелері осында.']],
widgets:[1,['Настраивай виджеты. Подсказки разделов появляются только в основном окне.','Налаштовуй віджети. Підказки розділів з’являються лише в основному вікні.','Configure widgets. Section tips appear only in the main window.','Виджеттерді бапта. Бөлім кеңестері тек негізгі терезеде көрсетіледі.']],
settings:[1,['Изменяй внешний вид и параметры приложения.','Змінюй вигляд і параметри застосунку.','Adjust appearance and app preferences.','Қосымша көрінісі мен параметрлерін өзгерт.']],
more:[1,['Открой остальные разделы, которые не вынесены в простую навигацию.','Відкрий інші розділи, яких немає в простій навігації.','Find sections not shown in the simple navigation.','Қарапайым навигацияда жоқ басқа бөлімдерді аш.']]
} as const satisfies Record<string,readonly [number,Four]>;
export type HelpRoute=keyof typeof helpEntries;
export function getHelp(route:string,locale:Locale){
  if(!Object.hasOwn(helpEntries,route))return null;
  const [revision,detail]=helpEntries[route as HelpRoute];
  return {route:route as HelpRoute,revision,detail:detail[ix[locale]??0]};
}
export const helpLabels={
ru:['О разделе','Подробнее','Закрыть подсказку','Открыть справку'],
uk:['Про розділ','Докладніше','Закрити підказку','Відкрити довідку'],
en:['About this section','Learn more','Dismiss tip','Open section help'],
kk:['Бөлім туралы','Толығырақ','Кеңесті жабу','Бөлім анықтамасын ашу']
} as const;
const key='nexora.context-help.v1';
export type StorageLike=Pick<Storage,'getItem'|'setItem'>;
export function readSeen(storage:StorageLike):Partial<Record<HelpRoute,number>> {
 try{
  const raw=storage.getItem(key);
  if(!raw||raw.length>4096)return {};
  const value:unknown=JSON.parse(raw);
  if(!value||typeof value!=='object'||Array.isArray(value))return {};
  const result:Partial<Record<HelpRoute,number>>={};
  for(const route of Object.keys(helpEntries) as HelpRoute[]){
   const revision=(value as Record<string,unknown>)[route];
   if(typeof revision==='number'&&Number.isSafeInteger(revision)&&revision>0&&revision<=1000000)result[route]=revision;
  }return result;
 }catch{return {};}
}
/** No storage means no automatic hint: fail quiet rather than repeat on every launch. */
export function claimHint(storage:StorageLike,route:string):boolean{
 const entry=getHelp(route,'en');if(!entry)return false;
 try{
   const seen=readSeen(storage);
   if((seen[entry.route]??0)>=entry.revision)return false;
   seen[entry.route]=entry.revision;
   storage.setItem(key,JSON.stringify(seen));
   return true;
 }catch{return false;}
}

export const betaLabels={
ru:['Бета-версия','Возможны ошибки и нестабильная работа. В конце бета-теста планируется очистка тестовых записей; важные данные сохраняйте отдельно. Если нашли ошибку, откройте Issues и опишите шаги, версию и ожидаемый результат. Не прикладывайте секреты.','Сообщить об ошибке'],
uk:['Бета-версія','Можливі помилки й нестабільна робота. Наприкінці бета-тесту заплановано очищення тестових записів; важливі дані зберігайте окремо. Якщо знайшли помилку, відкрийте Issues та опишіть кроки, версію й очікуваний результат. Не додавайте секрети.','Повідомити про помилку'],
en:['Beta version','Errors and instability are possible. Test records are planned to be cleared at the end of beta; keep important data separately. Open Issues to report an error with steps, version, and expected result. Do not attach secrets.','Report a bug'],
kk:['Бета нұсқа','Қателер және тұрақсыз жұмыс болуы мүмкін. Бета сынағы соңында сынақ жазбаларын тазалау жоспарланған; маңызды деректі бөлек сақта. Қатені хабарлау үшін Issues ашып, қадамдарды, нұсқаны және күтілетін нәтижені сипатта. Құпияны тіркеме.','Қате туралы хабарлау']
} as const;
export const isBetaVersion=(version:string)=>/^\d+\.\d+\.\d+-(?:alpha|beta|rc)(?:[.\-][0-9A-Za-z.\-]+)?(?:\+[0-9A-Za-z.\-]+)?$/i.test(version);
const betaKey='nexora.beta-notice.v1';
export const localDay=(d:Date)=>[d.getFullYear(),String(d.getMonth()+1).padStart(2,'0'),String(d.getDate()).padStart(2,'0')].join('-');
export function betaDue(storage:StorageLike,date:Date):boolean{
 try{return storage.getItem(betaKey)!==localDay(date);}catch{return false;}
}
export function claimBetaDay(storage:StorageLike,date:Date):boolean{
 try{if(!betaDue(storage,date))return false;storage.setItem(betaKey,localDay(date));return true;}catch{return false;}
}
