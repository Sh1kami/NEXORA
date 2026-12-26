import {amount,money,type Money} from './api';
import {localeTag,type Locale} from './i18n';

type Four=[string,string,string,string];
const index:Record<Locale,number>={ru:0,uk:1,en:2,kk:3};
const pick=(locale:Locale,text:Four)=>text[index[locale]];
export const achievementText=(locale:Locale,key:'unlocked'|'locked'|'current'|'target'|'details'|'notices'|'noticeHint'|'achievement')=>pick(locale,{
  unlocked:['Достижение открыто','Досягнення відкрито','Achievement unlocked','Жетістік ашылды'],
  locked:['В процессе','У процесі','In progress','Орындалуда'],
  current:['Текущий результат','Поточний результат','Current progress','Ағымдағы нәтиже'],
  target:['Условие достижения','Умова досягнення','Achievement target','Жетістік шарты'],
  details:['Подробнее','Докладніше','View details','Толығырақ'],
  notices:['Уведомления о достижениях','Сповіщення про досягнення','Achievement notifications','Жетістік хабарландырулары'],
  noticeHint:['Новое достижение появится на мониторе GTA на 20 секунд. В эксклюзивном полноэкранном режиме окно может быть скрыто игрой.','Нове досягнення з’явиться на моніторі GTA на 20 секунд. В ексклюзивному повноекранному режимі гра може приховати вікно.','New milestones appear on the GTA monitor for 20 seconds. Exclusive fullscreen games may cover the notification.','Жаңа жетістік GTA мониторында 20 секунд көрінеді. Эксклюзивті толық экран режимінде ойын терезені жасыруы мүмкін.'],
  achievement:['Достижение','Досягнення','Achievement','Жетістік'],
}[key] as Four);

export type AchievementUnit='money'|'time'|'count';
type Info={title:string;description:string;unit:AchievementUnit};
export function achievementInfo(id:string|undefined,locale:Locale):Info|null{
  const match=id?.match(/^(capital|farm-session|farm-hours|farm-profit|trade-profitable|trade-count|trade-profit|goal-count|goal-expensive)-(\d+)$/);
  if(!match)return null;
  const [,kind,num]=match,n=Number(num);
  const allowed:Record<string,number[]>={capital:[1,5,10,25,50,100],'farm-session':[1],'farm-hours':[10,50,100,500],'farm-profit':[1],'trade-profitable':[1],'trade-count':[10,50,100],'trade-profit':[1,10],'goal-count':[1,5,10],'goal-expensive':[1]};
  if(!allowed[kind]?.includes(n))return null;
  let title:Four,description:Four,unit:AchievementUnit='count';
  switch(kind){
    case 'capital':
      title=[`Капитал ${n} млн`,`Капітал ${n} млн`,`Capital ${n}m`,`Капитал ${n} млн`];
      description=['Достигни указанного общего капитала по активным счетам.','Досягніть зазначеного загального капіталу за активними рахунками.','Reach this total capital across active accounts.','Белсенді шоттар бойынша көрсетілген жалпы капиталға жетіңіз.'];unit='money';break;
    case 'farm-session':
      title=['Первая завершённая сессия','Перша завершена сесія','First completed session','Алғашқы аяқталған сессия'];
      description=['Заверши первую сессию фарма. Отменённые и незавершённые сессии не учитываются.','Завершіть першу сесію фарму. Скасовані та незавершені сесії не враховуються.','Finish your first farming session. Cancelled and unfinished sessions do not count.','Алғашқы фарм сессиясын аяқтаңыз. Болдырылмаған және аяқталмаған сессиялар есептелмейді.'];break;
    case 'farm-hours':
      title=[`${n} часов активного фарма`,`${n} годин активного фарму`,`${n} active farming hours`,`${n} сағат белсенді фарм`];
      description=['Накопи указанное активное время в завершённых сессиях фарма.','Накопичіть зазначений активний час у завершених сесіях фарму.','Accumulate the specified active time in finished farming sessions.','Аяқталған фарм сессияларында көрсетілген белсенді уақытты жинаңыз.'];unit='time';break;
    case 'farm-profit':
      title=['Миллион фармом','Мільйон фармом','A million from farming','Фармнан миллион'];
      description=['Получи миллион чистой прибыли в завершённых сессиях фарма с учётом расходов.','Отримайте мільйон чистого прибутку в завершених сесіях фарму з урахуванням витрат.','Earn a million in net profit from completed farming sessions after expenses.','Аяқталған фарм сессияларынан шығындарды шегеріп, миллион таза пайда табыңыз.'];unit='money';break;
    case 'trade-profitable':
      title=['Первая прибыльная сделка','Перша прибуткова угода','First profitable trade','Алғашқы пайдалы мәміле'];
      description=['Заверши продажу товара с положительной чистой прибылью.','Завершіть продаж товару з додатним чистим прибутком.','Complete a sale with positive net profit.','Оң таза пайдасы бар сатуды аяқтаңыз.'];break;
    case 'trade-count':
      title=[`${n} завершённых сделок`,`${n} завершених угод`,`${n} completed trades`,`${n} аяқталған мәміле`];
      description=['Заверши указанное количество сделок перепродажи.','Завершіть зазначену кількість угод перепродажу.','Complete the specified number of resale trades.','Көрсетілген қайта сату мәмілелерін аяқтаңыз.'];break;
    case 'trade-profit':
      title=[`${n} млн чистой прибыли`,`${n} млн чистого прибутку`,`${n}m net trading profit`,`${n} млн таза пайда`];
      description=['Получи указанную чистую прибыль от перепродажи с учётом расходов и убытков.','Отримайте зазначений чистий прибуток від перепродажу з урахуванням витрат і збитків.','Earn the specified net resale profit after expenses and losses.','Шығындар мен залалдарды шегеріп, көрсетілген қайта сату пайдасын табыңыз.'];unit='money';break;
    case 'goal-count':
      title=[`Куплено целей: ${n}`,`Куплено цілей: ${n}`,`Purchased goals: ${n}`,`Сатып алынған мақсат: ${n}`];
      description=['Отметь указанное количество целей как купленные.','Позначте зазначену кількість цілей як придбані.','Mark the specified number of goals as purchased.','Көрсетілген мақсаттарды сатып алынған деп белгілеңіз.'];break;
    default:
      title=['Цель дороже 10 млн','Ціль дорожче 10 млн','Goal worth over 10m','10 млн-нан қымбат мақсат'];
      description=['Купи цель стоимостью строго больше десяти миллионов.','Придбайте ціль вартістю строго понад десять мільйонів.','Purchase a goal worth strictly more than ten million.','Құны он миллионнан қатаң артық мақсатты сатып алыңыз.'];
  }
  return {title:pick(locale,title),description:pick(locale,description),unit};
}
export function achievementValue(value:Money,unit:AchievementUnit,locale:Locale):string{
  if(unit==='money')return money(value,localeTag[locale]);
  const total=amount(value);
  if(unit==='count')return new Intl.NumberFormat(localeTag[locale]).format(total);
  const seconds=total<0n?0n:total;
  return [seconds/3600n,(seconds/60n)%60n,seconds%60n].map(v=>String(v).padStart(2,'0')).join(':');
}
