// Local browser QA of actual built UI (real optics, synthetic Tauri IPC only).
// Set NEXORA_BASELINE=1 before applying the change to capture old corners.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile,mkdir} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {resolve,extname,sep,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {tmpdir} from 'node:os';
const {chromium}=createRequire(new URL('../package.json',import.meta.url))('playwright-core');
const root=resolve(fileURLToPath(new URL('../dist/',import.meta.url)));
const mime={'.html':'text/html','.css':'text/css','.js':'application/javascript','.ttf':'font/ttf','.woff2':'font/woff2','.svg':'image/svg+xml'};
const app=createServer(async(req,res)=>{
  try{
    const path=new URL(req.url,'http://127.0.0.1').pathname;
    const file=resolve(root,'.'+(path==='/'?'/index.html':path));
    if(!file.startsWith(root+sep))return res.writeHead(404).end();
    res.writeHead(200,{'Content-Type':mime[extname(file)]??'application/octet-stream'}).end(await readFile(file));
  }catch{res.writeHead(404).end();}
});
await new Promise(resolve=>app.listen(0,'127.0.0.1',resolve));
const origin='http://127.0.0.1:'+app.address().port;
const baseline=process.env.NEXORA_BASELINE==='1',label=baseline?'before':'after';
const out=process.env.NEXORA_CORNER_QA_OUTPUT??join(tmpdir(),'nexora-main-corner-qa');
await mkdir(out,{recursive:true});
let browser;
try{
  browser=await chromium.launch({executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE,headless:true,args:['--no-sandbox','--disable-dev-shm-usage']});
  const page=await browser.newPage({viewport:{width:1280,height:800},reducedMotion:'reduce',deviceScaleFactor:1});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
  const fixtureInit=()=>{
    const params=new URL(location.href).searchParams;
    const startup=params.has('startup');
    const workspace={server:'Phoenix',nickname:'Демо · QA',accounts:[{id:'cash',name:'Наличные',balance:'1354200',available:true}],archived:[],capital:'1354200',available:'1354200',
      deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},
      farm:[],assets:[],days:[],achievements:[],game:false,advanced:false,templates:[],cloudActive:false,lastReconciliation:null,lastAccount:'cash'};
    const prefs={ui_experimental_glass:'1',ui_effects:'balanced',ui_window_opacity:'100',ui_glass_blur:'65',ui_fx_enabled:'1',ui_star_dismissed:'1',ui_reduced_motion:'1'};
    if(params.has('testDefaults')||startup)delete prefs.ui_window_opacity;
    if(startup&&params.has('optout'))prefs.ui_glass_system_blur='0';
    const callbacks=new Map(),listeners=new Map();let next=1;
    const state=window.fixture={workspace,prefs,serviceCalls:[],nativeCalls:[],health:{storage:true,ai:true},hold:false,release:null,online:true,maximized:false};
    Object.defineProperty(navigator,'onLine',{configurable:true,get:()=>state.online});
    state.emit=(event,payload)=>{for(const [id,entry] of listeners)if(entry.event===event)callbacks.get(entry.handler)?.({event,id,payload});};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(event,id){listeners.delete(id)}};
    window.__TAURI_INTERNALS__={transformCallback:fn=>{const id=next++;callbacks.set(id,fn);return id;},invoke:async(command,args)=>{
      if(command==='plugin:event|listen'){const id=next++;listeners.set(id,args);return id;}
      if(command==='plugin:event|unlisten'){listeners.delete(args.eventId);return null;}
      if(command==='bootstrap')return {locale:'ru',server:startup?null:workspace.server,nickname:startup?null:workspace.nickname,cloudAvailable:false,cloudActive:false,cloudPromptDismissed:true};
      if(command==='workspace')return structuredClone(workspace);
      if(command==='preferences')return {...prefs};
      if(command==='action'&&args.name==='advanced'){workspace.advanced=args.data.enabled;return null;}
      if(command==='action'&&args.name==='preference'){prefs[args.data.key]=args.data.value;return null;}
      if(command==='native'){
        state.nativeCalls.push({name:args.name,data:structuredClone(args.data)});
        if(args.name==='window-state')state.emit('nexora-window-state',state.maximized);
        if(args.name==='maximize'){state.maximized=!state.maximized;state.emit('nexora-window-state',state.maximized);}
        if(args.name==='backdrop-radius')return args.data.strength>0?(params.has('fallback')?{state:'fallback',reason:'server-policy'}:{state:'active'}):{state:'clear'};
        return null;
      }
      if(command==='cloud'&&args.name==='status')return {available:true,enabled:false,connected:false,staged:false,status:{pending:0,conflicts:0},conflicts:[],stockRejections:[]};
      if(command==='google_drive'&&args.name==='status')return {available:false,connected:false};
      if(command==='get_vexora_status')return {state:'idle',detail:null};
      if(command==='assistant'&&args.name==='services'){
        const response=structuredClone(state.health);state.serviceCalls.push({server:workspace.server,at:Date.now()});
        if(state.hold)await new Promise(resolve=>state.release=resolve);
        if(response==='throw')throw Error('synthetic IPC failure');
        return response;
      }
      if(command==='update_command'&&args.name==='status')return {current_version:'0.6.0'};
      if(command==='update_command'&&args.name==='check')return {status:'up_to_date'};
      return null;
    }};
  };
  await page.addInitScript(fixtureInit);
  if(!baseline)await page.clock.install();
  await page.goto(origin+'/');await page.locator('.simple-dashboard').waitFor();
  await page.locator('.nexora-workspace .lg-host .lg-view').first().waitFor();
  await page.waitForFunction(()=>Array.from(document.querySelectorAll('feDisplacementMap')).some(node=>Number(node.getAttribute('scale'))!==0));
  const corners=async name=>{await page.waitForTimeout(250);await page.screenshot({path:join(out,label+'-'+name+'.png'),omitBackground:true,animations:'disabled'});};
  const dot=page.locator('.service-indicator .server-dot'),serviceButton=page.locator('.service-indicator');
  if(baseline){
    assert.equal(await dot.getAttribute('data-state'),'unknown');
    assert.equal(await page.evaluate(()=>window.fixture.serviceCalls.length),0);
  }else{
    await dot.locator('xpath=.').waitFor();
    await page.waitForFunction(()=>document.querySelector('.service-indicator .server-dot')?.dataset.state==='ready');
    assert.equal(await page.evaluate(()=>window.fixture.serviceCalls.length),1,'one startup probe without a click');
    const geometry=await page.evaluate(()=>({shell:getComputedStyle(document.querySelector('#app')).borderTopLeftRadius,frame:getComputedStyle(document.querySelector('.main-glass-frame')).borderTopLeftRadius}));
    assert.deepEqual(geometry,{shell:'26px',frame:'26px'});
  }
  await corners('desktop');
  await page.setViewportSize({width:600,height:450});await corners('compact');
  assert.equal(await page.locator('body').evaluate(el=>el.scrollWidth<=innerWidth+1),true);
  await page.setViewportSize({width:1280,height:800});
  await page.getByRole('button',{name:'Расширенный',exact:true}).click();await page.locator('.finance-dashboard').waitFor();
  await corners('advanced');
  await page.locator('.sidebar').getByRole('button',{name:'Настройки',exact:true}).click();
  await page.locator('details.appearance-advanced').waitFor();
  if(!await page.locator('details.appearance-advanced').evaluate(el=>el.open))await page.locator('details.appearance-advanced summary').click();
  await page.getByLabel('Прозрачность фона окна').fill('35');await corners('translucent');
  if(!baseline){
    assert.equal(await page.evaluate(()=>document.documentElement.style.getPropertyValue('--window-alpha')),'0.65');
    assert.equal(await page.locator('.main-glass-frame .lg-view,.main-glass-frame.lg-host').count(),0,'No second tinted viewport-wide optical plane');
    const blurToggle=page.getByRole('switch',{name:'Размытие рабочего стола и окон Windows'});
    assert.equal(await blurToggle.isChecked(),false);
    await blurToggle.check();
    await page.waitForFunction(()=>window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength===45));
    await page.getByRole('switch',{name:'Интерактивные FX',exact:true}).click();
    await page.waitForFunction(()=>document.documentElement.dataset.fx==='off');
    assert.equal(await page.evaluate(()=>document.documentElement.style.getPropertyValue('--window-alpha')),'0.65');
    await corners('translucent-fx-off');
    await page.getByRole('switch',{name:'Интерактивные FX',exact:true}).click();
  }
  await page.getByLabel('Прозрачность фона окна').fill('0');
  await corners('settings');
  if(!baseline){
    // Existing minimize/maximize control and native double-use remain; the
    // actual shell/optical edge switch to a square maximized state together.
    await page.getByRole('button',{name:'Развернуть',exact:true}).click();
    await page.waitForFunction(()=>document.documentElement.dataset.windowMaximized==='1');
    assert.deepEqual(await page.evaluate(()=>[getComputedStyle(document.querySelector('#app')).borderTopLeftRadius,getComputedStyle(document.querySelector('.main-glass-frame')).borderTopLeftRadius]),['0px','0px']);
    await corners('maximized');
    await page.getByRole('button',{name:'Развернуть',exact:true}).click();
    await page.waitForFunction(()=>document.documentElement.dataset.windowMaximized==='0');
    assert.equal(await page.locator('#app').evaluate(el=>getComputedStyle(el).borderTopLeftRadius),'26px');
    // Manual click immediately, but do not send duplicates while pending.
    await page.evaluate(()=>window.fixture.hold=true);
    const initial=await page.evaluate(()=>window.fixture.serviceCalls.length);
    await serviceButton.click();await page.waitForFunction(n=>window.fixture.serviceCalls.length===n+1,initial);
    await serviceButton.click();assert.equal(await page.evaluate(()=>window.fixture.serviceCalls.length),initial+1);
    // Active server changes while previous probe is in flight: old reply
    // never paints it ready; queue exactly one fresh request on completion.
    await page.evaluate(()=>{window.fixture.workspace.server='Dallas';window.fixture.emit('nexora-refresh',null);});
    await page.waitForFunction(()=>document.querySelector('.sidebar-profile')?.textContent.includes('Dallas'));
    await page.waitForFunction(()=>document.querySelector('.service-indicator .server-dot')?.dataset.state==='unknown');
    await page.evaluate(()=>{window.fixture.hold=false;window.fixture.health={storage:false,ai:true};window.fixture.release();});
    await page.waitForFunction(()=>document.querySelector('.service-indicator .server-dot')?.dataset.state==='error');
    assert.equal(await page.evaluate(()=>window.fixture.serviceCalls.length),initial+2);
    assert.equal(await page.evaluate(()=>window.fixture.serviceCalls.at(-1).server),'Dallas');
    // IPC failure/unknown data are not reported as confirmed down/up.
    await page.evaluate(()=>window.fixture.health='throw');await serviceButton.click();
    await page.waitForFunction(()=>document.querySelector('.service-indicator .server-dot')?.dataset.state==='unknown');
    await page.evaluate(()=>window.fixture.health={storage:true,ai:true});await serviceButton.click();
    await page.waitForFunction(()=>document.querySelector('.service-indicator .server-dot')?.dataset.state==='ready');
    const beforeThrottle=await page.evaluate(()=>window.fixture.serviceCalls.length);
    await page.evaluate(()=>window.dispatchEvent(new Event('focus')));
    await page.waitForTimeout(100);
    assert.equal(await page.evaluate(()=>window.fixture.serviceCalls.length),beforeThrottle);
    // A stale status must become gray before a slow new request can finish.
    await page.evaluate(()=>window.fixture.hold=true);
    await page.clock.fastForward(6*60*1000);
    await page.waitForFunction(()=>document.querySelector('.service-indicator .server-dot')?.dataset.state==='stale');
    await page.waitForFunction(n=>window.fixture.serviceCalls.length===n+1,beforeThrottle);
    await page.evaluate(()=>{window.fixture.hold=false;window.fixture.release();});
    await page.waitForFunction(()=>document.querySelector('.service-indicator .server-dot')?.dataset.state==='ready');
    const beforeOffline=await page.evaluate(()=>window.fixture.serviceCalls.length);
    await page.evaluate(()=>{window.fixture.online=false;window.dispatchEvent(new Event('offline'));});
    await page.waitForFunction(()=>document.querySelector('.service-indicator .server-dot')?.dataset.state==='stale');
    await serviceButton.click();assert.equal(await page.evaluate(()=>window.fixture.serviceCalls.length),beforeOffline);
    await page.evaluate(()=>{window.fixture.online=true;window.dispatchEvent(new Event('online'));});
    await page.waitForFunction(()=>document.querySelector('.service-indicator .server-dot')?.dataset.state==='ready');
    assert.equal(await page.evaluate(()=>window.fixture.serviceCalls.length),beforeOffline+1);
    // Advance time and run the actual installed timer (no manual click/focus).
    const beforeTimer=await page.evaluate(()=>window.fixture.serviceCalls.length);
    await page.clock.fastForward(121_000);
    await page.waitForFunction(n=>window.fixture.serviceCalls.length===n+1,beforeTimer);
    await page.clock.fastForward(31_000);
    assert.equal(await page.evaluate(()=>window.fixture.serviceCalls.length),beforeTimer+1);
    // New/missing preferences use visible desktop glass without overriding any
    // saved 100% opacity or explicit system-blur off.
    await page.goto(origin+'/?testDefaults=1');
    await page.locator('.simple-dashboard').waitFor();
    await page.waitForFunction(()=>document.documentElement.style.getPropertyValue('--window-alpha')==='0.7');
    await page.waitForFunction(()=>window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength===0));
    assert.equal(await page.evaluate(()=>window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength>0)),false);
    await page.locator('.nexora-workspace .lg-host .lg-view').first().waitFor();
    await corners('default-transparent');
    await page.locator('.bottom-nav').getByRole('button',{name:'Ещё',exact:true}).click();
    await page.locator('.more-grid').getByRole('button',{name:'Настройки',exact:true}).click();
    assert.equal(await page.getByLabel('Прозрачность фона окна').inputValue(),'30');
    assert.equal(await page.getByLabel('Прозрачность фона окна').isVisible(),true);
    assert.equal(await page.getByRole('switch',{name:'Размытие рабочего стола и окон Windows'}).isChecked(),false);
    assert.equal(await page.locator('details.appearance-advanced').evaluate(node=>node.open),false);
  }
  if(!baseline){
    // Real built startup/recovery surface at desktop physical scale. The
    // native mock only records the requested backdrop; it makes no claim
    // to have measured Windows blur. Inspect actual CSS alpha and controls.
    for(const dpr of [1,1.25,1.5]){
      const startupPage=await browser.newPage({viewport:{width:Math.round(1280/dpr),height:Math.round(800/dpr)},deviceScaleFactor:dpr,reducedMotion:'reduce'});
      startupPage.setDefaultTimeout(15000);
      startupPage.on('pageerror',e=>errors.push(e.message));
      await startupPage.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
      await startupPage.addInitScript(fixtureInit);
      try{
        await startupPage.goto(origin+'/?startup=1&fallback=1');
        await startupPage.locator('.welcome-shell').waitFor();
        await startupPage.waitForFunction(()=>document.documentElement.dataset.mainStage==='startup'&&window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength===40));
        const actual=await startupPage.evaluate(()=>{
          const ctx=document.createElement('canvas').getContext('2d');
          const alpha=selector=>{
            ctx.clearRect(0,0,1,1);ctx.fillStyle=getComputedStyle(document.querySelector(selector)).backgroundColor;
            ctx.fillRect(0,0,1,1);return ctx.getImageData(0,0,1,1).data[3]/255;
          };
          const controls=[...document.querySelectorAll('.window-controls button')];
          return {dpr:devicePixelRatio,app:alpha('#app'),chrome:alpha('.titlebar'),
            controls:controls.length===3&&controls.every(el=>{
              const r=el.getBoundingClientRect();
              return r.width>=30&&r.height>=30&&r.left>=0&&r.right<=innerWidth&&r.top>=0&&r.bottom<=42&&document.elementFromPoint(r.left+r.width/2,r.top+r.height/2)?.closest('button')===el;
            }),rim:getComputedStyle(document.querySelector('.main-glass-frame')).borderTopWidth,
            preference:window.fixture.prefs.ui_glass_system_blur??null};
        });
        assert.ok(actual.dpr===dpr&&actual.app>=.84&&actual.chrome>=.94&&actual.controls&&actual.rim==='0px'&&actual.preference===null,JSON.stringify(actual));
        await startupPage.screenshot({path:join(out,'startup-'+dpr+'.png'),omitBackground:true,animations:'disabled'});
        await startupPage.goto(origin+'/?startup=1&optout=1');
        await startupPage.locator('.welcome-shell').waitFor();
        await startupPage.waitForFunction(()=>window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength===0));
        assert.equal(await startupPage.evaluate(()=>window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength>0)),false,'Explicit opt-out remains off before login');
      }finally{await startupPage.close();}
    }
  }
  assert.deepEqual(errors,[]);
  console.log(baseline?'PASS original baseline screenshots; indicator initially gray with zero probes': 'PASS rounded glass/background at desktop/compact, settings/opacity, max/restore; startup service poll, single-flight, server changes, malformed reply, stale/offline, manual and periodic throttle');
}finally{await browser?.close();await new Promise(resolve=>app.close(resolve));}
