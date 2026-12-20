import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { glass } from '@millkivey/liquid-glass';
import { Activity, ArrowDown, ArrowDownToLine, ArrowRight, BookOpen, Box, Check, ChevronRight, Clock3, ExternalLink, Github, Heart, LayoutDashboard, Monitor, ShieldCheck, Target, Trophy, Users, Wallet, Zap } from 'lucide-react';
import './style.css';

const repo='https://github.com/Sh1kami/NEXORA';
const releases=repo+'/releases';
const asset=(name:string)=>import.meta.env.BASE_URL+name;
const stableFile=(name:string)=>releases+'/latest/download/'+name;
type Release={tag_name:string;prerelease:boolean;draft:boolean;html_url:string;assets:{name:string;browser_download_url:string;download_count?:number}[]};
type CloudStats={registered:number;online:number;checked:number;window_seconds:number};
const cloudStatsUrl='https://script.google.com/macros/s/AKfycbwraQO7qSZgKQ3mALYxuSogJxFd8di7mVswyZKH_e9MuaGAmmrALc_19LkA6EcJNvas-Q/exec?stats=1';
const supportApi='https://nexora-ai.nexora-shikami.workers.dev/supporters';
const supportCopy={
  ru:{heading:'Спасибо за каждый шаг.',description:'NEXORA остаётся бесплатной. Здесь мы благодарим тех, кто помогает ей развиваться.',disabled:'Приём платежей пока не активирован.',empty:'Подтверждённых платежей пока нет.',unavailable:'Данные временно недоступны.',all:'За всё время',month:'За месяц',people:'поддержавших проект',recent:'Последняя поддержка',anonymous:'Анонимно',hidden:'Сумма скрыта'},
  uk:{heading:'Дякуємо за кожен крок.',description:'NEXORA залишається безплатною. Тут ми дякуємо тим, хто допомагає їй розвиватися.',disabled:'Приймання платежів поки не активовано.',empty:'Підтверджених платежів поки немає.',unavailable:'Дані тимчасово недоступні.',all:'За весь час',month:'За місяць',people:'підтримали проєкт',recent:'Остання підтримка',anonymous:'Анонімно',hidden:'Суму приховано'},
  en:{heading:'Every step counts.',description:'NEXORA remains free. This is where we thank the people who help it grow.',disabled:'Payments are not enabled yet.',empty:'No confirmed payments yet.',unavailable:'Information is temporarily unavailable.',all:'All time',month:'This month',people:'supporters',recent:'Recent support',anonymous:'Anonymous',hidden:'Amount hidden'},
};
type SupportEntry={name:string|null;amount:number|null;status?:string|null;founding?:boolean;anonymous:boolean};
type Hall={configured:boolean;providers:unknown[];count:number|null;leaders:SupportEntry[];recent:SupportEntry[]};

function Supporters(){
  const [language,setLanguage]=useState<keyof typeof supportCopy>(navigator.language.startsWith('uk')?'uk':navigator.language.startsWith('en')?'en':'ru');
  const [period,setPeriod]=useState('all');const [hall,setHall]=useState<Hall|null>(null);
  const t=supportCopy[language];
  useEffect(()=>{const controller=new AbortController();async function refresh(){try{const response=await fetch(supportApi+'?period='+period,{signal:controller.signal,cache:'no-store'});if(response.ok){const data=await response.json();if(Array.isArray(data.leaders)&&Array.isArray(data.recent)&&Array.isArray(data.providers))setHall(data);}}catch{}}void refresh();const timer=window.setInterval(refresh,60000);return()=>{controller.abort();window.clearInterval(timer);};},[period]);
  const amount=(value:number|null)=>value===null?t.hidden:new Intl.NumberFormat(language,{style:'currency',currency:'USD'}).format(value/100);
  return <section id="supporters" className="supporters-section"><div className="wrap support-layout"><div className="support-intro"><h2>{t.heading}</h2><p>{t.description}</p><div className="support-language" aria-label="Language">{(['ru','uk','en'] as const).map(item=><button className={language===item?'selected':''} key={item} onClick={()=>setLanguage(item)}>{item.toUpperCase()}</button>)}</div><p className="support-availability"><Heart size={20}/>{t.disabled}</p></div><div className="hall glass" data-optical><div className="hall-heading"><h3>NEXORA Hall of Fame</h3><div className="support-language"><button className={period==='all'?'selected':''} onClick={()=>setPeriod('all')}>{t.all}</button><button className={period==='month'?'selected':''} onClick={()=>setPeriod('month')}>{t.month}</button></div></div>{hall?.count!==null&&hall&&<p className="hall-count">{hall.count} {t.people}</p>}{hall?.leaders.length?<><div className="support-podium">{hall.leaders.slice(0,3).map((person,index)=><div className="support-place" key={index} data-place={index+1}><Trophy size={28}/><strong>{person.name??t.anonymous}</strong><p>{amount(person.amount)}</p><small>{person.status??''}{person.founding?' · Founding Supporter':''}</small></div>)}</div>{hall.leaders.slice(3).map((person,index)=><div className="support-row" key={index}><span>{index+4}. {person.name??t.anonymous}</span><span>{amount(person.amount)}</span></div>)}</>:<div className="hall-empty"><Heart size={44}/><p>{hall?.configured?t.empty:t.unavailable}</p></div>}{hall?.recent.length? <><h4>{t.recent}</h4>{hall.recent.map((person,index)=><div className="support-row" key={index}><span>{person.name??t.anonymous}</span><span>{amount(person.amount)}</span></div>)}</>:null}</div></div></section>;
}

