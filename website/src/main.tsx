import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { ArrowDown, ArrowDownToLine, ArrowRight, Box, Check, ChevronRight, Clock3, ExternalLink, Github, LayoutDashboard, Monitor, ShieldCheck, Target, Wallet } from 'lucide-react';
import './style.css';

const repo='https://github.com/Sh1kami/NEXORA';
const releases=repo+'/releases';
const asset=(name:string)=>import.meta.env.BASE_URL+name;
const stableFile=(name:string)=>releases+'/latest/download/'+name;
type Release={tag_name:string;prerelease:boolean;draft:boolean;html_url:string;assets:{name:string;browser_download_url:string}[]};

function useReleases(){
  const [data,setData]=useState<Release[]>([]);
  useEffect(()=>{
    const ctrl=new AbortController();
    const timeout=window.setTimeout(()=>ctrl.abort(),6000);
    fetch('https://api.github.com/repos/Sh1kami/NEXORA/releases?per_page=12',{signal:ctrl.signal,cache:'no-cache'})
      .then(r=>{if(!r.ok)throw new Error('Unavailable');return r.json()})
      .then((rows:unknown)=>{if(Array.isArray(rows))setData(rows.filter((row:Release)=>!row.draft&&/^v\d+\.\d+\.\d+(?:-rc\.\d+)?$/.test(row.tag_name)))})
      .catch(()=>{}).finally(()=>window.clearTimeout(timeout));
    return ()=>{ctrl.abort();window.clearTimeout(timeout)};
  },[]);
  return {stable:data.find(r=>!r.prerelease),preview:data.find(r=>r.prerelease)};
}

const demos=[
  {id:'simple',name:'Сегодня',desc:'Баланс, быстрые операции, главная цель и игровая сессия.',image:'simple.webp',icon:Wallet},
  {id:'dashboard',name:'Финансовый центр',desc:'Капитал, графики, счета и аналитика операций.',image:'dashboard.webp',icon:LayoutDashboard},
  {id:'goals',name:'Цели',desc:'Планируй покупки и следи за прогрессом.',image:'goals.webp',icon:Target},
  {id:'farm',name:'Фарм',desc:'Учитывай сессии, доходы и расходы по работам.',image:'farm.webp',icon:Clock3},
] as const;

function App(){
  const {stable,preview}=useReleases();
  const [active,setActive]=useState<(typeof demos)[number]['id']>('simple');
  const demo=demos.find(item=>item.id===active)!;
  const previewSetup=preview?.assets.find(file=>file.name==='Nexora-Setup.exe')?.browser_download_url;
  const previewPortable=preview?.assets.find(file=>file.name==='Nexora.exe')?.browser_download_url;
  return <>
    <a className="skip" href="#main">К содержанию</a>
    <header className="header wrap">
      <a className="brand" href="#top" aria-label="NEXORA, главная"><img src={asset('brand.png')} alt=""/><span>NEXORA</span></a>
      <nav aria-label="Разделы сайта"><a href="#demo">Возможности</a><a href="#download">Скачать</a><a className="github-link" href={repo}><Github size={19}/> GitHub</a></nav>
    </header>
    <main id="main">
      <section className="hero" id="top" data-enter>
        <div className="wrap hero-content">
          <div className="hero-copy">
            <p className="eyebrow"><span className="status-light"/> Финансовый помощник Majestic RP</p>
            <h1>Каждый шаг <span>имеет значение.</span></h1>
            <p className="lead">Твой игровой баланс, цели, перекуп и фарм — в одном приложении NEXORA.</p>
            <div className="hero-actions"><a className="button primary" href="#download"><ArrowDownToLine size={19}/> Скачать для Windows</a><a className="button secondary" href="#demo">Посмотреть приложение <ArrowDown size={18}/></a></div>
            <div className="platform"><Monitor size={16}/> Windows x64 <span/> Бесплатно <span/> Офлайн-режим</div>
          </div>
          <div className="hero-visual" data-visual>
            <div className="app-frame glass"><img src={asset('screens/dashboard.webp')} width="1280" height="800" alt="Расширенный финансовый центр NEXORA с графиком капитала и балансом" fetchPriority="high"/></div>
            <div className="quick-preview glass"><img src={asset('screens/quick.webp')} alt="Быстрое меню NEXORA поверх игры"/></div>
          </div>
        </div>
      </section>
      <section className="demo-section" id="demo">
        <div className="wrap">
          <div className="section-heading"><h2>Деньги. Цели. <span>Игровой прогресс.</span></h2><p>Выбери, что хочешь посмотреть.</p></div>
          <div className="demo-shell glass">
            <div className="demo-menu" role="tablist" aria-label="Демонстрация приложения">
              {demos.map(item=><button type="button" role="tab" aria-selected={item.id===active} aria-controls="demo-panel" key={item.id} className={item.id===active?'selected':''} onClick={()=>setActive(item.id)}><item.icon size={21}/><span><strong>{item.name}</strong><small>{item.desc}</small></span><ChevronRight size={18}/></button>)}
            </div>
            <div className="demo-image" id="demo-panel" role="tabpanel" aria-label={demo.name}><img key={demo.id} src={asset('screens/'+demo.image)} alt={'Экран NEXORA — '+demo.name} width="1280" height="800" loading="lazy"/></div>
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
          <div className="download-options glass">
            <a className="download-row" href={stableFile('Nexora-Setup.exe')}><span className="download-icon"><ArrowDownToLine size={25}/></span><span><strong>Установщик</strong><small>Windows x64 · Setup</small></span><ArrowRight size={22}/></a>
            <a className="download-row" href={stableFile('Nexora.exe')}><span className="download-icon"><Box size={25}/></span><span><strong>Портативная версия</strong><small>Windows x64 · Portable</small></span><ArrowRight size={22}/></a>
            <div className="download-note"><Check size={17}/> Файлы публикуются на GitHub с проверяемыми подписями.</div>
            <div className="preview"><span>Предварительная версия {preview?preview.tag_name.slice(1):''}</span><div className="preview-links">{previewSetup&&previewPortable?<><a href={previewSetup}>Setup <ArrowDownToLine size={15}/></a><a href={previewPortable}>Portable <ArrowDownToLine size={15}/></a></>:<a href={releases}>Все релизы <ExternalLink size={15}/></a>}</div></div>
          </div>
        </div>
      </section>
    </main>
    <footer className="wrap footer"><a className="brand" href="#top"><img src={asset('brand.png')} alt=""/><span>NEXORA</span></a><p>© Shikami · Every step counts</p><a href={repo}><Github size={19}/> Исходный код</a></footer>
  </>;
}

createRoot(document.getElementById('root')!).render(<StrictMode><App/></StrictMode>);
