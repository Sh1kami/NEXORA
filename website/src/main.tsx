import { StrictMode, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Activity, ArrowDown, ArrowDownToLine, ArrowRight, BookOpen, Box, Check, ChevronRight, Clock3, ExternalLink, Github, Heart, LayoutDashboard, Monitor, ShieldCheck, Target, Users, Wallet, X, Zap } from 'lucide-react';
import './style.css';

const repo='https://github.com/Sh1kami/NEXORA';
const releases=repo+'/releases';
const asset=(name:string)=>import.meta.env.BASE_URL+name;
const stableFile=(name:string)=>releases+'/latest/download/'+name;
type Release={tag_name:string;prerelease:boolean;draft:boolean;html_url:string;assets:{name:string;browser_download_url:string;download_count?:number}[]};
type CloudStats={registered:number;online:number;checked:number;window_seconds:number};
const cloudStatsUrl='https://script.google.com/macros/s/AKfycbwraQO7qSZgKQ3mALYxuSogJxFd8di7mVswyZKH_e9MuaGAmmrALc_19LkA6EcJNvas-Q/exec?stats=1';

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

const demos=[
  {id:'simple',name:'Сегодня',desc:'Баланс, быстрые операции, главная цель и игровая сессия.',image:'simple.webp',icon:Wallet},
  {id:'dashboard',name:'Финансовый центр',desc:'Капитал, графики, счета и аналитика операций.',image:'dashboard.webp',icon:LayoutDashboard},
  {id:'goals',name:'Цели',desc:'Планируй покупки и следи за прогрессом.',image:'goals.webp',icon:Target},
  {id:'farm',name:'Фарм',desc:'Учитывай сессии, доходы и расходы по работам.',image:'farm.webp',icon:Clock3},
  {id:'rules',name:'Правовой центр',desc:'Офлайн-законы сервера и общие правила.',image:'rules.webp',icon:BookOpen},
  {id:'quick',name:'Быстрое меню',desc:'Операции и виджеты прямо во время игры.',image:'quick.webp',icon:Zap},
] as const;

