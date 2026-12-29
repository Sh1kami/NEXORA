import { StrictMode, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import {
  Activity, ArrowDownToLine, ArrowRight, ArrowUpRight, Box, Check, ChevronDown,
  Clock3, ExternalLink, Github, LayoutDashboard, LockKeyhole, Maximize2, Menu,
  Monitor, ShieldCheck, Sparkles, Tag, Target, Users, Wallet, X,
} from 'lucide-react';
import { asset, repo, releaseAsset, useReleases, useCloudStats, type Release } from './services';
import { Supporters } from './Supporters';
import { donationUiEnabled } from '../../assets/release-features';
import { initialLanguage, saveLanguage, siteCopy, locales, languageChoices, type Language, type SiteCopy } from './i18n';
import './style.css';

// Real synthetic browser captures of the next design candidate, not RC5.
// See website/public/screens/next-design-evidence.md for exact provenance.
const demos=[
  {id:'dashboard',image:'next-overview.webp',icon:LayoutDashboard},
  {id:'farm',image:'next-farm.webp',icon:Clock3},
  {id:'resale',image:'next-resale.webp',icon:Tag},
  {id:'goals',image:'next-goals.webp',icon:Target},
] as const;
type DemoId=(typeof demos)[number]['id'];

function Brand({t}:{t:SiteCopy}){
  return <a href="#top" className="brand" aria-label={t.brandAria}><img className="brand-mark" src={asset('nexora-mark.svg')} alt="" width="46" height="46"/><span className="brand-name">NEXORA<small>{t.tagline}</small></span></a>
}
function Header({language,setLanguage,t}:{language:Language;setLanguage:(language:Language)=>void;t:SiteCopy}){
  const [navOpen,setNavOpen]=useState(false);
  const menu=useRef<HTMLButtonElement>(null);
  useEffect(()=>{
    const key=(event:KeyboardEvent)=>{if(event.key==='Escape'&&navOpen){setNavOpen(false);menu.current?.focus()}};
    const narrow=matchMedia('(max-width: 900px)');
    const resize=()=>setNavOpen(false);
    document.addEventListener('keydown',key);narrow.addEventListener('change',resize);
    return()=>{document.removeEventListener('keydown',key);narrow.removeEventListener('change',resize)};
  },[navOpen]);
  return <header className="site-header"><div className="wrap header-content">
    <Brand t={t}/>
    <button ref={menu} type="button" className="menu-toggle" aria-label={navOpen?t.menuClose:t.menuOpen} aria-expanded={navOpen} aria-controls="main-nav" onClick={()=>setNavOpen(value=>!value)}>{navOpen?<X size={23}/>:<Menu size={23}/>}</button>
    <nav id="main-nav" className={navOpen?'open':''} aria-label={t.navLabel} onClick={()=>setNavOpen(false)}>
      <a href="#demo">{t.navDemo}</a><a href="#download">{t.navDownload}</a><a href="#faq">{t.navFaq}</a>{donationUiEnabled&&<a href="#supporters">{t.navSupport}</a>}
    </nav>
    <div className="header-actions">
      <div className="site-language segmented" role="group" aria-label={t.language}>
        {languageChoices.map(item=><button type="button" key={item.id} aria-label={item.label} aria-pressed={language===item.id} title={item.label} className={language===item.id?'selected':''} onClick={()=>setLanguage(item.id)}>{item.code}</button>)}
      </div>
      <a className="github-link" href={repo} aria-label={t.githubAria} title={t.githubTitle}><Github size={22}/></a>
      <a className="button nav-download" href="#download">{t.navDownload}<ArrowDownToLine size={17}/></a>
    </div>
  </div></header>
}
function Eyebrow({children}:{children:React.ReactNode}){return <p className="eyebrow">{children}</p>}
function Hero({stable,preview,state,t}:{stable:Release|undefined;preview:Release|undefined;state:ReturnType<typeof useReleases>['state'];t:SiteCopy}){
  const available=preview??stable;
  return <section className="hero" aria-labelledby="hero-heading">
    <div className="hero-scene" aria-hidden="true"><img src={asset('rose-sunset-hero.webp')} alt="" width="1280" height="720" fetchPriority="high" decoding="async"/></div>
    <div className="hero-scrim" aria-hidden="true"/>
    <div className="wrap hero-inner">
      <div className="hero-copy">
        <Eyebrow>{t.heroEyebrow}<span className="label-divider"/> MAJESTIC RP</Eyebrow>
        <h1 id="hero-heading">{t.heroTitle}<br/><span>{t.heroAccent}</span></h1>
        <p className="hero-lead">{t.heroLead}</p>
        <div className="hero-actions">
          <a className="button primary hero-primary" href={available?'#download':'#demo'}>{available?<ArrowDownToLine size={20}/>:<Monitor size={20}/>} {available?t.downloadWindows:t.viewNexora}<ArrowRight size={19}/></a>
          {available&&<a className="hero-secondary" href="#demo">{t.viewNexora}<ChevronDown size={17}/></a>}
        </div>
        <div className="platform-meta"><Monitor size={16}/> Windows x64 <span/> {t.free} <span/> {t.localMode}</div>
      </div>
      <div className="hero-release">
        <span className="status-light" data-active={!!available&&'true'}/>
        <div><small>{t.latest}</small><strong>{available?available.tag_name:state==='loading'?t.checking:t.noCurrentPreview}</strong></div>
        {available&&<a href={available.html_url}>{available.prerelease?t.preview:t.stable}<ArrowUpRight size={15}/></a>}
        {!available&&state==='unavailable'&&<a href={repo+'/releases'}>{t.allReleases}<ArrowUpRight size={15}/></a>}
      </div>
      <p className="hero-art-note">{t.conceptCaption}</p>
    </div>
  </section>
}
function Statistics({downloads,cloud,releaseState,language,t}:{downloads:number|null;cloud:ReturnType<typeof useCloudStats>;releaseState:ReturnType<typeof useReleases>['state'];language:Language;t:SiteCopy}){
  const {stats,state}=cloud;
  const number=(value:number)=>value.toLocaleString(locales[language]);
  const windowLabel=stats?stats.window_seconds%60===0?number(stats.window_seconds/60)+' '+t.minutes:number(stats.window_seconds)+' '+t.seconds:null;
  const registered=stats&&state==='ready'?stats.registered:null;
  const online=stats&&state==='ready'?stats.online:null;
  return <div className="metrics-panel wrap" aria-label={t.metricsLabel}>
    <div className="metric"><ArrowDownToLine size={19}/><div><strong>{downloads===null?'—':number(downloads)}</strong><span>{t.metricDownloads}</span></div></div>
    <div className="metric"><Users size={19}/><div><strong>{registered===null?'—':number(registered)}</strong><span>{t.metricProfiles}</span></div></div>
    <div className="metric"><Activity size={19}/><div><strong>{online===null?'—':number(online)}</strong><span>{windowLabel?t.metricOnline+' '+windowLabel:t.metricCloud}</span></div></div>
    <div className="metrics-note"><span className="status-light" data-active={(downloads!==null||registered!==null)&&'true'}/><span>{downloads===null&&registered===null?(state==='loading'||releaseState==='loading'?t.dataLoading:t.dataUnavailable):t.dataSources}</span></div>
  </div>
}
function Demo({t}:{t:SiteCopy}){
  const [active,setActive]=useState<DemoId>('dashboard');
  const item=demos.find(candidate=>candidate.id===active)!;
  const selected=t.demos[active];
  const dialog=useRef<HTMLDialogElement>(null);
  const opener=useRef<HTMLButtonElement>(null);
  const [imageOpen,setImageOpen]=useState(false);
  function choose(id:DemoId,focus=false){setActive(id);if(focus)document.getElementById('tab-'+id)?.focus({preventScroll:true})}
  function openImage(){setImageOpen(true);dialog.current?.showModal()}
  function closeImage(){dialog.current?.close()}
  return <section id="demo" className="section demo-section" aria-labelledby="demo-heading">
    <div className="wrap">
      <div className="section-heading"><Eyebrow>{t.demoEyebrow}</Eyebrow><div className="section-heading-row"><h2 id="demo-heading">{t.demoTitle}<br/><span>{t.demoAccent}</span></h2><p>{t.demoIntro}</p></div></div>
      <div className="product-stage">
        <div className="demo-rail">
          <div className="stage-evidence"><span className="preview-dot"/>{t.stageEvidence}</div>
          <div className="demo-menu" role="tablist" aria-label={t.demoTabLabel}>
            {demos.map((demo,index)=><button type="button" role="tab" id={'tab-'+demo.id} tabIndex={demo.id===active?0:-1} aria-selected={demo.id===active} aria-controls="demo-panel" key={demo.id} className={demo.id===active?'selected':''} onClick={()=>choose(demo.id)} onKeyDown={event=>{
              const next=event.key==='ArrowDown'||event.key==='ArrowRight'?(index+1)%demos.length:event.key==='ArrowUp'||event.key==='ArrowLeft'?(index+demos.length-1)%demos.length:event.key==='Home'?0:event.key==='End'?demos.length-1:null;
              if(next!==null){event.preventDefault();choose(demos[next].id,true)}
            }}><span className="demo-index" aria-hidden="true">{String(index+1).padStart(2,'0')}</span><demo.icon size={22} aria-hidden="true"/><span>{t.demos[demo.id].name}</span><ArrowUpRight className="tab-arrow" size={16} aria-hidden="true"/></button>)}
          </div>
        </div>
        <div className="demo-panel" id="demo-panel" role="tabpanel" aria-labelledby={'tab-'+item.id} tabIndex={0}>
          <div className="demo-visual"><button type="button" className="image-button" aria-label={t.zoomLabel+': '+selected.name} ref={opener} onClick={openImage}>
            <img src={asset('screens/'+item.image)} alt={t.appScreenshot+' — '+selected.name+'. '+t.demoData} width="1280" height="720" loading="lazy" decoding="async"/>
            <span className="zoom-badge"><Maximize2 size={17}/>{t.zoom}</span>
          </button></div>
          <div className="demo-caption"><div><span className="overline">{selected.category}</span><h3>{selected.headline}</h3></div><p>{selected.desc}</p></div>
          <p className="evidence-caption">{t.previewProfile} · {t.exampleData}</p>
        </div>
      </div>
      <dialog ref={dialog} className="screenshot-dialog" onClose={()=>{setImageOpen(false);opener.current?.focus()}} onClick={event=>{if(event.target===dialog.current)closeImage()}} aria-label={t.screenshotTitle+' — '+selected.name}>
        <div className="screenshot-modal-head"><div><b>{selected.name}</b><small>{t.previewProfile}</small></div><button type="button" className="icon-button" aria-label={t.closeScreenshot} onClick={closeImage}><X size={24}/></button></div>
        {imageOpen&&<img src={asset('screens/'+item.image)} alt={t.enlarged+' — '+selected.name} width="1280" height="720"/>}
      </dialog>
      <ol className="feature-line">{t.features.map((feature,index)=>{
        const Icon=[Clock3,Wallet,Target][index];
        return <li key={index}><div className="feature-index"><span>{String(index+1).padStart(2,'0')}</span><Icon size={27}/></div><h3>{feature.title}</h3><p>{feature.body}</p></li>;
      })}</ol>
    </div>
  </section>
}
function Ecosystem({t}:{t:SiteCopy}){
  return <section className="section ecosystem"><div className="wrap ecosystem-shell">
    <div className="ecosystem-art" aria-hidden="true"><img src={asset('nexora-mark.svg')} width="66" height="66" alt=""/><span className="ecosystem-connector"/><img src={asset('vexora-mark.svg')} width="66" height="66" alt=""/></div>
    <div className="ecosystem-copy"><Eyebrow>{t.ecosystemEyebrow}</Eyebrow><h2>{t.ecosystemTitle}<br/><span>{t.ecosystemAccent}</span></h2><p>{t.ecosystemBody}</p><a className="text-link" href={repo+'/blob/main/CHANGELOG.md'}>{t.roadmap}<ArrowUpRight size={17}/></a></div>
  </div></section>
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
  const sizeLabel=(url:string|undefined)=>{const size=chosen?.assets.find(file=>file.browser_download_url===url)?.size;return size&&size>0?' · '+(size/1048576).toFixed(1)+' MiB':'';};
  return <section id="download" className="section download-section" aria-labelledby="download-heading">
    <div className="wrap download-layout">
      <div className="download-copy"><Eyebrow>{t.downloadEyebrow}</Eyebrow>
        <h2 id="download-heading">{t.downloadTitle}<br/><span>{t.downloadAccent}</span></h2>
        <p>{t.downloadBody}</p>
        <div className="requirements"><div className="require-icon"><Monitor size={20}/></div><div><b>Windows x64</b><small>{t.requirement}</small></div></div>
        <a className="text-link" href={repo+'/blob/main/docs/USER_GUIDE.md'}>{t.guide} <ArrowUpRight size={16}/></a>
      </div>
      <div className="download-card surface">
        <div className="download-card-top"><div className="card-label"><span className="status-light" data-active={!!chosen&&'true'}/><span>{channel==='stable'?t.stableChannel:t.previewChannel}</span></div><span className="version-pill">{chosen?chosen.tag_name:state==='loading'?t.checking:'GitHub'}</span></div>
        <div className="segmented release-switch" role="group" aria-label={t.channelsLabel}><button type="button" aria-pressed={channel==='stable'} className={channel==='stable'?'selected':''} onClick={()=>setChannel('stable')}><Check size={16}/> {t.stable} {stable&&<small>{stable.tag_name.slice(1)}</small>}</button><button type="button" aria-pressed={channel==='preview'} className={channel==='preview'?'selected':''} onClick={()=>setChannel('preview')}><Sparkles size={16}/> {t.preview} {preview&&<small>{preview.tag_name.slice(1)}</small>}</button></div>
        {channel==='preview'&&chosen&&<p className="release-warning">{t.previewWarning}</p>}
        {setup?<a className="download-row recommended" href={setup}><span className="download-icon"><ArrowDownToLine size={23}/></span><span><span className="recommend-label">{t.recommend}</span><strong>{t.installer}</strong><small>Nexora-Setup.exe · Windows x64{sizeLabel(setup)}</small></span><ArrowDownToLine size={21}/></a>:chosenPage?<a className="download-row" href={chosenPage}><span className="download-icon"><Github size={23}/></span><span><strong>{t.officialRelease}</strong><small>{t.releaseFiles}</small></span><ExternalLink size={18}/></a>:<p className="release-warning" role="status">{state==='loading'?t.checking:state==='ready'?(channel==='stable'?t.noCurrentStable:t.noCurrentPreview):t.dataUnavailable}</p>}
        {portable&&<a className="download-row" href={portable}><span className="download-icon"><Box size={23}/></span><span><strong>{t.portable}</strong><small>{t.noInstall}{sizeLabel(portable)}</small></span><ArrowDownToLine size={20}/></a>}
        {zip&&<a className="download-row" href={zip}><span className="download-icon"><Box size={22}/></span><span><strong>{t.portableZip}</strong><small>{t.zipDesc}{sizeLabel(zip)}</small></span><ArrowDownToLine size={20}/></a>}
        <div className="verification">
          <span className="verification-icon"><ShieldCheck size={22}/></span><div><strong>{t.verification}</strong><p>{t.verificationBody}</p>
          <div className="verification-links">{hashes&&<a href={hashes}>SHA-256</a>}{signature&&<a href={signature}>{t.signature}</a>}{manifest&&<a href={manifest}>{t.manifest}</a>}<a href={repo+'/blob/main/UPDATER.md'}>{t.howVerify} <ArrowUpRight size={13}/></a></div></div>
        </div>
        <div className="download-bottom">{chosenPage&&<a href={chosenPage}>{t.releaseDetails} <ArrowUpRight size={14}/></a>}<a href={repo+'/releases'}>{t.allReleases} <ArrowUpRight size={14}/></a></div>
      </div>
    </div>
  </section>
}

function FAQ({t}:{t:SiteCopy}){return <section id="faq" className="section faq-section">{!donationUiEnabled&&<span id="supporters" className="legacy-help-anchor" aria-hidden="true"/>}<div className="wrap faq-layout"><div className="faq-heading"><Eyebrow>{t.faqEyebrow}</Eyebrow><h2>{t.faqTitle}<br/><span>{t.faqAccent}</span></h2><p>{t.faqBody}</p><a className="text-link" href={repo+'/issues'}><Github size={18}/>{t.githubIssues}<ArrowUpRight size={16}/></a></div><div className="faq-list">{t.faq.map(({q,a},index)=><details key={index}><summary>{q}<ChevronDown size={21}/></summary><p>{a}</p></details>)}</div></div></section>}
function Footer({t}:{t:SiteCopy}){return <footer className="site-footer"><div className="wrap"><div className="footer-main"><div><Brand t={t}/><p>{t.footerTagline}</p></div><div className="footer-group"><b>{t.application}</b><a href="#demo">{t.navDemo}</a><a href="#download">{t.navDownload}</a><a href={repo+'/issues'}>{t.githubIssues}<ArrowUpRight size={14}/></a>{donationUiEnabled&&<a href="#supporters">{t.community}</a>}</div><div className="footer-group"><b>{t.resources}</b><a href={repo}><Github size={16}/>{t.sourceCode}</a><a href={asset('privacy.html')}><LockKeyhole size={15}/>{t.privacy}</a></div></div><div className="footer-bottom"><span>© Shikami · NEXORA</span><span>{t.disclaimer}</span><a href="#top">{t.backTop}<ArrowUpRight size={14}/></a></div></div></footer>}
function App(){
  const [language,setLanguage]=useState<Language>(initialLanguage);
  const t=siteCopy[language];
  useEffect(()=>saveLanguage(language),[language]);
  useEffect(()=>{
    if(donationUiEnabled||location.hash!=='#supporters')return;
    const frame=requestAnimationFrame(()=>document.getElementById('faq')?.scrollIntoView({block:'start',behavior:'instant'}));
    return()=>cancelAnimationFrame(frame);
  },[]);
  const releaseInfo=useReleases(),cloud=useCloudStats();
  return <><span id="top" className="top-anchor" aria-hidden="true"/><a className="skip" href="#main">{t.skip}</a><Header t={t} language={language} setLanguage={setLanguage}/>
    <main id="main">
      <Hero stable={releaseInfo.stable} preview={releaseInfo.preview} state={releaseInfo.state} t={t}/>
      <Statistics t={t} downloads={releaseInfo.downloads} cloud={cloud} releaseState={releaseInfo.state} language={language}/>
      <Demo t={t}/><Ecosystem t={t}/><Download stable={releaseInfo.stable} preview={releaseInfo.preview} state={releaseInfo.state} t={t}/><FAQ t={t}/>
      {donationUiEnabled&&<Supporters language={language}/>}
    </main><Footer t={t}/></>
}
createRoot(document.getElementById('root')!).render(<StrictMode><App/></StrictMode>);
