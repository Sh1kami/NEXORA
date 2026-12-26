// Build first. Synthetic Tauri IPC and local assets only; NEVER calls Google,
// opens a process, reads real profile data or reaches production.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile,mkdir} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {resolve,extname,sep,join} from 'node:path';
import {tmpdir} from 'node:os';
import {fileURLToPath} from 'node:url';
const root=resolve(fileURLToPath(new URL('../dist/',import.meta.url)));
const {chromium}=createRequire(new URL('../package.json',import.meta.url))('playwright-core');
const mime={'.html':'text/html','.css':'text/css','.js':'application/javascript','.ttf':'font/ttf','.woff2':'font/woff2','.svg':'image/svg+xml','.png':'image/png'};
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
const out=process.env.NEXORA_ADMIN_QA_OUTPUT??join(tmpdir(),'nexora-admin-launch-smoke');
await mkdir(out,{recursive:true});
let browser;
try{
  browser=await chromium.launch({...(process.env.NEXORA_CHROMIUM_EXECUTABLE?{executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE}:{}),
    headless:true,args:['--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--no-zygote']});
  const page=await browser.newPage({viewport:{width:1280,height:900},deviceScaleFactor:1});
  const errors=[];page.on('pageerror',error=>errors.push(error.message));
  await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
  await page.addInitScript(()=>{
    const staticIdentity={state:'locked',id:'1234',legacy:null,server:'Phoenix'};
    const workspace={server:'Phoenix',nickname:'Fixture Admin',staticIdentity,accounts:[],archived:[],capital:'0',available:'0',deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},farm:[],assets:[],days:[],achievements:[],game:false,advanced:true,templates:[],cloudActive:true,lastReconciliation:null,lastAccount:null};
    window.fixture={authorized:false,installed:true,connected:true,malformed:false,fail:false,requests:[],launches:0,online:true};
    Object.defineProperty(navigator,'onLine',{configurable:true,get:()=>window.fixture.online});
    window.__TAURI_INTERNALS__={transformCallback:()=>1,invoke:async(command,args)=>{
      const f=window.fixture;
      if(command==='bootstrap')return {locale:'ru',server:'Phoenix',nickname:workspace.nickname,cloudActive:true};
      if(command==='cloud'&&args?.name==='session')return {state:(f.fail?'offline':f.connected?'online':'signin')};
      if(command==='workspace')return workspace;
      if(command==='preferences')return {ui_experimental_glass:'0',ui_fx_enabled:'1',ui_window_opacity:'100'};
      if(command==='action'&&args?.name==='profile_summary')return {id:'synthetic-profile',createdAt:1};
      if(command==='action'&&args?.name==='static-status')return staticIdentity;
      if(command==='action'&&args?.name==='advanced'){workspace.advanced=args.data.enabled;return null;}
      if(command==='google_drive'&&args?.name==='status')return {available:true,connected:f.connected};
      if(command==='cloud'&&args?.name==='identity-style')return {entitled:true,style:null}; // unrelated cosmetic entitlement
      if(command==='cloud'&&args?.name==='static-identity')return staticIdentity;
      if(command==='cloud'&&args?.name==='admin-panel-status'||command==='cloud'&&args?.name==='admin-panel-launch'){
        f.requests.push({name:args.name,data:args.data});
        if(f.fail)throw new Error('mock offline');
        if(f.malformed)return {authorized:'true',installed:true,launched:false};
        if(!f.authorized||!f.connected)return {authorized:false,installed:false,launched:false};
        if(args.name==='admin-panel-launch'&&f.installed)f.launches++;
        return {authorized:true,installed:f.installed,launched:args.name==='admin-panel-launch'&&f.installed};
      }
      if(command==='cloud'&&args?.name==='shared')return {pending:0};
      if(command==='get_vexora_status')return {state:'idle',detail:null};
      if(command==='assistant'&&args?.name==='services')return {storage:true,ai:true};
      if(command==='update_command'&&args?.name==='status')return {current_version:'0.6.0'};
      return null;
    }};
  });
  await page.goto(origin+'/');
  await page.locator('.window-profile').click();
  const card=page.getByTestId('owner-admin-panel');
  await page.getByTestId('identity-style-editor').waitFor();
  await page.waitForFunction(()=>window.fixture.requests.length>=1);
  assert.equal(await card.count(),0,'cosmetics or matching nickname never grants access');
  const focus=async()=>{await page.evaluate(()=>window.dispatchEvent(new Event('focus')));};
  await page.evaluate(()=>{window.fixture.authorized=true;});await focus();await card.waitFor();
  await card.getByRole('button',{name:'Открыть админ-панель'}).waitFor();
  await card.scrollIntoViewIfNeeded();
  await page.screenshot({path:join(out,'admin-owner.png')});
  // Revocation between visible grant and click: native action is still invoked
  // to obtain fresh authorization; mock native backend opens nothing.
  await page.evaluate(()=>window.fixture.authorized=false);
  await card.getByRole('button',{name:'Открыть админ-панель'}).click();
  await card.waitFor({state:'detached'});
  assert.equal(await page.evaluate(()=>window.fixture.launches),0);
  assert.deepEqual(await page.evaluate(()=>window.fixture.requests.at(-1)),{name:'admin-panel-launch',data:{}});
  await page.evaluate(()=>window.fixture.authorized=true);await focus();await card.waitFor();
  await card.getByRole('button',{name:'Открыть админ-панель'}).click();
  await card.getByText('Консоль запущена.').waitFor();
  assert.equal(await page.evaluate(()=>window.fixture.launches),1);
  // App never sends executable path, credentials or permission claim.
  assert.equal(await page.evaluate(()=>window.fixture.requests.every(r=>Object.keys(r.data).length===0)),true);
  // Installed-only and malformed/offline/stale result handling.
  await page.evaluate(()=>window.fixture.installed=false);await focus();
  await card.getByText('Приватная консоль не установлена в папке владельца.').waitFor();
  assert.equal(await card.getByRole('button').count(),0);
  await page.evaluate(()=>{window.fixture.installed=true;window.fixture.malformed=true;});await focus();
  await card.waitFor({state:'detached'});
  await page.evaluate(()=>window.fixture.malformed=false);await focus();await card.waitFor();
  await page.evaluate(()=>{window.fixture.online=false;window.dispatchEvent(new Event('offline'));});
  await card.waitFor({state:'detached'});
  await page.evaluate(()=>{window.fixture.fail=true;window.fixture.online=true;window.dispatchEvent(new Event('online'));});
  await page.waitForTimeout(200);assert.equal(await card.count(),0);
  // Explicitly verify unlinked Google connection and re-open in Simple mode.
  await page.evaluate(()=>{window.fixture.fail=false;window.fixture.connected=false;});
  await page.locator('.sidebar').getByRole('button',{name:'О программе',exact:true}).click();
  await page.locator('.window-profile').click();
  await page.waitForFunction(()=>document.querySelector('.sidebar-profile')?.textContent.includes('Офлайн · войдите снова'));
  assert.equal(await page.getByTestId('identity-style-editor').count(),0);
  assert.equal(await card.count(),0);
  await page.evaluate(()=>window.fixture.connected=true);
  await page.locator('.sidebar').getByRole('button',{name:'О программе',exact:true}).click();
  await page.getByRole('button',{name:'Простой',exact:true}).click();
  await page.locator('.window-profile').click();
  await card.waitFor();
  await page.setViewportSize({width:440,height:850});await card.scrollIntoViewIfNeeded();
  assert.ok(await card.evaluate(el=>el.scrollWidth<=el.clientWidth+1));
  await card.screenshot({path:join(out,'admin-simple.png')});
  assert.deepEqual(errors,[]);
  console.log('Owner-only launcher UI, independent cosmetics, malformed/offline/missing EXE, revocation, empty IPC payload, Simple/Advanced verified with synthetic IPC.',out);
}finally{await browser?.close();await new Promise(resolve=>app.close(resolve));}
