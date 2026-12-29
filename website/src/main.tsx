import { StrictMode, useEffect, useRef, useState, type CSSProperties } from 'react';
import { createRoot } from 'react-dom/client';
import {
  Activity, ArrowDownToLine, ArrowRight, ArrowUpRight, BookOpen, Box,
  Check, ChevronDown, Clock3, ExternalLink, Github, Heart, LayoutDashboard, LockKeyhole,
  Maximize2, Menu, Monitor, ShieldCheck, Sparkles, Target, Users, Wallet, X, Zap,
} from 'lucide-react';
import { asset, repo, releaseAsset, useReleases, useCloudStats, type Release } from './services';
import { useOpticalGlass } from './useOpticalGlass';
import { useMotionDesign } from './useMotionDesign';
import { useSmoothWheel } from './useSmoothWheel';
import { Supporters } from './Supporters';
import { donationUiEnabled } from '../../assets/release-features';
import { initialLanguage, saveLanguage, siteCopy, locales, languageChoices, type Language, type SiteCopy } from './i18n';
import './style.css';

const demos=[
  {id:'simple',image:'simple.webp',icon:Wallet},
  {id:'dashboard',image:'dashboard.webp',icon:LayoutDashboard},
  {id:'goals',image:'goals.webp',icon:Target},
  {id:'farm',image:'farm.webp',icon:Clock3},
  {id:'rules',image:'rules.webp',icon:BookOpen},
  {id:'quick',image:'quick.webp',icon:Zap},
] as const;
type DemoId=(typeof demos)[number]['id'];

function Brand({t}:{t:SiteCopy}){return <a href="#top" className="brand" aria-label={t.brandAria}><span className="brand-image"><img src={asset('brand.png')} alt="" width="34" height="34"/></span><span>NEXORA<small>{t.tagline}</small></span></a>}

function Header({language,setLanguage,t}:{language:Language;setLanguage:(language:Language)=>void;t:SiteCopy}){
  const [navOpen,setNavOpen]=useState(false);
  useEffect(()=>{
    const onKey=(e:KeyboardEvent)=>{if(e.key==='Escape')setNavOpen(false)};
    const narrow=matchMedia('(max-width: 900px)');
    const resize=()=>setNavOpen(false);
    document.addEventListener('keydown',onKey);narrow.addEventListener('change',resize);
    return()=>{document.removeEventListener('keydown',onKey);narrow.removeEventListener('change',resize)};
  },[]);
  return <header className="site-header">
    <div className="wrap header-content">
      <Brand t={t}/>
      <button type="button" aria-label={navOpen?t.menuClose:t.menuOpen} aria-expanded={navOpen} aria-controls="main-nav" className="menu-toggle" onClick={()=>setNavOpen(!navOpen)}>{navOpen?<X size={22}/>:<Menu size={22}/>}</button>
      <nav id="main-nav" className={navOpen?'open':''} aria-label={t.navLabel} onClick={()=>setNavOpen(false)}>
        <a href="#demo">{t.navDemo}</a><a href="#download">{t.navDownload}</a><a href="#faq">{t.navFaq}</a>{donationUiEnabled&&<a href="#supporters">{t.navSupport}</a>}
      </nav>
      <div className="header-actions">
        <div className="site-language segmented" role="group" aria-label={t.language}>
          {languageChoices.map(item=><button type="button" key={item.id} aria-label={item.label} aria-pressed={language===item.id} title={item.label} className={language===item.id?'selected':''} onClick={()=>setLanguage(item.id)}>{item.code}</button>)}
        </div>
        <a className="github-link" href={repo} aria-label={t.githubAria} title={t.githubTitle}><Github size={21}/></a>
        <a className="button nav-download" href="#download">{t.navDownload} <ArrowDownToLine size={16}/></a>
      </div>
    </div>
  </header>
}
function Eyebrow({children}:{children:React.ReactNode}){return <div className="eyebrow"><span className="label-mark"><Sparkles size={14}/></span>{children}</div>}

