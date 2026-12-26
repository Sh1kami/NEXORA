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
    const prefs={ui_experimental_glass:'1',ui_effects:'balanced',ui_window_opacity:'100',ui_glass_system_blur:'0',ui_glass_blur:'65',ui_fx_enabled:'1',ui_star_dismissed:'1',ui_reduced_motion:'1'};
    if(params.has('testDefaults')||startup){delete prefs.ui_window_opacity;delete prefs.ui_glass_system_blur;}
    if(params.has('oldTheme'))Object.assign(prefs,{ui_theme:'graphite',ui_window_opacity:'65',ui_glass_system_blur:'0',ui_neon:'1',ui_neon_animation:'1'});
    if(params.get('view')==='widget')Object.assign(prefs,{ui_theme:'ocean',ui_neon:'1',ui_neon_animation:'1',ui_reduced_motion:'0',widgets_layout:JSON.stringify([{zoom:Number(params.get('zoom')),opacity:244,background:!params.has('outline'),outline:params.has('outline'),blur:0}])});

    if(startup&&params.has('optout'))prefs.ui_glass_system_blur='0';
    const callbacks=new Map(),listeners=new Map();let next=1;
    const state=window.fixture={workspace,prefs,serverSelected:!startup,locale:params.has('language')?null:'ru',workspaceCalls:[],preferenceCalls:0,serviceCalls:[],nativeCalls:[],health:{storage:true,ai:true},hold:false,release:null,online:true,maximized:false};
    Object.defineProperty(navigator,'onLine',{configurable:true,get:()=>state.online});
    state.emit=(event,payload)=>{for(const [id,entry] of listeners)if(entry.event===event)callbacks.get(entry.handler)?.({event,id,payload});};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(event,id){listeners.delete(id)}};
    window.__TAURI_INTERNALS__={transformCallback:fn=>{const id=next++;callbacks.set(id,fn);return id;},invoke:async(command,args)=>{
      if(command==='plugin:event|listen'){const id=next++;listeners.set(id,args);return id;}
      if(command==='plugin:event|unlisten'){listeners.delete(args.eventId);return null;}
      if(command==='bootstrap')return {locale:state.locale,server:state.serverSelected?workspace.server:null,nickname:state.serverSelected?workspace.nickname:null,cloudAvailable:false,cloudActive:false,cloudPromptDismissed:true};
      if(command==='workspace'){
        state.workspaceCalls.push(state.serverSelected?workspace.server:null);
        if(!state.serverSelected)throw Error('Выберите сервер');
        return structuredClone(workspace);
      }
      if(command==='preferences'){
        state.preferenceCalls++;
        if(params.has('prefFail')&&!state.serverSelected)throw Error('synthetic appearance IPC failure');
        return {...prefs};
      }
      // Rust `action('locale')` persists locally and broadcasts refresh;
      // unlike `onboard`, the locale action must not create a server.
      if(command==='action'&&args.name==='locale'){
        state.locale=args.data.locale;state.emit('nexora-refresh',null);return null;
      }
      if(command==='action'&&args.name==='onboard'){
        state.serverSelected=true;workspace.server=args.data.server;workspace.nickname=args.data.nickname;return null;
      }
      if(command==='action'&&args.name==='advanced'){workspace.advanced=args.data.enabled;return null;}
      if(command==='action'&&args.name==='preference'){prefs[args.data.key]=args.data.value;return null;}
      if(command==='native'){
        state.nativeCalls.push({name:args.name,data:structuredClone(args.data)});
        if(args.name==='window-state')state.emit('nexora-window-state',state.maximized);
        if(args.name==='maximize'){state.maximized=!state.maximized;state.emit('nexora-window-state',state.maximized);}
        if(args.name==='backdrop-radius'&&args.data.strength>0&&params.has('nativeFail'))throw Error('synthetic native compositor error');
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
  async function assertPerimeterPixels(target,name,opacity=85){
    // Sample the real Chromium PNG, not only computed opacity. Temporarily
    // hide inner content/title buttons; the actual client canvas, clip,
    // titlebar and appearance all remain unchanged. Native composition is
    // checked independently by the hosted Windows synthetic desktop test.
    const hide=await target.addStyleTag({content:'.nexora-workspace>.shell,.welcome-shell,.titlebar>*{visibility:hidden!important}'});
    try{
      const png=await target.screenshot({path:join(out,name+'.png'),omitBackground:true,animations:'disabled'});
      const result=await target.evaluate(async data=>{
        const image=new Image();image.src='data:image/png;base64,'+data;await image.decode();
        const c=document.createElement('canvas');c.width=image.width;c.height=image.height;
        const g=c.getContext('2d');g.drawImage(image,0,0);
        const {width:w,height:h}=c,scale=devicePixelRatio;
        const at=(x,y)=>Array.from(g.getImageData(x,y,1,1).data);
        const sample=(side,d)=>{const p=Math.max(1,Math.round(d*scale));switch(side){
          case 'left':return at(p,Math.floor(h/2));case 'right':return at(w-1-p,Math.floor(h/2));
          case 'bottom':return at(Math.floor(w/2),h-1-p);default:return at(Math.floor(w/2),p);
        }};
        return {corners:[at(0,0)[3],at(w-1,0)[3],at(0,h-1)[3],at(w-1,h-1)[3]],edges:['left','right','bottom','top'].map(side=>{
          const ref=sample(side,14),near=[1,2,4,6,8].map(d=>sample(side,d));
          return {side,alpha:ref[3],delta:Math.max(...near.flatMap(pixel=>pixel.map((v,i)=>Math.abs(v-ref[i]))))};
        }),titleSeam:[at(Math.floor(w/2),Math.round(40*scale)),at(Math.floor(w/2),Math.round(44*scale))]};
      },png.toString('base64'));
      assert.ok(result.corners.every(alpha=>alpha<=4),JSON.stringify(result));
      assert.ok(result.edges.every(({alpha,delta})=>delta<=4&&Math.abs(alpha-opacity*2.55)<=5),JSON.stringify(result));
      assert.ok(result.titleSeam[0].every((value,i)=>Math.abs(value-result.titleSeam[1][i])<=4),JSON.stringify(result));
    }finally{await hide.evaluate(node=>node.remove());}
  }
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
    // Verify actual transparent Chromium pixels, not just a CSS variable. The
    // native canvas keeps the saved alpha; the local sidebar is darker,
    // remains translucent, and never introduces another backdrop pane.
    const sidebarPixels=async(mode)=>{
      await page.evaluate(mode=>{document.documentElement.dataset.effects=mode},mode);
      // Keep all actual optical/content children visible. Sample the empty top inset.
      await page.waitForTimeout(100);
      {
        const box=await page.locator('.sidebar').boundingBox();
        const png=await page.screenshot({path:join(out,'sidebar-alpha-'+mode+'.png'),omitBackground:true,animations:'disabled'});
        const result=await page.evaluate(async({box,bytes})=>{
          const image=new Image();image.src='data:image/png;base64,'+bytes;await image.decode();
          const canvas=document.createElement('canvas');canvas.width=image.width;canvas.height=image.height;
          const ctx=canvas.getContext('2d');ctx.drawImage(image,0,0);
          const sample=(x,y)=>ctx.getImageData(Math.round(x*devicePixelRatio),Math.round(y*devicePixelRatio),1,1).data[3];
          return {sidebar:sample(box.x+box.width/2,box.y+8),canvas:sample(box.x+box.width+5,box.y+8),filter:getComputedStyle(document.querySelector('.sidebar')).backdropFilter};
        },{box,bytes:png.toString('base64')});
        assert.ok(result.canvas>=158&&result.canvas<=180&&result.sidebar>=200&&result.sidebar<=223&&result.sidebar-result.canvas>=24&&result.sidebar-result.canvas<=65&&result.filter==='none',JSON.stringify({mode,...result}));
        assert.equal(await page.locator('.sidebar.lg-host,.sidebar .lg-pane').count(),0);
      }
    };
    const originalEffects=await page.evaluate(()=>document.documentElement.dataset.effects);
    for(const mode of ['balanced','minimal','high'])await sidebarPixels(mode);
    await page.evaluate(mode=>document.documentElement.dataset.effects=mode,originalEffects);
    assert.equal(await page.locator('.main-glass-frame .lg-view,.main-glass-frame.lg-host').count(),0,'No second tinted viewport-wide optical plane');
    const blurToggle=page.getByRole('switch',{name:'Размытие рабочего стола и окон Windows'});
    assert.equal(await blurToggle.isChecked(),false);
    await blurToggle.check();
    await page.waitForFunction(()=>window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength===15));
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
    await page.waitForFunction(()=>document.documentElement.style.getPropertyValue('--window-alpha')==='0.85');
    await page.waitForFunction(()=>window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength===15));
    await page.locator('.nexora-workspace .lg-host .lg-view').first().waitFor();
    await corners('default-transparent');
    await assertPerimeterPixels(page,'default-perimeter');
    await page.locator('.bottom-nav').getByRole('button',{name:'Ещё',exact:true}).click();
    await page.locator('.more-grid').getByRole('button',{name:'Настройки',exact:true}).click();
    assert.equal(await page.getByLabel('Прозрачность фона окна').inputValue(),'15');
    assert.equal(await page.getByLabel('Прозрачность фона окна').isVisible(),true);
    assert.equal(await page.getByRole('switch',{name:'Размытие рабочего стола и окон Windows'}).isChecked(),true);
    assert.equal(await page.getByLabel('Сила размытия за окном').inputValue(),'15');
    assert.equal(await page.locator('details.appearance-advanced').evaluate(node=>node.open),false);
  }
  if(!baseline){
    // Retained visual preferences from an upgraded installation: no reset,
    // even at a non-default opacity, theme, neon and explicit native opt-out.
    await page.goto(origin+'/?oldTheme=1');await page.locator('.simple-dashboard').waitFor();
    await page.waitForFunction(()=>document.documentElement.dataset.theme==='graphite'&&document.documentElement.dataset.neon==='on'&&document.documentElement.style.getPropertyValue('--window-alpha')==='0.65');
    assert.equal(await page.locator('.title-drag .nexora-brand-mark').count(),1,'Exactly one authored DOM title logo');
    assert.deepEqual(await page.locator('.titlebar').evaluate(el=>[getComputedStyle(el).backgroundColor,getComputedStyle(el,'::after').content]),['rgba(0, 0, 0, 0)','none']);
    await assertPerimeterPixels(page,'persisted-graphite-perimeter',65);
    assert.equal(await page.evaluate(()=>window.fixture.nativeCalls.some(c=>c.name==='backdrop-radius'&&c.data.strength>0)),false);
    await page.getByRole('button',{name:'Расширенный',exact:true}).click();await page.locator('.finance-dashboard').waitFor();
    await assertPerimeterPixels(page,'persisted-graphite-advanced-perimeter',65);
    // Widget ring must follow a fixed 22 DIP native frame, despite zooming
    // the widget contents. Verify raster and actual CSS geometry at multiple
    // scales, including the old 1.6 (35.2 DIP) regression.
    for(const zoom of [.8,1,1.3,1.6]){
      const widgetPage=await browser.newPage({viewport:{width:Math.round(340*zoom),height:Math.round(180*zoom)},deviceScaleFactor:1,reducedMotion:'no-preference'});
      widgetPage.on('pageerror',e=>errors.push(e.message));
      await widgetPage.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
      await widgetPage.addInitScript(fixtureInit);
      try{
        for(const outline of [false,true]){
          await widgetPage.goto(origin+'/?view=widget&widget=balance&zoom='+zoom+(outline?'&outline=1':''));
          const panel=widgetPage.locator('.widget-overlay');await panel.waitFor();
          await widgetPage.waitForFunction(({zoom,outline})=>{
            const el=document.querySelector('.widget-overlay');return !!el&&Math.abs(new DOMMatrixReadOnly(getComputedStyle(el).transform).a-zoom)<.001&&el.classList.contains('widget-outline-only')===outline&&document.documentElement.dataset.neon==='on';
          },{zoom,outline});
          const geom=await panel.evaluate(el=>{
            const style=getComputedStyle(el),before=getComputedStyle(el,'::before'),after=getComputedStyle(el,'::after');
            const scale=new DOMMatrixReadOnly(style.transform).a;
            return {outer:parseFloat(style.borderTopLeftRadius)*scale,root:parseFloat(getComputedStyle(document.querySelector('#app')).borderTopLeftRadius),inner:(parseFloat(before.borderTopLeftRadius)+parseFloat(style.borderTopWidth))*scale,outline:style.outlineStyle,ring:before.content,ringShadow:before.boxShadow,animated:after.content,animatedRadius:(parseFloat(after.borderTopLeftRadius)+parseFloat(style.borderTopWidth))*scale};
          });
          assert.ok(Math.abs(geom.outer-22)<.05&&Math.abs(geom.root-22)<.05&&Math.abs(geom.inner-22)<.05&&geom.outline==='none'&&geom.ring!=='none'&&geom.ringShadow!=='none',JSON.stringify(geom));
          if(!outline)assert.ok(geom.animated!=='none'&&Math.abs(geom.animatedRadius-22)<.05,JSON.stringify(geom));
          if(outline){
            const hide=await widgetPage.addStyleTag({content:'.widget-overlay>*{visibility:hidden!important}'});
            try{
              const png=await widgetPage.screenshot({path:join(out,'widget-outline-'+zoom+'.png'),omitBackground:true,animations:'disabled'});
              const pixels=await widgetPage.evaluate(async data=>{
                const image=new Image();image.src='data:image/png;base64,'+data;await image.decode();
                const c=document.createElement('canvas');c.width=image.width;c.height=image.height;
                const g=c.getContext('2d');g.drawImage(image,0,0);const w=c.width,h=c.height;
                const a=(x,y)=>g.getImageData(x,y,1,1).data[3];
                const edge=[1,2,3,4,5,6].map(d=>[a(w>>1,d),a(d,h>>1),a(w-1-d,h>>1),a(w>>1,h-1-d)]);
                const arc=[6,7,8,9,10].map(d=>[a(d,d),a(w-1-d,d),a(d,h-1-d),a(w-1-d,h-1-d)]);
                return {outside:[a(2,2),a(w-3,2),a(2,h-3),a(w-3,h-3)],center:a(w>>1,h>>1),ring:[0,1,2,3].map(i=>Math.max(...edge.map(x=>x[i]))),curve:[0,1,2,3].map(i=>Math.max(...arc.map(x=>x[i])))};
              },png.toString('base64'));
              assert.ok(pixels.outside.every(a=>a<=4)&&pixels.center===0&&pixels.ring.every(a=>a>35)&&pixels.curve.every(a=>a>35),JSON.stringify({zoom,...pixels}));
            }finally{await hide.evaluate(node=>node.remove());}
          }else await widgetPage.screenshot({path:join(out,'widget-neon-'+zoom+'.png'),omitBackground:true,animations:'disabled'});
        }
      }finally{await widgetPage.close();}
    }
    // A genuinely first-run DB has neither a locale nor an active server.
    // Visibility and backend refresh broadcasts are legal before onboarding,
    // but the server-bound workspace command would reject there in Rust.
    const languagePage=await browser.newPage({viewport:{width:1280,height:800},reducedMotion:'reduce'});
    languagePage.setDefaultTimeout(15000);
    languagePage.on('pageerror',e=>errors.push(e.message));
    await languagePage.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
    await languagePage.addInitScript(fixtureInit);
    const assertUnselected=async()=>{
      assert.deepEqual(await languagePage.evaluate(()=>({workspace:window.fixture.workspaceCalls,services:window.fixture.serviceCalls})),{workspace:[],services:[]});
      assert.equal(await languagePage.getByRole('alert').count(),0,'No error before selecting a server');
    };
    try{
      for(const failure of ['','&prefFail=1','&nativeFail=1']){
        await languagePage.goto(origin+'/?startup=1&language=1'+failure);
        const chooser=languagePage.locator('#startup-language');
        await chooser.waitFor();
        await languagePage.waitForFunction(()=>window.fixture.preferenceCalls>=1);
        await languagePage.evaluate(()=>{
          document.dispatchEvent(new Event('visibilitychange'));
          window.fixture.emit('nexora-refresh',null);
        });
        await languagePage.waitForTimeout(100);
        await assertUnselected();
        await chooser.selectOption('ru');
        await languagePage.getByRole('button',{name:'Продолжить',exact:true}).click();
        await languagePage.getByRole('heading',{name:'Добро пожаловать',exact:true}).waitFor();
        await languagePage.waitForFunction(()=>window.fixture.preferenceCalls>=2);
        await languagePage.evaluate(()=>document.dispatchEvent(new Event('visibilitychange')));
        await languagePage.waitForTimeout(100);
        await assertUnselected();
        assert.equal(await languagePage.evaluate(()=>window.fixture.locale),'ru');
        assert.equal(await languagePage.locator('#startup-language').count(),0);
        await languagePage.getByRole('button',{name:'Продолжить без Google',exact:true}).click();
        await languagePage.getByLabel('Игровой сервер').selectOption('Phoenix');
        await languagePage.getByLabel('Игровой никнейм').fill('Language QA');
        await languagePage.getByLabel('Игровой статик').fill('12345');
        await languagePage.getByRole('button',{name:'Продолжить',exact:true}).click();
        await languagePage.getByRole('button',{name:'Подтвердить статик',exact:true}).click();
        await languagePage.locator('.simple-dashboard').waitFor();
        await languagePage.waitForFunction(()=>window.fixture.serviceCalls.length>0);
        const actual=await languagePage.evaluate(()=>window.fixture.workspaceCalls);
        assert.ok(actual.length&&actual.every(server=>server==='Phoenix'),'Workspace refresh only after the server is selected');
        assert.equal(await languagePage.getByRole('alert').count(),0);
        if(failure.includes('nativeFail')){
          await languagePage.getByRole('button',{name:'Пропустить обучение',exact:true}).click();
          await languagePage.locator('.bottom-nav').getByRole('button',{name:'Ещё',exact:true}).click();
          await languagePage.locator('.more-grid').getByRole('button',{name:'Настройки',exact:true}).click();
          await languagePage.getByText('Не удалось включить размытие Windows. Проверьте системные настройки или отключите эффект.',{exact:true}).waitFor();
        }
      }
    }finally{await languagePage.close();}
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
        await startupPage.waitForFunction(()=>document.documentElement.dataset.mainStage==='startup'&&window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength===15));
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
        assert.ok(actual.dpr===dpr&&actual.app>=.84&&actual.chrome===0&&actual.controls&&actual.rim==='0px'&&actual.preference===null,JSON.stringify(actual));
        await startupPage.screenshot({path:join(out,'startup-'+dpr+'.png'),omitBackground:true,animations:'disabled'});
        await assertPerimeterPixels(startupPage,'startup-perimeter-'+dpr);
        await startupPage.goto(origin+'/?startup=1&optout=1');
        await startupPage.locator('.welcome-shell').waitFor();
        await startupPage.waitForFunction(()=>window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength===0));
        assert.equal(await startupPage.evaluate(()=>window.fixture.nativeCalls.some(call=>call.name==='backdrop-radius'&&call.data.strength>0)),false,'Explicit opt-out remains off before login');
        await startupPage.goto(origin+'/?testDefaults=1');
        await startupPage.locator('.simple-dashboard').waitFor();
        await startupPage.waitForFunction(()=>document.documentElement.style.getPropertyValue('--window-alpha')==='0.85');
        await assertPerimeterPixels(startupPage,'workspace-simple-perimeter-'+dpr);
        await startupPage.getByRole('button',{name:'Расширенный',exact:true}).click();
        await startupPage.locator('.finance-dashboard').waitFor();
        await assertPerimeterPixels(startupPage,'workspace-advanced-perimeter-'+dpr);

      }finally{await startupPage.close();}
    }
  }
  assert.deepEqual(errors,[]);
  console.log(baseline?'PASS original baseline screenshots; indicator initially gray with zero probes': 'PASS language-first onboarding without server-dependent IPC/errors (including failed optional appearance), uniform raster perimeter at 100/125/150%, rounded glass/background at desktop/compact, settings/opacity, max/restore; startup service poll, single-flight, server changes, malformed reply, stale/offline, manual and periodic throttle');
}finally{await browser?.close();await new Promise(resolve=>app.close(resolve));}
