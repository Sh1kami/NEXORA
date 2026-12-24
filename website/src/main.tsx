import { StrictMode, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import {
  Activity, ArrowDownToLine, ArrowRight, ArrowUpRight, BookOpen, Box,
  Check, ChevronDown, Clock3, ExternalLink, Github, Heart, LayoutDashboard, LockKeyhole,
  Maximize2, Menu, Monitor, ShieldCheck, Sparkles, Target, Users, Wallet, X, Zap,
} from 'lucide-react';
import { asset, repo, releases, stableFile, releaseAsset, useReleases, useCloudStats, type Release } from './services';
import { useOpticalGlass } from './useOpticalGlass';
import { Supporters } from './Supporters';
import './style.css';

const demos=[
  {id:'simple',name:'Сегодня',category:'ПРОСТОЙ РЕЖИМ',headline:'Главное — сразу.',desc:'Доступный баланс, главная цель и быстрые операции без лишней навигации.',image:'simple.webp',icon:Wallet},
  {id:'dashboard',name:'Финансы',category:'РАСШИРЕННЫЙ РЕЖИМ',headline:'Вся экономика на ладони.',desc:'Капитал, графики, счета, заработок и расходы за выбранный период.',image:'dashboard.webp',icon:LayoutDashboard},
  {id:'goals',name:'Цели',category:'ПЛАНИРОВАНИЕ',headline:'От желания к покупке.',desc:'Собирай на нужную машину, недвижимость или другую цель и следи за прогрессом.',image:'goals.webp',icon:Target},
  {id:'farm',name:'Фарм',category:'ИГРОВЫЕ СЕССИИ',headline:'Понимай, как зарабатываешь.',desc:'Учитывай длительность сессий, доходы и расходы по работам.',image:'farm.webp',icon:Clock3},
  {id:'rules',name:'Правила',category:'ПРАВОВОЙ ЦЕНТР',headline:'Правила под рукой.',desc:'Офлайн-раздел для игровых законов и правил сервера.',image:'rules.webp',icon:BookOpen},
  {id:'quick',name:'Мини-меню',category:'БЫСТРЫЕ ДЕЙСТВИЯ',headline:'Не теряй игровой ритм.',desc:'Быстрый доступ к операциям и виджетам во время игры.',image:'quick.webp',icon:Zap},
] as const;
type DemoId=(typeof demos)[number]['id'];

function Brand(){return <a href="#top" className="brand" aria-label="NEXORA — главная"><span className="brand-image"><img src={asset('brand.png')} alt="" width="34" height="34"/></span><span>NEXORA<small>Every step counts.</small></span></a>}

function Header(){
  const [navOpen,setNavOpen]=useState(false);
  useEffect(()=>{const onKey=(e:KeyboardEvent)=>{if(e.key==='Escape')setNavOpen(false)};document.addEventListener('keydown',onKey);return()=>document.removeEventListener('keydown',onKey)},[]);
  return <header className="site-header" id="top">
    <div className="wrap header-content">
      <Brand/>
      <button type="button" aria-label={navOpen?'Закрыть меню':'Открыть меню'} aria-expanded={navOpen} aria-controls="main-nav" className="menu-toggle" onClick={()=>setNavOpen(!navOpen)}>{navOpen?<X size={22}/>:<Menu size={22}/>}</button>
      <nav id="main-nav" className={navOpen?'open':''} aria-label="Разделы сайта" onClick={()=>setNavOpen(false)}>
        <a href="#demo">Возможности</a><a href="#download">Скачать</a><a href="#faq">Вопросы</a><a href="#supporters">Поддержка</a>
      </nav>
      <div className="header-actions"><a className="github-link" href={repo} aria-label="NEXORA на GitHub" title="Исходный код на GitHub"><Github size={21}/></a><a className="button nav-download" href="#download">Скачать <ArrowDownToLine size={16}/></a></div>
    </div>
  </header>
}
function Eyebrow({children}:{children:React.ReactNode}){return <div className="eyebrow"><span className="label-mark"><Sparkles size={14}/></span>{children}</div>}

function Hero({stable,downloads,cloud,releaseState}:{stable:Release|undefined;downloads:number|null;cloud:ReturnType<typeof useCloudStats>;releaseState:ReturnType<typeof useReleases>['state']}){
  const {stats,state}=cloud;
  const windowLabel=stats?stats.window_seconds%60===0?stats.window_seconds/60+' мин.':stats.window_seconds+' сек.':null;
  const online=stats&&state==='ready'?stats.online:null;
  const registered=stats&&state==='ready'?stats.registered:null;
  return <section className="hero" aria-labelledby="hero-heading">
    <div className="hero-backdrop" aria-hidden="true"><span className="halo halo-1"/><span className="halo halo-2"/><span className="halo halo-3"/><span className="hero-grain"/></div>
    <div className="wrap hero-inner">
      <div className="hero-copy">
        <Eyebrow>ФИНАНСОВЫЙ ПОМОЩНИК <span className="label-divider"/> MAJESTIC RP</Eyebrow>
        <h1 id="hero-heading">Капитал в фокусе.<br/><span>Игра в приоритете.</span></h1>
        <p className="hero-lead">Баланс, цели, фарм и перекуп в одном приложении. Знай, сколько ты заработал и насколько ближе стал к следующей покупке.</p>
        <div className="hero-actions"><a className="button primary" href="#download"><ArrowDownToLine size={19}/> Скачать для Windows <ArrowRight size={17}/></a><a className="button secondary" href="#demo">Посмотреть NEXORA <ChevronDown size={17}/></a></div>
        <div className="platform-meta"><Monitor size={15}/> Windows x64 <span/> Бесплатно <span/> Локальный режим {stable&&<><span/> v{stable.tag_name.slice(1)} stable</>}</div>
      </div>
      <figure className="hero-display">
        <figcaption><span><i className="figure-marker"/> Реальный интерфейс приложения</span><span>RC11 · демонстрационный профиль</span></figcaption>
        <div className="hero-screen">
          <div className="screen-bezel">
            <img src={asset('screens/dashboard.webp')} srcSet={asset('screens/dashboard-1280.webp')+' 1280w, '+asset('screens/dashboard.webp')+' 2560w'} sizes="(max-width:640px) calc(100vw - 44px), 980px" width="2560" height="1600" alt="Финансовый центр NEXORA: баланс, график капитала, счета, склад и цели" fetchPriority="high"/>
          </div>
        </div>
        <a className="hero-side-chip surface" data-optical href="#demo" aria-label="Посмотреть демонстрацию финансового центра">
          <img src={asset('brand.png')} alt="" width="34" height="34"/>
          <div><span>PREVIEW · RC11</span><b>Финансовый центр</b></div><span className="chip-mark"><ArrowUpRight size={17}/></span>
        </a>
      </figure>
      <div className="metrics-panel" aria-label="Публичная статистика NEXORA">
        <div className="metric"><ArrowDownToLine size={21}/><div><strong>{downloads===null?'—':downloads.toLocaleString('ru-RU')}</strong><span>Загрузок файлов на GitHub</span></div></div>
        <div className="metric"><Users size={21}/><div><strong>{registered===null?'—':registered.toLocaleString('ru-RU')}</strong><span>Облачных профилей</span></div></div>
        <div className="metric"><Activity size={21}/><div><strong>{online===null?'—':online.toLocaleString('ru-RU')}</strong><span>{windowLabel?'Онлайн за '+windowLabel:'Онлайн · облако'}</span></div></div>
        <div className="metrics-note"><span className="status-light" data-active={(downloads!==null||registered!==null)&&'true'}/><span>{downloads===null&&registered===null?(state==='loading'||releaseState==='loading'?'Ожидаем данные сервисов':'Данные временно недоступны'):'Данные GitHub и облака'}</span></div>
      </div>
    </div>
  </section>
}

function Demo(){
  const [active,setActive]=useState<DemoId>('simple');
  const demo=demos.find(item=>item.id===active)!;
  const dialog=useRef<HTMLDialogElement>(null);
  const opener=useRef<HTMLButtonElement>(null);
  const [imageOpen,setImageOpen]=useState(false);
  function choose(id:DemoId,focus=false){setActive(id);if(focus)document.getElementById('tab-'+id)?.focus({preventScroll:true})}
  function openImage(){setImageOpen(true);dialog.current?.showModal()}
  function closeImage(){dialog.current?.close()}
  return <section id="demo" className="section demo-section">
    <div className="wrap">
      <div className="section-heading">
        <div><Eyebrow>01 / ТЕРМИНАЛ</Eyebrow><h2>У каждого свой стиль игры.<br/><span>У тебя — два режима.</span></h2></div>
        <p>Утро начинается с главной страницы, вечером — разбор прибыли. Переключайся между простой и подробной компоновкой так, как тебе удобно.</p>
      </div>
      <div className="product-stage">
        <div className="stage-top">
          <div className="stage-brand"><span className="stage-dot"/><span>ОБЗОР ПРИЛОЖЕНИЯ</span></div>
          <div className="stage-evidence">Снимки подписанной RC11 <span>·</span> данные примера</div>
        </div>
        <div className="demo-menu" role="tablist" aria-label="Демонстрация приложения">
          {demos.map((item,index)=><button type="button" role="tab" id={'tab-'+item.id} tabIndex={item.id===active?0:-1} aria-selected={item.id===active} aria-controls="demo-panel" key={item.id} className={item.id===active?'selected':''} onClick={()=>choose(item.id)} onKeyDown={event=>{
            const next=event.key==='ArrowDown'||event.key==='ArrowRight'?(index+1)%demos.length:event.key==='ArrowUp'||event.key==='ArrowLeft'?(index+demos.length-1)%demos.length:event.key==='Home'?0:event.key==='End'?demos.length-1:null;
            if(next!==null){event.preventDefault();choose(demos[next].id,true)}
          }}><item.icon size={18}/><span>{item.name}</span></button>)}
        </div>
        <div className="demo-panel" id="demo-panel" role="tabpanel" aria-labelledby={'tab-'+demo.id} tabIndex={0}>
          <div className="demo-copy">
            <span className="overline">{demo.category}</span><h3>{demo.headline}</h3><p>{demo.desc}</p>
            <div className="demo-pagination" aria-hidden="true">{demos.map((d,i)=><span className={d.id===active?'selected':''} key={d.id}>{String(i+1).padStart(2,'0')}</span>)}</div>
          </div>
          <div className={'demo-visual '+(demo.id==='quick'?'compact-preview':'')}>
            <button type="button" className="image-button" aria-label={'Увеличить снимок: '+demo.name} ref={opener} onClick={openImage}>
              <img key={demo.id} src={asset('screens/'+demo.image)} srcSet={demo.id==='quick'?undefined:asset('screens/'+demo.id+'-1280.webp')+' 1280w, '+asset('screens/'+demo.image)+' 2560w'} sizes="(max-width:640px) calc(100vw - 60px), (max-width:820px) 90vw, 840px" alt={'Интерфейс NEXORA — '+demo.name+'. Демонстрационные данные.'} width={demo.id==='quick'?920:2560} height={demo.id==='quick'?780:1600} loading="lazy"/>
              <span className="zoom-badge"><Maximize2 size={16}/><span>Увеличить</span></span>
            </button>
          </div>
        </div>
      </div>
      <dialog ref={dialog} className="screenshot-dialog" onClose={()=>{setImageOpen(false);opener.current?.focus()}} onClick={e=>{if(e.target===dialog.current)closeImage()}} aria-label={'Снимок экрана — '+demo.name}>
        <div className="screenshot-modal-head"><div><b>{demo.name}</b><small>RC11 · демонстрационный профиль</small></div><button type="button" className="icon-button" aria-label="Закрыть снимок" onClick={closeImage}><X size={22}/></button></div>
        {imageOpen&&<img src={asset('screens/'+demo.image)} alt={'Увеличенный снимок — '+demo.name} width={demo.id==='quick'?920:2560} height={demo.id==='quick'?780:1600}/>}
      </dialog>
      <div className="feature-line">
        <article><div className="feature-icon"><Wallet size={23}/></div><h3>Понимай свой баланс</h3><p>Финансовые записи и понятная история операций — вместо разрозненных заметок.</p></article>
        <article><div className="feature-icon"><Box size={23}/></div><h3>Считай чистую прибыль</h3><p>Партии, остатки, закупки и продажи с учётом комиссии.</p></article>
        <article><div className="feature-icon"><ShieldCheck size={23}/></div><h3>Данные под контролем</h3><p>Локальное хранилище SQLite, облачный профиль по желанию.</p></article>
      </div>
    </div>
  </section>
}
function Ecosystem(){
  return <section className="ecosystem section">
    <div className="wrap ecosystem-shell">
      <div className="ecosystem-copy"><Eyebrow>02 / ЭКОСИСТЕМА</Eyebrow><h2>От учёта капитала —<br/><span>к анализу рынка.</span></h2><p>VEXORA — встроенный модуль рыночной аналитики NEXORA. В Preview RC13 он открывается в том же окне, без отдельной установки. Пока доступны ручной импорт и демонстрационные данные; актуальные объявления не подключены. Автопокупок нет.</p><a className="roadmap-label" href={releases+'/tag/v0.6.0-rc.13'}><span/> Впервые в Preview · RC13 <ArrowUpRight size={12}/></a></div>
      <div className="ecosystem-art" aria-hidden="true">
        <div className="orbit-ring ring-a"/><div className="orbit-ring ring-b"/><div className="orbit-ring ring-c"/>
        <div className="eco-core"><img src={asset('brand.png')} width="72" height="72" alt=""/></div>
        <div className="eco-beam"/><div className="eco-satellite"><Activity size={31}/></div>
        <span className="eco-nexora-label">NEXORA</span><span className="eco-vexora-label">VEXORA <small>PREVIEW · RC13</small></span>
      </div>
    </div>
  </section>
}
function Download({stable,preview,state}:{stable:Release|undefined;preview:Release|undefined;state:ReturnType<typeof useReleases>['state']}){
  const [channel,setChannel]=useState<'stable'|'preview'>('stable');
  const chosen=channel==='stable'?stable:preview;
  const chosenPage=chosen?.html_url??(channel==='stable'?releases+'/latest':releases);
  const setup=releaseAsset(chosen,'Nexora-Setup.exe')??(channel==='stable'&&state!=='ready'?stableFile('Nexora-Setup.exe'):undefined);
  const portable=releaseAsset(chosen,'Nexora.exe')??(channel==='stable'&&state!=='ready'?stableFile('Nexora.exe'):undefined);
  const zip=chosen?.assets.find(file=>/^NEXORA-Portable-.*\.zip$/i.test(file.name))?.browser_download_url;
  const hashes=releaseAsset(chosen,'SHA256SUMS.txt');
  const signature=releaseAsset(chosen,'SHA256SUMS.sig');
  const manifest=releaseAsset(chosen,'update-manifest.json');
  return <section id="download" className="section download-section" aria-labelledby="download-heading">
    <div className="wrap download-layout">
      <div className="download-copy"><Eyebrow>03 / СКАЧИВАНИЕ</Eyebrow>
        <h2 id="download-heading">Твой следующий<br/><span>игровой день.</span></h2>
        <p>Скачай NEXORA на Windows x64. Стабильный канал — для обычной игры. Предварительный — для тех, кто хочет попробовать новые функции раньше.</p>
        <div className="requirements"><div className="require-icon"><Monitor size={20}/></div><div><b>Windows x64</b><small>Для интерфейса нужен Microsoft Edge WebView2 Runtime.</small></div></div>
        <a className="text-link" href={repo+'/blob/main/docs/USER_GUIDE.md'}>Руководство пользователя <ArrowUpRight size={16}/></a>
      </div>
      <div className="download-card surface">
        <div className="download-card-top"><div className="card-label"><span className="status-light" data-active={!!chosen&&'true'}/><span>{channel==='stable'?'СТАБИЛЬНЫЙ КАНАЛ':'ПРЕДВАРИТЕЛЬНЫЙ КАНАЛ'}</span></div><span className="version-pill">{chosen?chosen.tag_name:state==='loading'?'Проверяем…':'GitHub'}</span></div>
        <div className="segmented release-switch" role="group" aria-label="Канал релиза"><button type="button" aria-pressed={channel==='stable'} className={channel==='stable'?'selected':''} onClick={()=>setChannel('stable')}><Check size={16}/> Stable {stable&&<small>{stable.tag_name.slice(1)}</small>}</button><button type="button" aria-pressed={channel==='preview'} className={channel==='preview'?'selected':''} onClick={()=>setChannel('preview')}><Sparkles size={16}/> Preview {preview&&<small>{preview.tag_name.slice(1)}</small>}</button></div>
        {channel==='preview'&&<p className="release-warning">Preview может содержать незавершённые изменения. Сделай резервную копию перед переходом.</p>}
        {setup?<a className="download-row recommended" href={setup}><span className="download-icon"><ArrowDownToLine size={23}/></span><span><span className="recommend-label">РЕКОМЕНДУЕМ</span><strong>Установщик</strong><small>Nexora-Setup.exe · Windows x64</small></span><ArrowDownToLine size={21}/></a>:<a className="download-row" href={chosenPage}><span className="download-icon"><Github size={23}/></span><span><strong>Открыть официальный релиз</strong><small>Файлы и описание на GitHub</small></span><ExternalLink size={18}/></a>}
        {portable&&<a className="download-row" href={portable}><span className="download-icon"><Box size={23}/></span><span><strong>Портативная версия</strong><small>Nexora.exe · без установки</small></span><ArrowDownToLine size={20}/></a>}
        {zip&&<a className="download-row" href={zip}><span className="download-icon"><Box size={22}/></span><span><strong>Комплект Portable ZIP</strong><small>Портативные файлы одним архивом</small></span><ArrowDownToLine size={20}/></a>}
        <div className="verification">
          <span className="verification-icon"><ShieldCheck size={22}/></span><div><strong>Проверяемые релизы</strong><p>Сверяй контрольные суммы и подписи пакета с официальным выпуском.</p>
          <div className="verification-links">{hashes&&<a href={hashes}>SHA-256</a>}{signature&&<a href={signature}>Подпись</a>}{manifest&&<a href={manifest}>Манифест</a>}<a href={repo+'/blob/main/UPDATER.md'}>Как проверить <ArrowUpRight size={13}/></a></div></div>
        </div>
        <div className="download-bottom"><a href={chosenPage}>Подробнее о выпуске <ArrowUpRight size={14}/></a><a href={releases}>Все релизы <ArrowRight size={15}/></a></div>
      </div>
    </div>
  </section>
}
const questions=[
  ['Нужна ли подписка или регистрация?','Нет. NEXORA бесплатна, базовые финансовые функции доступны локально, без входа. Для облачной синхронизации нужен профиль.'],
  ['Чем отличаются Setup и Portable?','Setup устанавливает программу и необходимые файлы обновления. Portable запускается без установки; для автоматических обновлений положи update.exe и update-recovery.exe рядом с Nexora.exe из того же выпуска.'],
  ['Как сохраняются мои данные?','Локальные записи хранятся на ПК. Синхронизацию облака можно подключить по желанию. Перед обновлением сохрани резервную копию.'],
  ['Поддерживается автоматическая игра?','NEXORA — помощник для учёта и анализа. Он не выполняет игровые действия за пользователя. Соблюдай правила сервера при использовании виджетов и инструментов.'],
  ['Почему интерфейс на сайте отличается от установленного?','На сайте представлены реальные демонстрационные снимки подписанной предварительной RC11. Некоторые функции могут быть доступны только в Preview; состав конкретной версии уточняй в описании релиза.'],
] as const;
function FAQ(){return <section id="faq" className="section faq-section"><div className="wrap faq-layout"><div className="faq-heading"><Eyebrow>04 / ИНФОРМАЦИЯ</Eyebrow><h2>Остались<br/><span>вопросы?</span></h2><p>Не нашёл ответ? Открой документацию или сообщи о проблеме через GitHub.</p><a className="text-link" href={repo+'/issues'}><Github size={18}/> Вопросы на GitHub <ArrowUpRight size={16}/></a></div><div className="faq-list">{questions.map(([q,a])=><details key={q}><summary>{q}<ChevronDown size={20}/></summary><p>{a}</p></details>)}</div></div></section>}

function Footer(){return <footer className="site-footer"><div className="wrap"><div className="footer-main"><div><Brand/><p>Финансовый помощник для твоего игрового дня.</p></div><div className="footer-group"><b>Приложение</b><a href="#demo">Возможности</a><a href="#download">Скачать</a><a href="#supporters">Сообщество</a></div><div className="footer-group"><b>Ресурсы</b><a href={repo}><Github size={16}/> Исходный код</a><a href={releases}>Все релизы <ArrowUpRight size={14}/></a><a href={asset('privacy.html')}><LockKeyhole size={15}/> Конфиденциальность</a></div></div><div className="footer-bottom"><span>© Shikami · NEXORA</span><span>Независимый проект сообщества. Не является официальным продуктом Majestic RP.</span><a href="#top">Наверх <ArrowUpRight size={14}/></a></div></div></footer>}

function App(){
  useOpticalGlass();
  const releaseInfo=useReleases();
  const cloud=useCloudStats();
  return <>
    <a className="skip" href="#main">К содержанию</a>
    <Header/>
    <main id="main">
      <Hero stable={releaseInfo.stable} downloads={releaseInfo.downloads} cloud={cloud} releaseState={releaseInfo.state}/>
      <Demo/>
      <Ecosystem/>
      <Download stable={releaseInfo.stable} preview={releaseInfo.preview} state={releaseInfo.state}/>
      <FAQ/>
      <Supporters/>
    </main>
    <Footer/>
  </>;
}
createRoot(document.getElementById('root')!).render(<StrictMode><App/></StrictMode>);
