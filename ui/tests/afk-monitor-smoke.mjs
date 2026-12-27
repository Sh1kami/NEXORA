// Actual compiled app with synthetic IPC only; no GTA, real account or screen capture.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile,mkdir} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {resolve,extname,sep,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {tmpdir} from 'node:os';
const root=resolve(fileURLToPath(new URL('../dist/',import.meta.url)));
const {chromium}=createRequire(new URL('../package.json',import.meta.url))('playwright-core');
const mime={'.html':'text/html','.css':'text/css','.js':'application/javascript','.ttf':'font/ttf','.woff2':'font/woff2','.svg':'image/svg+xml','.png':'image/png'};
const app=createServer(async(req,res)=>{
 try{const path=new URL(req.url,'http://127.0.0.1').pathname;
 const file=resolve(root,'.'+(path==='/'?'/index.html':path));
 if(!file.startsWith(root+sep))return res.writeHead(404).end();
 res.writeHead(200,{'Content-Type':mime[extname(file)]??'application/octet-stream'}).end(await readFile(file));}
 catch{res.writeHead(404).end();}
});
await new Promise(resolve=>app.listen(0,'127.0.0.1',resolve));
const origin='http://127.0.0.1:'+app.address().port;
const out=process.env.NEXORA_AFK_QA_OUTPUT??join(tmpdir(),'nexora-afk-smoke');
await mkdir(out,{recursive:true});
const browser=await chromium.launch({executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE,headless:true,args:['--no-sandbox','--disable-dev-shm-usage']});
try{
 for(const row of [
  ['ru','Настройки','Включить наблюдение','Выключить наблюдение','Очистить журнал','Последний выход','Семья',800,600,1],
  ['uk','Налаштування','Увімкнути спостереження','Вимкнути спостереження','Очистити журнал','Останній вихід','Сім’я',1920,1080,1],
  ['en','Settings','Enable observation','Stop observation','Clear journal','Last exit','Family',2560,1440,1.25],
  ['kk','Баптаулар','Бақылауды қосу','Бақылауды өшіру','Журналды тазарту','Соңғы шығу','Отбасы',3440,1440,1.5],
  ['en','Settings','Enable observation','Stop observation','Clear journal','Last exit','Family',3840,2160,1],
 ]){
 const [locale,settings,enable,disable,clear,last,family,width,height,dpr]=row;
 const page=await browser.newPage({viewport:{width,height},deviceScaleFactor:dpr,reducedMotion:'reduce'});
 const errors=[];page.on('pageerror',error=>errors.push(error.message));
 await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
 await page.addInitScript(locale=>{
  const staticIdentity={state:'locked',id:'42',legacy:null,server:'Phoenix'};
  const workspace={server:'Phoenix',nickname:'Synthetic Player',staticIdentity,accounts:[],archived:[],capital:'0',available:'0',deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},farm:[],assets:[],days:[],achievements:[],game:false,advanced:true,templates:[],cloudActive:false,lastReconciliation:null,lastAccount:null};
  const callbacks=new Map(),listeners=new Map();let next=1;
  const f=window.fixture={workspace,actions:[],statusReads:0,fail:false,status:{enabled:false,observation:'waiting',spawn:'last_exit',journal:[],generation:0}};
  f.emit=(event,payload)=>{for(const [id,entry] of listeners)if(entry.event===event)callbacks.get(entry.handler)?.({event,id,payload});};
  window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(event,id){listeners.delete(id)}};
  window.__TAURI_INTERNALS__={transformCallback:fn=>{const id=next++;callbacks.set(id,fn);return id;},invoke:async(command,args)=>{
   if(command==='plugin:event|listen'){const id=next++;listeners.set(id,args);return id;}
   if(command==='plugin:event|unlisten'){listeners.delete(args.eventId);return null;}
   if(command==='bootstrap')return {locale,server:'Phoenix',nickname:workspace.nickname,cloudAvailable:false,cloudActive:false,cloudPromptDismissed:true};
   if(command==='workspace')return structuredClone(workspace);
   if(command==='preferences')return {ui_experimental_glass:'0',ui_fx_enabled:'0',ui_window_opacity:'100',ui_star_dismissed:'1'};
   if(command==='cloud'&&args?.name==='status')return {available:false,enabled:false,connected:false,staged:false,status:{pending:0,conflicts:0,blocked:0},conflicts:[],stockRejections:[]};
   if(command==='google_drive'&&args?.name==='status')return {available:false,connected:false};
   if(command==='assistant'&&args?.name==='services')return {storage:true,ai:true};
   if(command==='get_vexora_status')return {state:'idle',detail:null};
   if(command==='update_command'&&args?.name==='status')return {current_version:'1.0.0-rc.4'};
   if(command==='update_command'&&args?.name==='check')return {status:'up_to_date'};
   if(command==='action'&&args?.name==='advanced'){workspace.advanced=args.data.enabled;return null;}
   if(command==='afk_monitor'){
    if(args.name==='status'){f.statusReads++;if(f.fail)throw Error('synthetic read failure');return structuredClone(f.status);}
    f.actions.push(structuredClone(args));
    if(args.name==='enable'){f.status={...f.status,enabled:true,observation:'waiting',spawn:args.data.spawn,generation:f.status.generation+1};}
    if(args.name==='disable'){f.status={...f.status,enabled:false,observation:'waiting',generation:f.status.generation+1};}
    if(args.name==='clear'){f.status={...f.status,observation:'waiting',journal:[]};}
    f.emit('nexora-afk-changed',null);return structuredClone(f.status);
   }
   return null;
  }};
 },locale);
 await page.goto(origin+'/');
 await page.locator('.sidebar').getByRole('button',{name:settings,exact:true}).click();
 const panel=page.locator('.afk-monitor');
 await panel.getByRole('button',{name:enable,exact:true}).waitFor();
 assert.deepEqual(await page.evaluate(()=>fixture.actions),[]);
 assert.equal(await panel.locator('#afk-id').inputValue(),'42');
 assert.equal(await panel.locator('#afk-name').inputValue(),'');
 await panel.locator('#afk-spawn').selectOption('family');
 assert.equal(await panel.locator('#afk-spawn option:checked').textContent(),family);
 await page.evaluate(()=>fixture.emit('nexora-afk-changed',null));
 await page.waitForTimeout(150);
 assert.equal(await panel.locator('#afk-spawn').inputValue(),'family','background status does not reset edited choice');
 await panel.getByRole('button',{name:enable,exact:true}).click();
 await panel.getByRole('button',{name:disable,exact:true}).waitFor();
 assert.equal(await panel.locator('#afk-id').count(),0,'draft identity must not masquerade as armed target');
 assert.equal(await panel.locator('#afk-name').count(),0);
 assert.equal(await panel.locator('#afk-spawn').count(),0);
 assert.deepEqual(await page.evaluate(()=>fixture.actions),[{name:'enable',data:{server:'Phoenix',id:'42',name:'',spawn:'family'}}]);
 // A failed read does not hide Stop while already enabled.
 await page.evaluate(()=>{fixture.fail=true;fixture.emit('nexora-afk-changed',null);});
 await panel.getByRole('alert').waitFor();
 assert.equal(await panel.getByRole('button',{name:disable,exact:true}).isVisible(),true);
 await page.evaluate(()=>{fixture.fail=false;const event={at:1800000000,reason:'timeout'};fixture.status={...fixture.status,enabled:false,observation:'timeout',journal:[event],generation:fixture.status.generation+1};fixture.emit('nexora-afk-changed',null);fixture.emit('nexora-afk-alert',event);});
 await panel.getByRole('button',{name:enable,exact:true}).waitFor();
 await panel.locator('.journal li').waitFor();
 assert.equal(await panel.locator('.journal li').count(),1);
 assert.equal(await panel.locator('.journal li').textContent().then(s=>s.includes('Timed out')),true);
 assert.equal(await page.locator('.notification-stack .toast').filter({hasText:'Timed out'}).count(),0,'do not cover controls when the journal is already visible');
 if(locale==='en'&&width===2560){
  await page.locator('.sidebar').getByRole('button',{name:'Today',exact:true}).click();
  await page.evaluate(()=>fixture.emit('nexora-afk-alert',{at:1800000000,reason:'timeout'}));
  const toast=page.locator('.notification-stack .toast').filter({hasText:'Timed out'});await toast.waitFor();
  await toast.getByRole('button',{name:'Open settings',exact:true}).click();
  await panel.locator('.journal li').waitFor();
 }
 assert.equal(await page.evaluate(()=>fixture.actions.length),1,'no automated retry');
 await panel.getByRole('button',{name:clear,exact:true}).click();
 await panel.locator('.journal li').waitFor({state:'detached'});
 await panel.getByRole('button',{name:enable,exact:true}).click();
 await panel.getByRole('button',{name:disable,exact:true}).click();
 await panel.getByRole('button',{name:enable,exact:true}).waitFor();
 assert.deepEqual(await page.evaluate(()=>fixture.actions.map(x=>x.name)),['enable','clear','enable','disable']);
 assert.equal(await panel.evaluate(el=>el.scrollWidth<=el.clientWidth+1),true);
 if(locale==='en'&&width===2560){
   // A manually armed target differs from the current workspace identity.
   // After remount, no draft/profile value may look like the active target.
   await panel.locator('#afk-id').fill('77');
   await panel.locator('#afk-name').fill('Second Character');
   await panel.locator('#afk-spawn').selectOption('faction');
   await panel.getByRole('button',{name:enable,exact:true}).click();
   await panel.getByRole('button',{name:disable,exact:true}).waitFor();
   await page.locator('.sidebar').getByRole('button',{name:'Today',exact:true}).click();
   await page.locator('.sidebar').getByRole('button',{name:settings,exact:true}).click();
   await panel.getByText(/Target already set for this session.*Faction/).waitFor();
   assert.equal(await panel.locator('fieldset').count(),0);
   assert.deepEqual(await page.evaluate(()=>fixture.actions.at(-1)),{name:'enable',data:{server:'Phoenix',id:'77',name:'Second Character',spawn:'faction'}});
   // Fresh mount with status IPC unavailable: Stop must still be accessible,
   // must really send disable, and must not automatically enable or clear.
   await page.locator('.sidebar').getByRole('button',{name:'Today',exact:true}).click();
   await page.evaluate(()=>{fixture.fail=true;});
   await page.locator('.sidebar').getByRole('button',{name:settings,exact:true}).click();
   await panel.getByRole('alert').waitFor();
   await panel.getByText('State unknown. You may stop observation.',{exact:true}).waitFor();
   assert.equal(await panel.locator('fieldset').count(),0);
   assert.equal(await panel.getByRole('button',{name:enable,exact:true}).count(),0);
   await panel.getByRole('button',{name:disable,exact:true}).click();
   await panel.getByRole('button',{name:enable,exact:true}).waitFor();
   assert.deepEqual(await page.evaluate(()=>fixture.actions.map(x=>x.name)),['enable','clear','enable','disable','enable','disable']);
   assert.equal(await page.evaluate(()=>fixture.status.enabled),false);
   await page.evaluate(()=>fixture.fail=false);
   await page.locator('.mode-switch').getByRole('button',{name:'Simple',exact:true}).click();
   await page.locator('.bottom-nav').getByRole('button',{name:'More',exact:true}).click();
   await page.locator('.more-grid').getByRole('button',{name:'Settings',exact:true}).click();
   await panel.getByRole('button',{name:enable,exact:true}).waitFor();
   assert.equal(await page.evaluate(()=>fixture.actions.length),6,'simple mode does not enable automatically');
 }
 if(locale==='ru'){await page.setViewportSize({width:1280,height:1000});await panel.screenshot({path:join(out,'afk-settings-ru.png')});}
 assert.deepEqual(errors,[]);
 await page.close();
 console.log('PASS',locale,width,height,dpr,'manual enable/disable, stale setting, failed read, alert, clear, no auto retry; EN-QHD active remount/initial-error Stop');
 }
}finally{await browser.close();app.close();}