function Hero({stable,preview,downloads,cloud,releaseState,language,t}:{stable:Release|undefined;preview:Release|undefined;downloads:number|null;cloud:ReturnType<typeof useCloudStats>;releaseState:ReturnType<typeof useReleases>['state'];language:Language;t:SiteCopy}){
  const {stats,state}=cloud;
  const number=(value:number)=>value.toLocaleString(locales[language]);
  const windowLabel=stats?stats.window_seconds%60===0?number(stats.window_seconds/60)+' '+t.minutes:number(stats.window_seconds)+' '+t.seconds:null;
  const online=stats&&state==='ready'?stats.online:null;
  const registered=stats&&state==='ready'?stats.registered:null;
  return <section className="hero" aria-labelledby="hero-heading">
    <div className="hero-backdrop" aria-hidden="true"><span className="ambient-orb"/><span className="halo halo-1"/><span className="halo halo-2"/><span className="halo halo-3"/><span className="hero-grain"/></div>
    <div className="wrap hero-inner">
      <div className="hero-copy">
        <Eyebrow>{t.heroEyebrow} <span className="label-divider"/> MAJESTIC RP</Eyebrow>
        <h1 id="hero-heading">{t.heroTitle}<br/><span>{t.heroAccent}</span></h1>
        <p className="hero-lead">{t.heroLead}</p>
        <div className="hero-actions"><a className="button primary" href="#download"><ArrowDownToLine size={19}/> {t.downloadWindows} <ArrowRight size={17}/></a><a className="button secondary" href="#demo">{t.viewNexora} <ChevronDown size={17}/></a></div>
        <div className="platform-meta"><Monitor size={15}/> Windows x64 <span/> {t.free} <span/> {t.localMode} {preview?<><span/> {preview.tag_name} {t.preview}</>:stable?<><span/> {stable.tag_name} {t.stableBadge}</>:null}</div>
        <figure className="hero-vision"><img src={asset('rose-sunset-hero.webp')} width="1280" height="720" alt="" decoding="async"/><figcaption>{t.conceptCaption}</figcaption></figure>
      </div>
      <figure className="hero-display">
        <figcaption><span><i className="figure-marker"/> {t.actualInterface}</span><span>{t.previewProfile}</span></figcaption>
        <div className="hero-screen" data-glow>
          <div className="screen-bezel">
            <img src={asset('screens/dashboard.webp')} srcSet={asset('screens/dashboard-1280.webp')+' 1280w, '+asset('screens/dashboard.webp')+' 2560w'} sizes="(min-width:1700px) and (min-aspect-ratio:19/10) min(44vw, 1700px), (max-width:640px) calc(100vw - 44px), 980px" width="2560" height="1600" alt={t.dashboardAlt} fetchPriority="high"/>
          </div>
        </div>
        <a className="hero-side-chip surface" data-optical href="#demo" aria-label={t.financeDemo}>
          <img src={asset('brand.png')} alt="" width="34" height="34"/>
          <div><span>{t.archiveChip}</span><b>{t.financeCenter}</b></div><span className="chip-mark"><ArrowUpRight size={17}/></span>
        </a>
      </figure>
      <div className="metrics-panel" aria-label={t.metricsLabel} data-reveal>
        <div className="metric"><ArrowDownToLine size={21}/><div><strong>{downloads===null?'—':number(downloads)}</strong><span>{t.metricDownloads}</span></div></div>
        <div className="metric"><Users size={21}/><div><strong>{registered===null?'—':number(registered)}</strong><span>{t.metricProfiles}</span></div></div>
        <div className="metric"><Activity size={21}/><div><strong>{online===null?'—':number(online)}</strong><span>{windowLabel?t.metricOnline+' '+windowLabel:t.metricCloud}</span></div></div>
        <div className="metrics-note"><span className="status-light" data-active={(downloads!==null||registered!==null)&&'true'}/><span>{downloads===null&&registered===null?(state==='loading'||releaseState==='loading'?t.dataLoading:t.dataUnavailable):t.dataSources}</span></div>
      </div>
    </div>
  </section>
}

