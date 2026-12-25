// In-process browser QA for the NEXORA launcher and its cross-origin handshake.
// This does not execute Tauri, launch VEXORA.exe, or use real market data.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {extname, sep} from 'node:path';
import {fileURLToPath} from 'node:url';

const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const dist=new URL('../ui/dist/',import.meta.url);
const root=fileURLToPath(dist);
const mime={'.html':'text/html','.css':'text/css','.js':'application/javascript','.ttf':'font/ttf','.svg':'image/svg+xml'};
const token='offline-browser-fixture-123456789abcdef0123456789';
const listen=server=>new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
const origin=server=>'http://127.0.0.1:'+server.address().port;
const app=createServer(async(req,res)=>{
  try{
    const relative=new URL(req.url,'http://127.0.0.1').pathname.slice(1)||'index.html';
    const file=fileURLToPath(new URL(relative,dist));
    if(!file.startsWith(root.endsWith(sep)?root:root+sep))return res.writeHead(404).end();
    const bytes=await readFile(file);
    // Mirror the narrow iframe source policy expected in native NEXORA.
    res.writeHead(200,{'Content-Type':mime[extname(file)]??'application/octet-stream',
      'Content-Security-Policy':"frame-src http://127.0.0.1:*; object-src 'none'"}).end(bytes);
  }catch{res.writeHead(404).end();}
});
await listen(app);
const appOrigin=origin(app);
const child=createServer((req,res)=>{
  res.writeHead(200,{'Content-Type':'text/html','Content-Security-Policy':"frame-ancestors "+appOrigin});
  res.end('<!doctype html><html><body><h1>Offline VEXORA fixture</h1><script>'+
    'window.authCount=0;window.hostFx=null;window.hostAppearanceCount=0;window.fixtureReady=()=>parent.postMessage({type:"vexora:ready",protocol:1},'+JSON.stringify(appOrigin)+');'+
    'addEventListener("message",e=>{if(e.source!==parent||e.origin!=='+JSON.stringify(appOrigin)+')return;'+
    'if(e.data?.type==="vexora:host-appearance"&&e.data.protocol===1&&document.body.dataset.authenticated==="yes"&&typeof e.data.visual_fx==="boolean"){window.hostFx=e.data.visual_fx;window.hostAppearanceCount++;return;}'+
    'if(e.data?.type!=="vexora:auth"||e.data.protocol!==1)return;window.authCount++;'+
    'if(e.data.token==='+JSON.stringify(token)+'){document.body.dataset.authenticated="yes";'+
    'parent.postMessage({type:"vexora:authenticated",protocol:1},'+JSON.stringify(appOrigin)+')}});'+
    '</script></body></html>');
});
await listen(child);
let browser;
try{
  browser=await chromium.launch({
    executablePath:process.env.NEXORA_TEST_CHROMIUM||'/usr/bin/chromium',
    headless:true,args:['--no-sandbox'],
  });
  const page=await browser.newPage({viewport:{width:1280,height:800}});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(({token,childOrigin})=>{
    if(window!==window.top)return;
    const workspace={
      server:'Phoenix',nickname:'Fixture',accounts:[],archived:[],capital:'0',available:'0',
      deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},
      farm:[],assets:[],days:[],achievements:[],game:false,advanced:false,templates:[],cloudActive:true,
      lastReconciliation:null, lastAccount:null,
    };
    window.fixture={state:'idle',invalid:false,hold:false,launches:0,stops:0,nativeSerial:0};
    const prefs={ui_experimental_glass:'0',ui_fx_enabled:localStorage.getItem('qa-fx')??'1'};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(){}};
    window.__TAURI_INTERNALS__={transformCallback:()=>1,invoke:async(command,args)=>{
      if(command==='bootstrap')return {locale:new URL(location.href).searchParams.get('testLocale')??'ru',server:'Phoenix',cloudActive:true};
      if(command==='workspace')return workspace;
      if(command==='history')return [];
      if(command==='cloud'&&args.name==='status')return {available:true,enabled:true,connected:true,staged:false,status:{pending:0,conflicts:0},conflicts:[],stockRejections:[]};
      if(command==='cloud'&&args.name==='privacy')return {};
      if(command==='google_drive'&&args.name==='status')return {available:true,connected:true};
      if(command==='preferences')return {...prefs};
      if(command==='action'&&args.name==='preference'){
        if(args.data.key==='ui_fx_enabled'){if(!['0','1'].includes(args.data.value))throw Error('invalid FX');prefs.ui_fx_enabled=args.data.value;localStorage.setItem('qa-fx',args.data.value);}
        return null;
      }
      if(command==='action'&&args.name==='advanced'){workspace.advanced=args.data.enabled;return null;}
      // Explicit synthetic server entitlement; native admission tested separately.
      if(command==='get_vexora_access')return {authorized:true,remaining_ms:59000};
      if(command==='get_vexora_status')return {state:window.fixture.state,detail:null};
      if(command==='start_vexora'){
        const id=++window.fixture.nativeSerial;
        window.fixture.launches++;window.fixture.state='starting';
        if(window.fixture.hold)await new Promise(resolve=>setTimeout(resolve,500));
        if(id!==window.fixture.nativeSerial&&!window.fixture.ignoreCancel)throw Error('fixture start cancelled');
        window.fixture.state='running';
        return {url:window.fixture.invalid?'https://example.invalid/':childOrigin+'/',token,generation:'fixture-session'};
      }
      if(command==='stop_vexora'){window.fixture.stops++;if(window.fixture.stopFails)throw Error('fixture stop failed');window.fixture.nativeSerial++;window.fixture.state='idle';return {state:'idle',detail:null};}
      if(command==='update_command'&&args.name==='status')return {current_version:'0.6.0-rc.14'};
      if(command==='update_command'&&args.name==='check')return {status:'up_to_date'};
      if(command==='assistant'&&args.name==='services')return {storage:true,ai:true};
      return null;
    }};
  },{token,childOrigin:origin(child)});
  await page.goto(appOrigin);
  const bottom=page.locator('.bottom-nav');
  const tabs=page.locator('.app-tabs');
  const nexoraTab=page.getByRole('tab',{name:'NEXORA',exact:true});
  const vexoraTab=page.getByRole('tab',{name:'VEXORA',exact:true});
  const closeTab=page.getByRole('button',{name:'Закрыть вкладку VEXORA и остановить ядро',exact:true});
  const openCore=page.getByRole('button',{name:'Открыть VEXORA',exact:true});
  await bottom.waitFor();await page.waitForFunction(()=>document.documentElement.dataset.fx==='on');assert.equal(await tabs.count(),0,'Tabs appeared before opening VEXORA');
  await page.getByRole('button',{name:'Записать доход',exact:true}).waitFor();
  assert.ok(await page.getByRole('button',{name:'Записать доход',exact:true}).innerText().then(t=>t.includes('Полученные деньги в игре')));
  await page.getByRole('button',{name:'Создать цель',exact:true}).click();
  const goalDialog=page.getByRole('dialog').filter({hasText:'Новая цель'});await goalDialog.waitFor();
  assert.equal(await goalDialog.getByLabel('Сделать главной целью').isChecked(),true);
  await page.keyboard.press('Escape');await goalDialog.waitFor({state:'hidden'});
  await page.getByRole('button',{name:'Все операции',exact:true}).click();await page.getByRole('main',{name:'История',exact:true}).waitFor();
  await bottom.getByRole('button',{name:'Сегодня',exact:true}).click();
  await page.locator('.simple-balance').hover();
  await page.locator('.cursor-glow[data-lit=true]').waitFor();
  await page.evaluate(()=>document.documentElement.dataset.effects='minimal');
  await page.locator('.cursor-glow').waitFor({state:'hidden'});
  await page.evaluate(()=>{document.documentElement.dataset.effects='balanced';document.documentElement.classList.add('reduce-motion');});
  await page.locator('.simple-balance').hover();
  assert.equal(await page.locator('.cursor-glow').isVisible(),false);
  await page.evaluate(()=>document.documentElement.classList.remove('reduce-motion'));
  const triggerWave=async expected=>{
    const target=page.locator('.simple-tools button');await target.scrollIntoViewIfNeeded();
    const box=await target.boundingBox();assert.ok(box);
    await page.mouse.move(box.x+box.width/2,box.y+box.height/2);await page.mouse.down();
    if(expected){await page.locator('.fx-wave[data-active=true]').waitFor({state:'visible'});assert.equal(await page.locator('.fx-wave-ring').evaluate(el=>el.getAnimations().length),1);}
    else assert.equal(await page.locator('.fx-wave').isVisible(),false);
    await page.mouse.up();
    await page.locator('.fx-wave').waitFor({state:'hidden'});
    assert.equal(await page.locator('.fx-wave-ring').evaluate(el=>el.getAnimations().length),0);
  };
  await triggerWave(true);
  await page.evaluate(()=>{document.documentElement.dataset.glassAdaptive='1';document.documentElement.dataset.glassGame='1';});
  await triggerWave(false);
  await page.evaluate(()=>{document.documentElement.dataset.glassAdaptive='0';document.documentElement.dataset.glassGame='0';});
  const openSettings=async()=>{await bottom.getByRole('button',{name:'Ещё',exact:true}).click();await page.locator('.more-grid').getByRole('button',{name:'Настройки',exact:true}).click();};
  const fx=page.getByRole('switch',{name:'Интерактивные FX',exact:true});
  await openSettings();await page.locator('.simple-account-card').waitFor();
  await page.locator('.simple-account-card button').click();await page.getByRole('main',{name:'Мой профиль',exact:true}).waitFor();
  await openSettings();await page.locator('.simple-account-card').waitFor();
  assert.equal(await page.getByRole('heading',{name:'Облачный профиль'}).count(),0);
  assert.equal(await page.getByRole('button',{name:'Экспорт CSV',exact:true}).count(),0);
  assert.equal(await page.locator('details.appearance-advanced').evaluate(el=>el.open),false);
  await page.getByRole('button',{name:'Расширенный',exact:true}).click();
  await page.getByRole('heading',{name:'Облачный профиль'}).waitFor();
  assert.equal(await page.getByRole('button',{name:'Экспорт CSV',exact:true}).count(),1);
  await page.getByRole('button',{name:'Простой',exact:true}).click();await page.locator('.simple-account-card').waitFor();
  assert.equal(await page.getByRole('heading',{name:'Облачный профиль'}).count(),0);
  await fx.click();await page.waitForFunction(()=>document.documentElement.dataset.fx==='off');
  assert.equal(await page.evaluate(()=>localStorage.getItem('qa-fx')),'0');
  await page.reload();await bottom.waitFor();await page.waitForFunction(()=>document.documentElement.dataset.fx==='off');
  await page.locator('.simple-balance').hover();assert.equal(await page.locator('.cursor-glow').isVisible(),false);
  await triggerWave(false);
  await openSettings();assert.equal(await fx.isChecked(),false);await fx.click();await page.waitForFunction(()=>document.documentElement.dataset.fx==='on');
  await bottom.getByRole('button',{name:'Сегодня',exact:true}).click();await triggerWave(true);

  await bottom.getByRole('button',{name:'Ещё',exact:true}).click();
  await page.locator('.more-grid').getByRole('button',{name:'VEXORA',exact:true}).click();
  await vexoraTab.waitFor();assert.equal(await vexoraTab.getAttribute('aria-selected'),'true');
  assert.equal(await bottom.isVisible(),false);assert.equal(await page.evaluate(()=>window.fixture.launches),0);
  await openCore.click();
  const iframe=page.locator('iframe[title="VEXORA"]');
  await iframe.waitFor({state:'attached'});
  let childFrame=await (await iframe.elementHandle()).contentFrame();
  await childFrame.waitForFunction(()=>typeof window.fixtureReady==='function');
  // Neither fake ready with incorrect Window nor correct Window + foreign
  // origin can solicit a bearer. An unsolicited acknowledgement also fails.
  await page.evaluate(childOrigin=>{
    const target=document.querySelector('iframe[title="VEXORA"]').contentWindow;
    const ready={type:'vexora:ready',protocol:1};
    window.dispatchEvent(new MessageEvent('message',{data:ready,origin:childOrigin,source:window}));
    window.dispatchEvent(new MessageEvent('message',{data:ready,origin:'http://127.0.0.1:1',source:target}));
    window.dispatchEvent(new MessageEvent('message',{data:{type:'vexora:authenticated',protocol:1},origin:childOrigin,source:target}));
  },origin(child));
  await page.waitForTimeout(150);
  assert.equal(await childFrame.evaluate(()=>window.authCount),0);
  assert.equal(await childFrame.evaluate(()=>window.hostAppearanceCount),0);
  assert.equal(await iframe.evaluate(node=>getComputedStyle(node).visibility),'hidden');
  await childFrame.evaluate(()=>window.fixtureReady());
  await page.locator('.app-tab-status[data-phase=active]').waitFor();
  assert.equal(await childFrame.evaluate(()=>document.body.dataset.authenticated),'yes');
  assert.equal(await childFrame.evaluate(()=>window.authCount),1);
  await childFrame.waitForFunction(()=>window.hostFx===true);
  assert.equal(await childFrame.evaluate(()=>window.hostAppearanceCount),1);
  assert.equal(await iframe.getAttribute('src'),origin(child)+'/');
  assert.equal(await iframe.getAttribute('sandbox'),'allow-scripts allow-same-origin allow-forms allow-downloads');
  assert.equal(await page.evaluate(value=>document.documentElement.outerHTML.includes(value)||
       JSON.stringify({...localStorage,...sessionStorage}).includes(value),token),false);
  // Tabs change visibility only: keep the authenticated cross-origin frame.
  const sameFrame=await iframe.elementHandle();
  await nexoraTab.click();assert.equal(await iframe.isVisible(),false);
  await page.evaluate(()=>document.documentElement.dataset.fx='off');
  await childFrame.waitForFunction(()=>window.hostFx===false,undefined,{polling:100});
  await page.evaluate(()=>document.documentElement.dataset.fx='on');
  await childFrame.waitForFunction(()=>window.hostFx===true,undefined,{polling:100});
  assert.equal(await childFrame.evaluate(()=>window.authCount),1);
  assert.equal(await childFrame.evaluate(()=>window.hostAppearanceCount),3);
  await vexoraTab.click();
  async function checkGeometry(){
    const r=await page.evaluate(()=>{const f=document.querySelector('iframe[title="VEXORA"]').getBoundingClientRect(),h=document.querySelector('.titlebar').getBoundingClientRect();return {left:f.left,top:f.top,width:f.width,height:f.height,headerBottom:h.bottom,vw:innerWidth,vh:innerHeight};});
    assert.ok(Math.abs(r.left)<1&&Math.abs(r.top-r.headerBottom)<1&&Math.abs(r.width-r.vw)<1&&Math.abs(r.height-(r.vh-r.headerBottom))<1,JSON.stringify(r));
  }
  for(const [width,height] of [[1280,800],[900,600],[600,450]])for(const scale of [1,1.25,1.5]){
    await page.setViewportSize({width,height});await page.evaluate(scale=>document.documentElement.style.setProperty('--ui-scale',String(scale)),scale);
    await checkGeometry();
    await nexoraTab.click();assert.equal(await iframe.count(),1);assert.equal(await iframe.isVisible(),false);
    const chrome=await page.evaluate(()=>{const r=q=>document.querySelector(q).getBoundingClientRect();return {tabs:r('.app-tabstrip').right,mode:r('.mode-switch').left,modeRight:r('.mode-switch').right,controls:r('.window-controls').left,controlsRight:r('.window-controls').right,w:innerWidth};});
    assert.ok(chrome.tabs<=chrome.mode+1&&chrome.modeRight<=chrome.controls+1&&chrome.controlsRight<=chrome.w,JSON.stringify(chrome));
    await vexoraTab.click();await checkGeometry();
  }
  await page.setViewportSize({width:1280,height:800});await page.evaluate(()=>document.documentElement.style.setProperty('--ui-scale','1'));
  await nexoraTab.click();assert.equal(await bottom.isVisible(),true);
  await page.getByRole('main',{name:'Ещё',exact:true}).waitFor();
  assert.equal(await page.evaluate(()=>window.fixture.state),'running');
  await page.getByRole('button',{name:'Расширенный',exact:true}).click();
  await page.locator('.sidebar').waitFor();
  await nexoraTab.focus();await nexoraTab.press('ArrowRight');
  assert.equal(await vexoraTab.getAttribute('aria-selected'),'true');
  assert.equal(await sameFrame.evaluate(el=>el===document.querySelector('iframe[title="VEXORA"]')),true);
  assert.equal(await childFrame.evaluate(()=>window.authCount),1);
  assert.equal(await page.evaluate(()=>window.fixture.launches),1);
  await closeTab.click();await tabs.waitFor({state:'detached'});
  assert.equal(await iframe.count(),0);assert.equal(await page.evaluate(()=>window.fixture.stops),1);
  const enterVexora=()=>page.locator('.sidebar').getByRole('button',{name:'VEXORA',exact:true}).click();
  await enterVexora();await openCore.click();await iframe.waitFor({state:'attached'});
  childFrame=await (await iframe.elementHandle()).contentFrame();await childFrame.waitForFunction(()=>typeof window.fixtureReady==='function');await childFrame.evaluate(()=>window.fixtureReady());
  await page.locator('.app-tab-status[data-phase=active]').waitFor();
  await page.evaluate(()=>window.fixture.stopFails=true);await closeTab.click();
  await page.locator('.module-status.failed').waitFor();assert.equal(await tabs.count(),1);
  await page.evaluate(()=>window.fixture.stopFails=false);await closeTab.click();await tabs.waitFor({state:'detached'});
  // A late native response after stop must also be drained and stopped.
  await enterVexora();await page.evaluate(()=>{window.fixture.hold=true;window.fixture.ignoreCancel=true;});
  await openCore.click();await page.locator('.app-tab-status[data-phase=starting]').waitFor();
  await closeTab.click();await tabs.waitFor({state:'detached'});
  assert.equal(await iframe.count(),0);assert.equal(await page.evaluate(()=>window.fixture.state),'idle');
  await page.evaluate(()=>{window.fixture.hold=false;window.fixture.ignoreCancel=false;window.fixture.invalid=true;});
  await enterVexora();await openCore.click();await page.getByRole('button',{name:'Подключиться заново'}).waitFor();
  assert.equal(await iframe.count(),0);await closeTab.click();await tabs.waitFor({state:'detached'});
  await page.evaluate(()=>{window.fixture.state='not_installed';window.fixture.invalid=false;});
  await enterVexora();await page.getByRole('button',{name:'Проверить наличие'}).waitFor();
  assert.equal(await iframe.count(),0);await closeTab.click();await tabs.waitFor({state:'detached'});
  await page.locator('.sidebar').getByRole('button',{name:'Сегодня',exact:true}).click();
  assert.equal(errors.length,0,errors.join('\n'));
  console.log('PASS full-window tabs, keyboard and 100/125/150% chrome, cursor glow quality gating, isolated handshake, forged message/URL rejection, retained iframe, stop failure/retry, late-start cancellation, unavailable state.');
}finally{
  await browser?.close();
  app.close();child.close();
}