function App(){
  const {stable,preview,downloads}=useReleases();
  const stats=useCloudStats();
  const support=useRef<HTMLDialogElement>(null);
  const [active,setActive]=useState<(typeof demos)[number]['id']>('simple');
  const demo=demos.find(item=>item.id===active)!;
  const previewSetup=preview?.assets.find(file=>file.name==='Nexora-Setup.exe')?.browser_download_url;
  const previewPortable=preview?.assets.find(file=>file.name==='Nexora.exe')?.browser_download_url;
  return <>
    <a className="skip" href="#main">К содержанию</a>
    <header className="header wrap" id="top">
      <a className="brand" href="#top" aria-label="NEXORA, главная"><img src={asset('brand.png')} alt=""/><span>NEXORA</span></a>
      <nav aria-label="Разделы сайта"><a href="#demo">Возможности</a><a href="#download">Скачать</a><button className="support-link" onClick={()=>support.current?.showModal()}><Heart size={17}/> Поддержать</button><a className="github-link" href={repo}><Github size={19}/> GitHub</a></nav>
    </header>
    <main id="main">
      <section className="hero" data-enter>
        <div className="wrap hero-content">
          <div className="hero-copy">
            <p className="eyebrow"><span className="status-light"/> Every step counts.</p>
            <h1>Твои финансы <span>в Majestic RP.</span></h1>
            <p className="lead">Твой игровой баланс, цели, перекуп и фарм — в одном приложении NEXORA.</p>
            <div className="hero-actions"><a className="button primary" href="#download"><ArrowDownToLine size={19}/> Скачать для Windows</a><a className="button secondary" href="#demo">Посмотреть приложение <ArrowDown size={18}/></a></div>
            <div className="platform"><Monitor size={16}/> Windows x64 <span/> Бесплатно <span/> Офлайн-режим</div>
          </div>
          <div className="hero-visual" data-visual>
            <div className="app-frame glass neon-frame"><img src={asset('screens/dashboard.webp')} width="1280" height="800" alt="Расширенный финансовый центр NEXORA с графиком капитала и балансом" fetchPriority="high"/></div>
          </div>
          <div className="community-metrics glass" aria-label="Статистика NEXORA">
            <div><ArrowDownToLine size={22}/><span><strong>{downloads===null?'—':downloads.toLocaleString('ru-RU')}</strong><small>Скачиваний на GitHub</small></span></div>
            <div><Users size={22}/><span><strong>{stats?stats.registered.toLocaleString('ru-RU'):'—'}</strong><small>Облачных профилей</small></span></div>
            <div><Activity size={22}/><span><strong>{stats?stats.online.toLocaleString('ru-RU'):'—'}</strong><small>Онлайн за 5 минут</small></span></div>
          </div>
        </div>
      </section>
      <section className="demo-section" id="demo">
        <div className="wrap">
          <div className="section-heading"><h2>Деньги. Цели. <span>Игровой прогресс.</span></h2><p>Выбери, что хочешь посмотреть.</p></div>
          <div className="demo-shell glass">
            <div className="demo-menu" role="tablist" aria-label="Демонстрация приложения">
              {demos.map((item,index)=><button type="button" role="tab" id={'tab-'+item.id} tabIndex={item.id===active?0:-1} aria-selected={item.id===active} aria-controls="demo-panel" key={item.id} className={item.id===active?'selected':''} onClick={()=>setActive(item.id)} onKeyDown={event=>{const next=event.key==='ArrowDown'||event.key==='ArrowRight'?(index+1)%demos.length:event.key==='ArrowUp'||event.key==='ArrowLeft'?(index+demos.length-1)%demos.length:event.key==='Home'?0:event.key==='End'?demos.length-1:null;if(next!==null){event.preventDefault();setActive(demos[next].id);document.getElementById('tab-'+demos[next].id)?.focus()}}}><item.icon size={21}/><span><strong>{item.name}</strong><small>{item.desc}</small></span><ChevronRight size={18}/></button>)}
            </div>
            <div className={'demo-image'+(demo.id==='quick'?' compact-preview':'')} id="demo-panel" role="tabpanel" aria-labelledby={'tab-'+demo.id}><img key={demo.id} src={asset('screens/'+demo.image)} alt={'Экран NEXORA — '+demo.name} width={demo.id==='quick'?460:1280} height={demo.id==='quick'?390:800} loading="lazy"/></div>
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
          <div className="download-options glass neon-frame">
            <a className="download-row" href={stableFile('Nexora-Setup.exe')}><span className="download-icon"><ArrowDownToLine size={25}/></span><span><strong>Установщик</strong><small>Windows x64 · Setup</small></span><ArrowRight size={22}/></a>
            <a className="download-row" href={stableFile('Nexora.exe')}><span className="download-icon"><Box size={25}/></span><span><strong>Портативная версия</strong><small>Windows x64 · Portable</small></span><ArrowRight size={22}/></a>
            <div className="download-note"><Check size={17}/> Файлы публикуются на GitHub с проверяемыми подписями.</div>
            <div className="preview"><span>Предварительная версия {preview?preview.tag_name.slice(1):''}</span><div className="preview-links">{previewSetup&&previewPortable?<><a href={previewSetup}>Setup <ArrowDownToLine size={15}/></a><a href={previewPortable}>Portable <ArrowDownToLine size={15}/></a></>:<a href={releases}>Все релизы <ExternalLink size={15}/></a>}</div></div>
          </div>
        </div>
      </section>
    </main>
    <footer className="wrap footer"><a className="brand" href="#top"><img src={asset('brand.png')} alt=""/><span>NEXORA</span></a><p>© Shikami · Every step counts</p><button className="support-link" onClick={()=>support.current?.showModal()}><Heart size={18}/> Поддержать проект</button><a href={repo}><Github size={19}/> Исходный код</a></footer>
    <dialog ref={support} className="support-dialog glass" aria-labelledby="support-title"><div className="support-title"><Heart size={28}/><button aria-label="Закрыть" onClick={()=>support.current?.close()}><X size={22}/></button></div><h2 id="support-title">Поддержать NEXORA</h2><p>Спасибо за интерес к проекту. Возможность поддержать разработку появится позже.</p><button className="button primary" onClick={()=>support.current?.close()}>Понятно</button></dialog>
  </>;
}

createRoot(document.getElementById('root')!).render(<StrictMode><App/></StrictMode>);