function Demo({t}:{t:SiteCopy}){
  const [active,setActive]=useState<DemoId>('simple');
  const demo={...demos.find(item=>item.id===active)!,...t.demos[active]};
  const activeIndex=demos.findIndex(item=>item.id===active);
  const dialog=useRef<HTMLDialogElement>(null);
  const opener=useRef<HTMLButtonElement>(null);
  const [imageOpen,setImageOpen]=useState(false);
  function choose(id:DemoId,focus=false){setActive(id);if(focus)document.getElementById('tab-'+id)?.focus({preventScroll:true})}
  function openImage(){setImageOpen(true);dialog.current?.showModal()}
  function closeImage(){dialog.current?.close()}
  return <section id="demo" className="section demo-section">
    <div className="wrap">
      <div className="section-heading" data-reveal>
        <div><Eyebrow>{t.demoEyebrow}</Eyebrow><h2>{t.demoTitle}<br/><span>{t.demoAccent}</span></h2></div>
        <p>{t.demoIntro}</p>
      </div>
      <div className="product-stage" data-reveal data-glow>
        <div className="stage-top">
          <div className="stage-brand"><span className="stage-dot"/><span>{t.stageLabel}</span></div>
          <div className="stage-evidence">{t.stageEvidence} <span>·</span> {t.exampleData}</div>
        </div>
        <div className="demo-menu" role="tablist" aria-label={t.demoTabLabel} style={{'--tab-col':activeIndex,'--tab-mobile-col':activeIndex%3,'--tab-mobile-row':Math.floor(activeIndex/3)} as CSSProperties}>
          {demos.map((item,index)=><button type="button" role="tab" id={'tab-'+item.id} tabIndex={item.id===active?0:-1} aria-selected={item.id===active} aria-controls="demo-panel" key={item.id} className={item.id===active?'selected':''} onClick={()=>choose(item.id)} onKeyDown={event=>{
            const next=event.key==='ArrowDown'||event.key==='ArrowRight'?(index+1)%demos.length:event.key==='ArrowUp'||event.key==='ArrowLeft'?(index+demos.length-1)%demos.length:event.key==='Home'?0:event.key==='End'?demos.length-1:null;
            if(next!==null){event.preventDefault();choose(demos[next].id,true)}
          }}><item.icon size={18}/><span>{t.demos[item.id].name}</span></button>)}
        </div>
        <div className="demo-panel" id="demo-panel" role="tabpanel" aria-labelledby={'tab-'+demo.id} tabIndex={0}>
          <div className="demo-copy" key={demo.id}>
            <span className="overline">{demo.category}</span><h3>{demo.headline}</h3><p>{demo.desc}</p>
            <div className="demo-pagination" aria-hidden="true">{demos.map((d,i)=><span className={d.id===active?'selected':''} key={d.id}>{String(i+1).padStart(2,'0')}</span>)}</div>
          </div>
          <div className={'demo-visual '+(demo.id==='quick'?'compact-preview':'')}>
            <button type="button" className="image-button" aria-label={t.zoomLabel+': '+demo.name} ref={opener} onClick={openImage}>
              <img key={demo.id} src={asset('screens/'+demo.image)} srcSet={demo.id==='quick'?undefined:asset('screens/'+demo.id+'-1280.webp')+' 1280w, '+asset('screens/'+demo.image)+' 2560w'} sizes="(min-width:1700px) and (min-aspect-ratio:19/10) min(54vw, 2000px), (max-width:640px) calc(100vw - 60px), (max-width:820px) 90vw, 840px" alt={t.appScreenshot+' — '+demo.name+'. '+t.demoData} width={demo.id==='quick'?920:2560} height={demo.id==='quick'?780:1600} loading="lazy"/>
              <span className="zoom-badge"><Maximize2 size={16}/><span>{t.zoom}</span></span>
            </button>
          </div>
        </div>
      </div>
      <dialog ref={dialog} className="screenshot-dialog" onClose={()=>{setImageOpen(false);opener.current?.focus()}} onClick={e=>{if(e.target===dialog.current)closeImage()}} aria-label={t.screenshotTitle+' — '+demo.name}>
        <div className="screenshot-modal-head"><div><b>{demo.name}</b><small>{t.previewProfile}</small></div><button type="button" className="icon-button" aria-label={t.closeScreenshot} onClick={closeImage}><X size={22}/></button></div>
        {imageOpen&&<img src={asset('screens/'+demo.image)} alt={t.enlarged+' — '+demo.name} width={demo.id==='quick'?920:2560} height={demo.id==='quick'?780:1600}/>}
      </dialog>
      <div className="feature-line">
        {t.features.map((feature,index)=>{
          const Icon=[Wallet,Box,ShieldCheck][index];
          return <article key={index} data-reveal data-glow><div className="feature-icon"><Icon size={23}/></div><h3>{feature.title}</h3><p>{feature.body}</p></article>;
        })}
      </div>
    </div>
  </section>
}
function Ecosystem({t}:{t:SiteCopy}){
  return <section className="ecosystem section">
    <div className="wrap ecosystem-shell" data-reveal data-glow>
      <div className="ecosystem-copy"><Eyebrow>{t.ecosystemEyebrow}</Eyebrow><h2>{t.ecosystemTitle}<br/><span>{t.ecosystemAccent}</span></h2><p>{t.ecosystemBody}</p><a className="roadmap-label" href={repo+'/blob/main/CHANGELOG.md'}><span/> {t.roadmap} <ArrowUpRight size={12}/></a></div>
      <div className="ecosystem-art" aria-hidden="true">
        <div className="orbit-ring ring-a"/><div className="orbit-ring ring-b"/><div className="orbit-ring ring-c"/>
        <div className="eco-core"><img src={asset('brand.png')} width="72" height="72" alt=""/></div>
        <div className="eco-beam"/><div className="eco-satellite"><img src={asset('vexora-mark.svg')} width="44" height="44" alt=""/></div>
        <span className="eco-nexora-label">NEXORA</span><span className="eco-vexora-label">VEXORA <small>INTEGRATED</small></span>
      </div>
    </div>
  </section>
}
function Download({stable,preview,state,t}:{stable:Release|undefined;preview:Release|undefined;state:ReturnType<typeof useReleases>['state'];t:SiteCopy}){
  const [selected,setChannel]=useState<'stable'|'preview'|null>(null);
  // Preserve an explicit tab choice even when that channel has no public release.
  const channel=selected??(preview?'preview':stable?'stable':'preview');
  const chosen=channel==='stable'?stable:preview;
  const chosenPage=chosen?.html_url;
  const setup=releaseAsset(chosen,'Nexora-Setup.exe');
  const portable=releaseAsset(chosen,'Nexora.exe');
  const zip=chosen?.assets.find(file=>/^NEXORA-Portable-.*\.zip$/i.test(file.name))?.browser_download_url;
  const hashes=releaseAsset(chosen,'SHA256SUMS.txt');
  const signature=releaseAsset(chosen,'SHA256SUMS.sig');
  const manifest=releaseAsset(chosen,'update-manifest.json');
  return <section id="download" className="section download-section" aria-labelledby="download-heading">
    <div className="wrap download-layout">
      <div className="download-copy" data-reveal><Eyebrow>{t.downloadEyebrow}</Eyebrow>
        <h2 id="download-heading">{t.downloadTitle}<br/><span>{t.downloadAccent}</span></h2>
        <p>{t.downloadBody}</p>
        <div className="requirements"><div className="require-icon"><Monitor size={20}/></div><div><b>Windows x64</b><small>{t.requirement}</small></div></div>
        <a className="text-link" href={repo+'/blob/main/docs/USER_GUIDE.md'}>{t.guide} <ArrowUpRight size={16}/></a>
      </div>
      <div className="download-card surface" data-reveal data-glow>
        <div className="download-card-top"><div className="card-label"><span className="status-light" data-active={!!chosen&&'true'}/><span>{channel==='stable'?t.stableChannel:t.previewChannel}</span></div><span className="version-pill">{chosen?chosen.tag_name:state==='loading'?t.checking:'GitHub'}</span></div>
        <div className="segmented release-switch" role="group" aria-label={t.channelsLabel}><button type="button" aria-pressed={channel==='stable'} className={channel==='stable'?'selected':''} onClick={()=>setChannel('stable')}><Check size={16}/> {t.stable} {stable&&<small>{stable.tag_name.slice(1)}</small>}</button><button type="button" aria-pressed={channel==='preview'} className={channel==='preview'?'selected':''} onClick={()=>setChannel('preview')}><Sparkles size={16}/> {t.preview} {preview&&<small>{preview.tag_name.slice(1)}</small>}</button></div>
        {channel==='preview'&&chosen&&<p className="release-warning">{t.previewWarning}</p>}
        {setup?<a className="download-row recommended" href={setup}><span className="download-icon"><ArrowDownToLine size={23}/></span><span><span className="recommend-label">{t.recommend}</span><strong>{t.installer}</strong><small>Nexora-Setup.exe · Windows x64</small></span><ArrowDownToLine size={21}/></a>:chosenPage?<a className="download-row" href={chosenPage}><span className="download-icon"><Github size={23}/></span><span><strong>{t.officialRelease}</strong><small>{t.releaseFiles}</small></span><ExternalLink size={18}/></a>:<p className="release-warning" role="status">{state==='loading'?t.checking:state==='ready'?(channel==='stable'?t.noCurrentStable:t.noCurrentPreview):t.dataUnavailable}</p>}
        {portable&&<a className="download-row" href={portable}><span className="download-icon"><Box size={23}/></span><span><strong>{t.portable}</strong><small>{t.noInstall}</small></span><ArrowDownToLine size={20}/></a>}
        {zip&&<a className="download-row" href={zip}><span className="download-icon"><Box size={22}/></span><span><strong>{t.portableZip}</strong><small>{t.zipDesc}</small></span><ArrowDownToLine size={20}/></a>}
        <div className="verification">
          <span className="verification-icon"><ShieldCheck size={22}/></span><div><strong>{t.verification}</strong><p>{t.verificationBody}</p>
          <div className="verification-links">{hashes&&<a href={hashes}>SHA-256</a>}{signature&&<a href={signature}>{t.signature}</a>}{manifest&&<a href={manifest}>{t.manifest}</a>}<a href={repo+'/blob/main/UPDATER.md'}>{t.howVerify} <ArrowUpRight size={13}/></a></div></div>
        </div>
        <div className="download-bottom">{chosenPage&&<a href={chosenPage}>{t.releaseDetails} <ArrowUpRight size={14}/></a>}</div>
      </div>
    </div>
  </section>
}
function FAQ({t}:{t:SiteCopy}){return <section id="faq" className="section faq-section">{!donationUiEnabled&&<span id="supporters" className="legacy-help-anchor" aria-hidden="true"/>}<div className="wrap faq-layout"><div className="faq-heading" data-reveal><Eyebrow>{t.faqEyebrow}</Eyebrow><h2>{t.faqTitle}<br/><span>{t.faqAccent}</span></h2><p>{t.faqBody}</p><a className="text-link" href={repo+'/issues'}><Github size={18}/> {t.githubIssues} <ArrowUpRight size={16}/></a></div><div className="faq-list" data-reveal>{t.faq.map(({q,a},index)=><details key={index}><summary>{q}<ChevronDown size={20}/></summary><p>{a}</p></details>)}</div></div></section>}