function useReleases(){
  const [data,setData]=useState<Release[]>([]);
  useEffect(()=>{
    const ctrl=new AbortController();
    const timeout=window.setTimeout(()=>ctrl.abort(),6000);
    fetch('https://api.github.com/repos/Sh1kami/NEXORA/releases?per_page=100',{signal:ctrl.signal,cache:'no-cache'})
      .then(r=>{if(!r.ok)throw new Error('Unavailable');return r.json()})
      .then((rows:unknown)=>{if(Array.isArray(rows))setData(rows.filter((row:Release)=>!row.draft&&/^v\d+\.\d+\.\d+(?:-rc\.\d+)?$/.test(row.tag_name)))})
      .catch(()=>{}).finally(()=>window.clearTimeout(timeout));
    return ()=>{ctrl.abort();window.clearTimeout(timeout)};
  },[]);
  const downloads=data.length?data.flatMap(release=>release.assets).filter(file=>['Nexora.exe','Nexora-Setup.exe'].includes(file.name)||/^NEXORA-Portable-.*\.zip$/i.test(file.name)).reduce((sum,file)=>sum+(Number.isSafeInteger(file.download_count)?file.download_count!:0),0):null;
  return {stable:data.find(r=>!r.prerelease),preview:data.find(r=>r.prerelease),downloads};
}

function useCloudStats(){
  const [stats,setStats]=useState<CloudStats|null>(null);
  useEffect(()=>{
    let running=true;
    let controller:AbortController|null=null;
    async function refresh(){
      if(document.hidden)return;
      controller?.abort();controller=new AbortController();
      const request=controller;
      const timer=window.setTimeout(()=>request.abort(),10000);
      try{
        const response=await fetch(cloudStatsUrl,{signal:request.signal,cache:'no-store'});
        if(!response.ok)return;
        const value=await response.json();
        if(running&&value.ok&&[value.registered,value.online,value.checked,value.window_seconds].every(Number.isSafeInteger)&&value.online<=value.registered&&value.online>=0)setStats(value);
      }catch{}finally{window.clearTimeout(timer)}
    }
    void refresh();
    const timer=window.setInterval(refresh,60000);
    document.addEventListener('visibilitychange',refresh);
    return ()=>{running=false;controller?.abort();window.clearInterval(timer);document.removeEventListener('visibilitychange',refresh)};
  },[]);
  return stats;
}

