import { useState } from 'react';
import { ArrowUpRight, Github, Heart, LockKeyhole, ShieldCheck, Trophy } from 'lucide-react';
import { repo, useSupportHall } from './services';
import { locales, type Language } from './i18n';

const copy={
  ru:{
    hallTitle:'Зал славы',hallOverline:'СООБЩЕСТВО NEXORA',eyebrow:'СООБЩЕСТВО',heading:'Проект, который\nмы строим вместе.',
    description:'NEXORA остаётся бесплатной. Здесь мы благодарим тех, кто помогает ей развиваться.',
    disabled:'Приём платежей пока не активирован.',configured:'В зале отображается только подтверждённая поддержка.',
    empty:'Подтверждённых платежей пока нет.',unavailable:'Данные временно недоступны. Проверьте позже.',
    loading:'Загружаем подтверждённые данные…',all:'За всё время',month:'За месяц',
    people:'поддержавших проект',recent:'Последняя поддержка',anonymous:'Анонимно',hidden:'Сумма скрыта',
    founding:'У истоков проекта',language:'Язык зала славы',period:'Период поддержки',
    supportTitle:'Помоги NEXORA стать лучше',supportBody:'Любая помощь добровольна. Она не требуется для доступа к базовым функциям.',
    paymentPending:'Платежи появятся после подтверждения и подключения платёжного сервиса.',
    paymentUnavailable:'Способы оплаты сейчас недоступны.',paymentLoading:'Проверяем способы поддержки…',
    supportMoney:'Поддержать деньгами',supportVia:'Поддержать через',github:'Помочь на GitHub',
    privacy:'Оплата проходит на официальной странице провайдера. NEXORA не принимает данные банковской карты.',
    donationMethods:'Способы поддержки',pendingEligibility:'Требуется допуск сервиса',pendingSetup:'Не подключено',activeMethod:'Доступно',crypto:'Криптовалюта',pendingReview:'Требуется проверка',regional:'Доступность оплаты зависит от страны и условий сервиса.',
    recognition:'В зале славы — только подтверждённая поддержка с согласием на публикацию.',
  },
  uk:{
    hallTitle:'Зала слави',hallOverline:'СПІЛЬНОТА NEXORA',eyebrow:'СПІЛЬНОТА',heading:'Проєкт, який\nми будуємо разом.',
    description:'NEXORA залишається безплатною. Тут ми дякуємо тим, хто допомагає їй розвиватися.',
    disabled:'Приймання платежів поки не активовано.',configured:'У залі відображається лише підтверджена підтримка.',
    empty:'Підтверджених платежів поки немає.',unavailable:'Дані тимчасово недоступні. Перевірте пізніше.',
    loading:'Завантажуємо підтверджені дані…',all:'За весь час',month:'За місяць',
    people:'підтримали проєкт',recent:'Остання підтримка',anonymous:'Анонімно',hidden:'Суму приховано',
    founding:'Біля витоків проєкту',language:'Мова зали слави',period:'Період підтримки',
    supportTitle:'Допоможи NEXORA стати кращою',supportBody:'Будь-яка допомога добровільна. Вона не потрібна для доступу до базових функцій.',
    paymentPending:'Платежі з’являться після підтвердження та підключення платіжного сервісу.',
    paymentUnavailable:'Способи оплати наразі недоступні.',paymentLoading:'Перевіряємо способи підтримки…',
    supportMoney:'Підтримати грошима',supportVia:'Підтримати через',github:'Допомогти на GitHub',
    privacy:'Оплата відбувається на офіційній сторінці провайдера. NEXORA не приймає дані банківської картки.',
    donationMethods:'Способи підтримки',pendingEligibility:'Потрібен дозвіл сервісу',pendingSetup:'Не підключено',activeMethod:'Доступно',crypto:'Криптовалюта',pendingReview:'Потрібна перевірка',regional:'Доступність оплати залежить від країни й умов сервісу.',
    recognition:'У залі слави — лише підтверджена підтримка зі згодою на публікацію.',
  },
  en:{
    hallTitle:'Hall of Fame',hallOverline:'NEXORA COMMUNITY',eyebrow:'COMMUNITY',heading:'A project we\nbuild together.',
    description:'NEXORA remains free. This is where we thank the people who help it grow.',
    disabled:'Payments are not enabled yet.',configured:'Only confirmed support appears in the hall.',
    empty:'No confirmed payments yet.',unavailable:'Information is temporarily unavailable. Check back later.',
    loading:'Loading confirmed support…',all:'All time',month:'This month',
    people:'supporters',recent:'Recent support',anonymous:'Anonymous',hidden:'Amount hidden',
    founding:'Founding Supporter',language:'Hall of fame language',period:'Support period',
    supportTitle:'Help NEXORA get better',supportBody:'Support is voluntary and is not required for basic features.',
    paymentPending:'Payments will become available after an approved payment service is connected.',
    paymentUnavailable:'Payment options are currently unavailable.',paymentLoading:'Checking support options…',
    supportMoney:'Donate',supportVia:'Support via',github:'Help on GitHub',
    privacy:'Payments take place on the provider’s official page. NEXORA does not collect bank card details.',
    donationMethods:'Ways to support',pendingEligibility:'Provider approval needed',pendingSetup:'Not connected',activeMethod:'Available',crypto:'Cryptocurrency',pendingReview:'Review required',regional:'Payment availability depends on country and provider terms.',
    recognition:'The hall shows only verified support with consent to publication.',
  },
};
export function Supporters({language}:{language:Language}){
  const [period,setPeriod]=useState<'all'|'month'>('all');
  const {hall,state}=useSupportHall(period);
  const t=copy[language];
  const amount=(value:number|null)=>value===null?t.hidden:new Intl.NumberFormat(locales[language],{style:'currency',currency:'USD'}).format(value/100);
  const availability=state==='loading'?t.loading:state==='unavailable'?t.unavailable:hall?.configured?t.configured:t.disabled;
  const providers=state==='ready'&&hall?.configured?hall.providers:[];
  // Donatello and Ko-fi remain pending until the backend exposes a verified
  // checkout after explicit provider eligibility/approval. Crypto is disabled.
  const channels=[
    {name:'Donatello',status:providers.some(p=>p.id==='donatello')?t.activeMethod:t.pendingEligibility,enabled:providers.some(p=>p.id==='donatello')},
    {name:'Ko-fi',status:providers.some(p=>p.id==='kofi')?t.activeMethod:t.pendingSetup,enabled:providers.some(p=>p.id==='kofi')},
    {name:t.crypto,status:t.pendingReview,enabled:false},
  ];
  const paymentNote=state==='loading'?t.paymentLoading:state==='unavailable'?t.paymentUnavailable:t.paymentPending;
  return <section id="supporters" className="supporters-section section" lang={language}>
    <div className="wrap support-layout">
      <div className="support-intro" data-reveal>
        <div className="eyebrow"><span className="label-mark"><Heart size={15}/></span>{t.eyebrow}</div>
        <h2>{t.heading}</h2>
        <p>{t.description}</p>
        <div className="support-ways" data-glow>
          <div className="support-ways-heading"><div className="support-ways-icon"><Heart size={22}/></div><div><h3>{t.supportTitle}</h3><p>{t.supportBody}</p></div></div>
          <div className="provider-buttons">
            {providers.length?providers.map(provider=>
              <a className="button primary" key={provider.id} href={provider.url} target="_blank" rel="noopener noreferrer">
                <Heart size={16}/>{t.supportVia} {provider.label}<ArrowUpRight size={15}/>
              </a>
            ):<button type="button" disabled className="button support-locked" aria-describedby="payment-status"><LockKeyhole size={16}/>{t.supportMoney}</button>}
            <a className="button secondary" href={repo}><Github size={17}/>{t.github}<ArrowUpRight size={15}/></a>
          </div>
          <p id="payment-status" className="payment-note" role="status">{providers.length?t.privacy:paymentNote}</p>
          <div className="method-status-panel" aria-label={t.donationMethods}>
            {channels.map(channel=><div className="method-status" key={channel.name}><span>{channel.name}</span><small className={channel.enabled?'method-enabled':''}>{channel.status}</small></div>)}
          </div>
          <p className="payment-region">{t.regional}</p>
        </div>

        <div className="support-status"><Heart size={18}/><p>{availability}</p></div>
      </div>
      <div className="hall surface" data-optical data-reveal>
        <div className="hall-heading">
          <div><span className="overline">{t.hallOverline}</span><h3>{t.hallTitle}</h3></div>
          <div className="segmented hall-periods" role="group" aria-label={t.period}><button type="button" aria-pressed={period==='all'} className={period==='all'?'selected':''} onClick={()=>setPeriod('all')}>{t.all}</button><button type="button" aria-pressed={period==='month'} className={period==='month'?'selected':''} onClick={()=>setPeriod('month')}>{t.month}</button></div>
        </div>
        {hall?.count!==null&&hall&&<p className="hall-count"><strong>{hall.count.toLocaleString(locales[language])}</strong> {t.people}</p>}
        {hall?.leaders.length?<><div className="support-podium">{hall.leaders.slice(0,3).map((person,index)=><div className="support-place" key={index} data-place={index+1}><span className="rank">0{index+1}</span><Trophy size={26}/><strong>{person.name??t.anonymous}</strong><p>{amount(person.amount)}</p>{(person.status||person.founding)&&<small>{[person.status,person.founding?t.founding:null].filter(Boolean).join(' · ')}</small>}</div>)}</div>{hall.leaders.slice(3).map((person,index)=><div className="support-row" key={index}><span>{index+4}. {person.name??t.anonymous}</span><span>{amount(person.amount)}</span></div>)}</>:<div className="hall-empty" role="status"><div className="heart-emblem"><Heart size={32}/></div><p>{state==='loading'?t.loading:state==='unavailable'?t.unavailable:hall?.configured?t.empty:t.disabled}</p></div>}
        {hall?.recent.length? <><h4>{t.recent}</h4>{hall.recent.map((person,index)=><div className="support-row" key={index}><span>{person.name??t.anonymous}</span><span>{amount(person.amount)}</span></div>)}</>:null}
        <div className="hall-footnote"><ShieldCheck size={15}/><span>{t.recognition}</span></div>
      </div>
    </div>
  </section>
}