function Footer({t}:{t:SiteCopy}){return <footer className="site-footer"><div className="wrap"><div className="footer-main"><div><Brand t={t}/><p>{t.footerTagline}</p></div><div className="footer-group"><b>{t.application}</b><a href="#demo">{t.navDemo}</a><a href="#download">{t.navDownload}</a>{donationUiEnabled?<a href="#supporters">{t.community}</a>:<a href={repo+'/issues'}>{t.githubIssues} <ArrowUpRight size={14}/></a>}</div><div className="footer-group"><b>{t.resources}</b><a href={repo}><Github size={16}/> {t.sourceCode}</a><a href={asset('privacy.html')}><LockKeyhole size={15}/> {t.privacy}</a></div></div><div className="footer-bottom"><span>© Shikami · NEXORA</span><span>{t.disclaimer}</span><a href="#top">{t.backTop} <ArrowUpRight size={14}/></a></div></div></footer>}

function App(){
  const [language,setLanguage]=useState<Language>(initialLanguage);
  const t=siteCopy[language];
  useEffect(()=>saveLanguage(language),[language]);
  useEffect(()=>{
    // Older app builds link here directly. React mounts the fragment after
    // native browser fragment navigation, so explicitly land at genuine help.
    if(donationUiEnabled||location.hash!=='#supporters')return;
    const frame=requestAnimationFrame(()=>document.getElementById('faq')?.scrollIntoView({block:'start',behavior:'instant'}));
    return()=>cancelAnimationFrame(frame);
  },[]);
  useMotionDesign();
  useSmoothWheel();
  useOpticalGlass();
  const releaseInfo=useReleases();
  const cloud=useCloudStats();
  return <>
    <span id="top" className="top-anchor" aria-hidden="true"/>
    <a className="skip" href="#main">{t.skip}</a>
    <Header t={t} language={language} setLanguage={setLanguage}/>
    <main id="main">
      <Hero stable={releaseInfo.stable} preview={releaseInfo.preview} downloads={releaseInfo.downloads} cloud={cloud} releaseState={releaseInfo.state} language={language} t={t}/>
      <Demo t={t}/>
      <Ecosystem t={t}/>
      <Download stable={releaseInfo.stable} preview={releaseInfo.preview} state={releaseInfo.state} t={t}/>
      <FAQ t={t}/>
      {donationUiEnabled&&<Supporters language={language}/>}
    </main>
    <Footer t={t}/>
  </>;
}
createRoot(document.getElementById('root')!).render(<StrictMode><App/></StrictMode>);