function useOpticalGlass(){
  useEffect(()=>{
    const reduced=matchMedia('(prefers-reduced-motion: reduce)');
    const visible=new Set<HTMLElement>(),attached=new Set<HTMLElement>();
    const nodes=Array.from(document.querySelectorAll<HTMLElement>('[data-optical]'));
    function render(){
      for(const element of attached){if(document.hidden||reduced.matches||!visible.has(element)){glass.remove(element);attached.delete(element);}}
      if(document.hidden||reduced.matches)return;
      for(const element of visible){if(attached.has(element)||attached.size>=3)continue;
        glass(element,{tone:'dark',tint:'rgb(39 31 60 / .30)',bezel:22,depth:32,gap:12,ior:1.52,blur:6,shine:.65,glow:.12,shade:.16,profile:'round',canvas:false});
        attached.add(element);
      }
    }
    const observer=new IntersectionObserver(entries=>{for(const entry of entries){if(entry.isIntersecting)visible.add(entry.target as HTMLElement);else visible.delete(entry.target as HTMLElement);}render();},{threshold:.08});
    nodes.forEach(node=>observer.observe(node));
    document.addEventListener('visibilitychange',render);reduced.addEventListener('change',render);
    return()=>{observer.disconnect();document.removeEventListener('visibilitychange',render);reduced.removeEventListener('change',render);for(const element of attached)glass.remove(element);};
  },[]);
}

const demos=[
  {id:'simple',name:'Сегодня',desc:'Баланс, быстрые операции, главная цель и игровая сессия.',image:'simple.webp',icon:Wallet},
  {id:'dashboard',name:'Финансовый центр',desc:'Капитал, графики, счета и аналитика операций.',image:'dashboard.webp',icon:LayoutDashboard},
  {id:'goals',name:'Цели',desc:'Планируй покупки и следи за прогрессом.',image:'goals.webp',icon:Target},
  {id:'farm',name:'Фарм',desc:'Учитывай сессии, доходы и расходы по работам.',image:'farm.webp',icon:Clock3},
  {id:'rules',name:'Правовой центр',desc:'Офлайн-законы сервера и общие правила.',image:'rules.webp',icon:BookOpen},
  {id:'quick',name:'Быстрое меню',desc:'Операции и виджеты прямо во время игры.',image:'quick.webp',icon:Zap},
] as const;

