import { useState } from 'react';
import { Heart, Trophy } from 'lucide-react';
import { useSupportHall } from './services';

const copy={
  ru:{eyebrow:'СООБЩЕСТВО',heading:'Проект, который\nмы строим вместе.',description:'NEXORA остаётся бесплатной. Здесь мы благодарим тех, кто помогает ей развиваться.',disabled:'Приём платежей пока не активирован.',configured:'В зале отображается только подтверждённая поддержка.',empty:'Подтверждённых платежей пока нет.',unavailable:'Данные временно недоступны. Проверьте позже.',loading:'Загружаем подтверждённые данные…',all:'За всё время',month:'За месяц',people:'поддержавших проект',recent:'Последняя поддержка',anonymous:'Анонимно',hidden:'Сумма скрыта',founding:'У истоков проекта',language:'Язык зала славы',period:'Период поддержки'},
  uk:{eyebrow:'СПІЛЬНОТА',heading:'Проєкт, який\nми будуємо разом.',description:'NEXORA залишається безплатною. Тут ми дякуємо тим, хто допомагає їй розвиватися.',disabled:'Приймання платежів поки не активовано.',configured:'У залі відображається лише підтверджена підтримка.',empty:'Підтверджених платежів поки немає.',unavailable:'Дані тимчасово недоступні. Перевірте пізніше.',loading:'Завантажуємо підтверджені дані…',all:'За весь час',month:'За місяць',people:'підтримали проєкт',recent:'Остання підтримка',anonymous:'Анонімно',hidden:'Суму приховано',founding:'Біля витоків проєкту',language:'Мова зали слави',period:'Період підтримки'},
  en:{eyebrow:'COMMUNITY',heading:'A project we\nbuild together.',description:'NEXORA remains free. This is where we thank the people who help it grow.',disabled:'Payments are not enabled yet.',configured:'Only confirmed support appears in the hall.',empty:'No confirmed payments yet.',unavailable:'Information is temporarily unavailable. Check back later.',loading:'Loading confirmed support…',all:'All time',month:'This month',people:'supporters',recent:'Recent support',anonymous:'Anonymous',hidden:'Amount hidden',founding:'Founding Supporter',language:'Hall of fame language',period:'Support period'},
};
type Language=keyof typeof copy;
export function Supporters(){
  const [language,setLanguage]=useState<Language>(navigator.language.startsWith('uk')?'uk':navigator.language.startsWith('en')?'en':'ru');
  const [period,setPeriod]=useState<'all'|'month'>('all');
  const {hall,state}=useSupportHall(period);
  const t=copy[language];
  const amount=(value:number|null)=>value===null?t.hidden:new Intl.NumberFormat(language,{style:'currency',currency:'USD'}).format(value/100);
  const availability=state==='loading'?t.loading:state==='unavailable'?t.unavailable:hall?.configured?t.configured:t.disabled;
  return <section id="supporters" className="supporters-section section" lang={language}>
    <div className="wrap support-layout">
      <div className="support-intro">
        <div className="eyebrow"><span className="label-mark"><Heart size={15}/></span>{t.eyebrow}</div>
        <h2>{t.heading}</h2>
        <p>{t.description}</p>
        <div className="segmented language-selector" role="group" aria-label={t.language}>{(['ru','uk','en'] as const).map(item=><button type="button" aria-pressed={language===item} className={language===item?'selected':''} key={item} onClick={()=>setLanguage(item)}>{item.toUpperCase()}</button>)}</div>
        <div className="support-status"><Heart size={18}/><p>{availability}</p></div>
      </div>
      <div className="hall surface" data-optical>
        <div className="hall-heading">
          <div><span className="overline">NEXORA COMMUNITY</span><h3>Hall of Fame</h3></div>
          <div className="segmented hall-periods" role="group" aria-label={t.period}><button type="button" aria-pressed={period==='all'} className={period==='all'?'selected':''} onClick={()=>setPeriod('all')}>{t.all}</button><button type="button" aria-pressed={period==='month'} className={period==='month'?'selected':''} onClick={()=>setPeriod('month')}>{t.month}</button></div>
        </div>
        {hall?.count!==null&&hall&&<p className="hall-count"><strong>{hall.count.toLocaleString(language)}</strong> {t.people}</p>}
        {hall?.leaders.length?<><div className="support-podium">{hall.leaders.slice(0,3).map((person,index)=><div className="support-place" key={index} data-place={index+1}><span className="rank">0{index+1}</span><Trophy size={26}/><strong>{person.name??t.anonymous}</strong><p>{amount(person.amount)}</p>{(person.status||person.founding)&&<small>{[person.status,person.founding?t.founding:null].filter(Boolean).join(' · ')}</small>}</div>)}</div>{hall.leaders.slice(3).map((person,index)=><div className="support-row" key={index}><span>{index+4}. {person.name??t.anonymous}</span><span>{amount(person.amount)}</span></div>)}</>:<div className="hall-empty" role="status"><div className="heart-emblem"><Heart size={32}/></div><p>{state==='loading'?t.loading:state==='unavailable'?t.unavailable:hall?.configured?t.empty:t.disabled}</p></div>}
        {hall?.recent.length? <><h4>{t.recent}</h4>{hall.recent.map((person,index)=><div className="support-row" key={index}><span>{person.name??t.anonymous}</span><span>{amount(person.amount)}</span></div>)}</>:null}
      </div>
    </div>
  </section>
}
