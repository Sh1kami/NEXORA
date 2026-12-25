// Synthetic local IPC only: no Google, real profile, game, or sidecar execution.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {resolve,extname,sep} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(fileURLToPath(new URL('../dist/',import.meta.url)));
const {chromium}=createRequire(new URL('../package.json',import.meta.url))('playwright-core');
const mime={'.html':'text/html','.css':'text/css','.js':'application/javascript','.ttf':'font/ttf','.svg':'image/svg+xml','.png':'image/png'};
const server=createServer(async(req,res)=>{
  try{
    const path=new URL(req.url,'http://127.0.0.1').pathname;
    const file=resolve(root,'.'+(path==='/'?'/index.html':path));
    if(!file.startsWith(root+sep))return res.writeHead(404).end();
    res.writeHead(200,{'Content-Type':mime[extname(file)]??'application/octet-stream'}).end(await readFile(file));
  }catch{res.writeHead(404).end();}
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
const origin='http://127.0.0.1:'+server.address().port;
async function fixture(page){
  await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
  await page.addInitScript(()=>{
    const workspace={server:'Phoenix',nickname:'Fixture',staticIdentity:{state:'locked',id:'1234',server:'Phoenix'},accounts:[],archived:[],capital:'0',available:'0',deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},farm:[],assets:[],days:[],achievements:[],game:false,advanced:true,templates:[],cloudActive:false,lastReconciliation:null,lastAccount:null};
    const callbacks=new Map(),listeners=new Map();let next=1;
    const state=window.fixture={workspace,proof:{authorized:false,remaining_ms:0},requests:[],starts:0,stops:0,fail:false};
    state.emit=(event,payload)=>{for(const [id,entry] of listeners)if(entry.event===event)callbacks.get(entry.handler)?.({event,id,payload});};
    state.access=(proof)=>{state.proof=proof;state.emit('nexora-vexora-access',proof);};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(event,id){listeners.delete(id)}};
    window.__TAURI_INTERNALS__={transformCallback:fn=>{const id=next++;callbacks.set(id,fn);return id;},invoke:async(command,args)=>{
      if(command==='plugin:event|listen'){const id=next++;listeners.set(id,args);return id;}
      if(command==='plugin:event|unlisten'){listeners.delete(args.eventId);return null;}
      if(command==='bootstrap')return {locale:'ru',server:workspace.server,nickname:workspace.nickname,cloudActive:workspace.cloudActive,cloudPromptDismissed:true};
      if(command==='workspace')return structuredClone(workspace);
      if(command==='preferences')return {ui_experimental_glass:'0',ui_fx_enabled:'0',ui_window_opacity:'100',ui_star_dismissed:'1',ui_reduced_motion:'1'};
      if(command==='action'&&args.name==='advanced'){workspace.advanced=args.data.enabled;return null;}
      if(command==='get_vexora_access'){state.requests.push(command);if(state.fail)throw Error('synthetic network failure');return state.proof;}
      if(command==='get_vexora_status')return {state:'idle',detail:null};
      if(command==='start_vexora'){state.starts++;state.access({authorized:false,remaining_ms:0});throw Error('synthetic revoked before start');}
      if(command==='stop_vexora'){state.stops++;return {state:'idle',detail:null};}
      if(command==='assistant'&&args?.name==='services')return {storage:true,ai:true};
      if(command==='cloud'&&args?.name==='shared-notifications')return {pending:[]};
      if(command==='update_command'&&args?.name==='status')return {current_version:'1.0.0-rc.2'};
      return null;
    }};
  });
}
let browser;
try{
  browser=await chromium.launch({...(process.env.NEXORA_CHROMIUM_EXECUTABLE?{executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE}:{}),headless:true,args:['--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--no-zygote']});
  const page=await browser.newPage({viewport:{width:1280,height:850},reducedMotion:'reduce'});
  const errors=[];page.on('pageerror',error=>errors.push(error.message));page.setDefaultTimeout(10000);
  await fixture(page);await page.goto(origin+'/');
  await page.locator('.finance-dashboard').waitFor();
  const market=()=>page.locator('.sidebar').getByRole('button',{name:'VEXORA',exact:true});
  const panel=page.locator('#app-panel-vexora');
  assert.equal(await market().count(),0,'local-only must be hidden');
  await page.evaluate(()=>window.fixture.emit('nexora-navigate','vexora'));
  assert.equal(await panel.count(),0,'local deep link blocked');
  assert.equal(await page.evaluate(()=>window.fixture.requests.length),0,'no local-only network request');
  await page.evaluate(()=>{window.fixture.workspace.cloudActive=true;window.fixture.emit('nexora-refresh',null);});
  await page.waitForFunction(()=>window.fixture.requests.length>0);
  assert.equal(await market().count(),0,'cloud profile with no server entitlement hidden');
  await page.evaluate(()=>window.fixture.access({authorized:'true',remaining_ms:59000}));
  assert.equal(await market().count(),0,'malformed proof denied');
  await page.evaluate(()=>window.fixture.access({authorized:true,remaining_ms:61000}));
  assert.equal(await market().count(),0,'oversized lease denied');
  await page.evaluate(()=>window.fixture.access({authorized:true,remaining_ms:59000}));
  await market().waitFor();assert.equal(await market().getAttribute('title'),'VEXORA · Анализ рынка и виртуальные сделки');await market().click();await panel.waitFor();
  // Native will recheck on actual click. The simulated denial event removes
  // the tab rather than trusting an older navigation grant.
  const start=panel.getByRole('button',{name:'Открыть VEXORA',exact:true});
  await start.waitFor();await start.click();await panel.waitFor({state:'detached'});
  assert.equal(await market().count(),0);assert.equal(await page.evaluate(()=>window.fixture.starts),1);
  assert.equal(await page.evaluate(()=>window.fixture.stops),1);
  await page.evaluate(()=>window.fixture.access({authorized:true,remaining_ms:59000}));
  await market().waitFor();await market().click();await panel.waitFor();
  await page.evaluate(()=>window.fixture.access({authorized:false,remaining_ms:0}));
  await panel.waitFor({state:'detached'});assert.equal(await market().count(),0);
  await page.evaluate(()=>window.fixture.access({authorized:true,remaining_ms:200}));
  await market().waitFor();await market().waitFor({state:'detached'});
  await page.evaluate(()=>window.fixture.access({authorized:true,remaining_ms:59000}));await market().waitFor();
  await page.evaluate(()=>window.dispatchEvent(new Event('offline')));await market().waitFor({state:'detached'});
  await page.evaluate(()=>window.fixture.access({authorized:true,remaining_ms:59000}));await market().waitFor();
  await page.getByRole('button',{name:'Простой',exact:true}).click();
  await page.locator('.bottom-nav').getByRole('button',{name:'Ещё',exact:true}).click();
  const simple=page.locator('.more-grid').getByRole('button',{name:'VEXORA',exact:true});
  await simple.waitFor();assert.ok(await simple.getAttribute('aria-describedby'));
  await page.evaluate(()=>{window.fixture.workspace.cloudActive=false;window.fixture.emit('nexora-refresh',null);});
  await simple.waitFor({state:'detached'});
  assert.deepEqual(errors,[]);
  console.log('VEXORA synthetic browser: local/deep link denial, malformed/oversized lease, fresh native launch denial, revocation, expiry, offline, Simple/Advanced, sign-out passed');
}finally{await browser?.close();await new Promise(resolve=>server.close(resolve));}