function App(){
  useOpticalGlass();
  const {stable,preview,downloads}=useReleases();
  const stats=useCloudStats();
  const [active,setActive]=useState<(typeof demos)[number]['id']>('simple');
  const demo=demos.find(item=>item.id===active)!;
  const previewSetup=preview?.assets.find(file=>file.name==='Nexora-Setup.exe')?.browser_download_url;
  const previewPortable=preview?.assets.find(file=>file.name==='Nexora.exe')?.browser_download_url;
  return <>
    <a className="skip" href="#main">К содержанию</a>
    <header className="header wrap" id="top">
      <a className="brand" href="#top" aria-label="NEXORA, главная"><img src={asset('brand.png')} alt=""/><span>NEXORA</span></a>
      <nav aria-label="Разделы сайта"><a href="#demo">Возможности</a><a href="#download">Скачать</a><a className="support-link" href="#supporters"><Heart size={17}/> Поддержать</a><a className="github-link" href={repo}><Github size={19}/> GitHub</a></nav>
    </header>
    <main id="main">
      <section className="hero" data-enter>
        <div className="wrap hero-content">
          <div className="hero-copy">
            <h1>Каждый шаг.<br/><span>Каждый доллар.</span></h1>
            <p className="lead">Твой игровой баланс, цели, перекуп и фарм — в одном приложении NEXORA.</p>
            <div className="hero-actions"><a className="button primary" href="#download"><ArrowDownToLine size={19}/> Скачать для Windows</a><a className="button secondary" href="#demo">Посмотреть приложение <ArrowDown size={18}/></a></div>
            <div className="platform"><Monitor size={16}/> Windows x64 <span/> Бесплатно <span/> Офлайн-режим</div>
          </div>
          <div className="hero-visual" data-visual>
            <div className="app-frame glass neon-frame" data-optical><img src={asset('screens/dashboard.webp')} width="1280" height="800" alt="Расширенный финансовый центр NEXORA с графиком капитала и балансом" fetchPriority="high"/></div>
            <div className="hero-quick glass" data-optical><img src={asset('screens/quick.webp')} width="460" height="390" alt="Быстрое меню NEXORA для игры"/></div>
          </div>
          <div className="community-metrics" aria-label="Статистика NEXORA">
            <div><ArrowDownToLine size={22}/><span><strong>{downloads===null?'—':downloads.toLocaleString('ru-RU')}</strong><small>Скачиваний на GitHub</small></span></div>
            <div><Users size={22}/><span><strong>{stats?stats.registered.toLocaleString('ru-RU'):'—'}</strong><small>Облачных профилей</small></span></div>
            <div><Activity size={22}/><span><strong>{stats?stats.online.toLocaleString('ru-RU'):'—'}</strong><small>Онлайн за 5 минут</small></span></div>
          </div>
        </div>
      </section>
      <section className="demo-section" id="demo">
        <div className="wrap">
          <div className="section-heading"><h2>Твой игровой день.<br/><span>Всё под рукой.</span></h2><p>{demo.desc}</p></div>
          <div className="demo-shell">
            <div className="demo-menu" role="tablist" aria-label="Демонстрация приложения">
              {demos.map((item,index)=><button type="button" role="tab" id={'tab-'+item.id} tabIndex={item.id===active?0:-1} aria-selected={item.id===active} aria-controls="demo-panel" key={item.id} className={item.id===active?'selected':''} onClick={()=>setActive(item.id)} onKeyDown={event=>{const next=event.key==='ArrowDown'||event.key==='ArrowRight'?(index+1)%demos.length:event.key==='ArrowUp'||event.key==='ArrowLeft'?(index+demos.length-1)%demos.length:event.key==='Home'?0:event.key==='End'?demos.length-1:null;if(next!==null){event.preventDefault();setActive(demos[next].id);document.getElementById('tab-'+demos[next].id)?.focus()}}}><item.icon size={21}/><span><strong>{item.name}</strong><small>{item.desc}</small></span><ChevronRight size={18}/></button>)}
            </div>
            <div className={'demo-image glass'+(demo.id==='quick'?' compact-preview':'')} data-optical id="demo-panel" role="tabpanel" aria-labelledby={'tab-'+demo.id}><img key={demo.id} src={asset('screens/'+demo.image)} alt={'Экран NEXORA — '+demo.name} width={demo.id==='quick'?460:1280} height={demo.id==='quick'?390:800} loading="lazy"/></div>
          </div>
          <div className="benefits">
            <div><ShieldCheck size={24}/><strong>Твои данные</strong><p>SQLite на компьютере, облако по желанию.</p></div>
            <div><Box size={24}/><strong>Умный перекуп</strong><p>Партии, остатки и прибыль с комиссией.</p></div>
            <div><Target size={24}/><strong>Цели и сессии</strong><p>Планируй покупки и контролируй заработок.</p></div>
          </div>
        </div>
      </section>
      <section className="download-section" id="download">
        <div className="wrap download-wrap">
          <div className="download-copy"><img className="download-logo" src={asset('brand.png')} alt=""/><h2>Начни с NEXORA.</h2><p className="lead">Бесплатное приложение для Windows x64. Выбери установку или портативную версию.</p><div className="release-channel"><span className="status-light"/> Стабильный канал {stable?stable.tag_name.slice(1):''}</div></div>
          <div className="download-options glass neon-frame" data-optical>
            <a className="download-row" href={stableFile('Nexora-Setup.exe')}><span className="download-icon"><ArrowDownToLine size={25}/></span><span><strong>Установщик</strong><small>Windows x64 · Setup</small></span><ArrowRight size={22}/></a>
            <a className="download-row" href={stableFile('Nexora.exe')}><span className="download-icon"><Box size={25}/></span><span><strong>Портативная версия</strong><small>Windows x64 · Portable</small></span><ArrowRight size={22}/></a>
            <div className="download-note"><Check size={17}/> Файлы публикуются на GitHub с проверяемыми подписями.</div>
            <div className="preview"><span>Предварительная версия {preview?preview.tag_name.slice(1):''}</span><div className="preview-links">{previewSetup&&previewPortable?<><a href={previewSetup}>Setup <ArrowDownToLine size={15}/></a><a href={previewPortable}>Portable <ArrowDownToLine size={15}/></a></>:<a href={releases}>Все релизы <ExternalLink size={15}/></a>}</div></div>
          </div>
        </div>
      </section>
      <Supporters/>
    </main>
    <footer className="wrap footer"><a className="brand" href="#top"><img src={asset('brand.png')} alt=""/><span>NEXORA</span></a><p>© Shikami · Every step counts</p><a className="support-link" href="#supporters"><Heart size={18}/> Поддержать проект</a><a href={asset('privacy.html')}>Конфиденциальность</a><a href={repo}><Github size={19}/> Исходный код</a></footer>
  </>;
}

createRoot(document.getElementById('root')!).render(<StrictMode><App/></StrictMode>);
