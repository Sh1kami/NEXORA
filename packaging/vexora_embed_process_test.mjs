// Optional full-source interop QA: actual VEXORA child process+UI+SQLite,
// actual NEXORA built UI in Chromium; only the native Tauri commands mocked.
// NEXORA_TEST_VEXORA_ROOT=/path/to/VEXORA NEXORA_TEST_CHROMIUM=/path/chrome node packaging/vexora_embed_process_test.mjs
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {randomBytes} from 'node:crypto';
import {createServer} from 'node:http';
import {readFile,mkdtemp,mkdir,writeFile,rm} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {tmpdir} from 'node:os';
import {join,resolve,sep,extname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {setTimeout as delay} from 'node:timers/promises';

const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const realRoot=process.env.NEXORA_TEST_VEXORA_ROOT;
assert.ok(realRoot,'Set NEXORA_TEST_VEXORA_ROOT to the independently built VEXORA source tree.');
const dist=new URL('../ui/dist/',import.meta.url);
const root=fileURLToPath(dist);
const mime={'.html':'text/html','.css':'text/css','.js':'application/javascript','.ttf':'font/ttf'};
const parentOrigin='http://127.0.0.1:1420';
const sessionDir=await mkdtemp(join(tmpdir(),'nexora-vexora-interop-'));
const ready=join(sessionDir,'ready.json'),stop=join(sessionDir,'stop');
const token=randomBytes(32).toString('hex');
let browser,child,procError='';
const server=createServer(async(req,res)=>{
  try{
    const relative=new URL(req.url,parentOrigin).pathname.slice(1)||'index.html';
    const file=fileURLToPath(new URL(relative,dist));
    if(!file.startsWith(root.endsWith(sep)?root:root+sep))return res.writeHead(404).end();
    const bytes=await readFile(file);
    res.writeHead(200,{'Content-Type':mime[extname(file)]??'application/octet-stream',
      'Content-Security-Policy':"frame-src http://127.0.0.1:*; object-src 'none'"}).end(bytes);
  }catch{res.writeHead(404).end();}
});
try{
  await new Promise((resolve,reject)=>{server.once('error',reject);server.listen(1420,'127.0.0.1',resolve);});
  const data=join(sessionDir,'data');await mkdir(data);
  const env=Object.fromEntries(Object.entries(process.env).filter(([key])=>!key.startsWith('VEXORA_')));
  Object.assign(env,{VEXORA_API_TOKEN:token,VEXORA_EMBED_PARENT_ORIGIN:parentOrigin,
    VEXORA_EMBED_PARENT_PID:String(process.pid),VEXORA_DATA_DIR:data,VEXORA_DEMO:'0'});
  child=spawn(process.env.NEXORA_TEST_PYTHON||'python3',
    ['-m','desktop.launcher','--embedded-core','--ready-file',ready,'--stop-file',stop],
    {cwd:resolve(realRoot),env,stdio:['ignore','ignore','pipe']});
  child.stderr.on('data',chunk=>{procError=(procError+chunk.toString()).slice(-2000)});
  let handshake;
  for(let attempt=0;attempt<160;attempt++){
    if(child.exitCode!==null)throw Error('VEXORA exited before readiness: '+child.exitCode);
    try{handshake=JSON.parse(await readFile(ready,'utf8'));break;}catch{await delay(125);}
  }
  assert.equal(handshake?.protocol,1,'No verified VEXORA readiness file');
  assert.match(handshake.url,/^http:\/\/127\.0\.0\.1:[1-9][0-9]+\/$/);
  assert.equal((await fetch(handshake.url+'api/status')).status,401);
  browser=await chromium.launch({executablePath:process.env.NEXORA_TEST_CHROMIUM||'/usr/bin/chromium',headless:true,args:['--no-sandbox']});
  const page=await browser.newPage({viewport:{width:1280,height:800}});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(({url,token})=>{
    if(window!==window.top)return;
    const workspace={server:'Phoenix',nickname:'Interop',accounts:[],archived:[],capital:'0',available:'0',
      deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},
      farm:[],assets:[],days:[],achievements:[],game:false,advanced:true,templates:[],cloudActive:true,lastReconciliation:null,lastAccount:null};
    let state='idle';
    const prefs={ui_experimental_glass:'0',ui_fx_enabled:'1'};
    window.__TAURI_INTERNALS__={transformCallback:()=>1,invoke:async(command,args)=>{
      if(command==='bootstrap')return {locale:'ru',server:'Phoenix',cloudActive:true};
      if(command==='workspace')return workspace;
      if(command==='preferences')return {...prefs};
      if(command==='action'&&args.name==='preference'){prefs[args.data.key]=args.data.value;return null;}
      if(command==='cloud'&&args.name==='status')return {connected:false,enabled:false,status:{pending:0,conflicts:0},conflicts:[],stockRejections:[]};
      // Explicit synthetic server entitlement; native admission tested separately.
      if(command==='get_vexora_access')return {authorized:true,remaining_ms:59000};
      if(command==='get_vexora_status')return {state,detail:null};
      if(command==='start_vexora'){state='running';return {url,token,generation:'interop'};}
      if(command==='stop_vexora'){state='idle';return {state,detail:null};}
      if(command==='update_command'&&args.name==='status')return {current_version:'0.6.0-rc.14'};
      if(command==='update_command'&&args.name==='check')return {status:'up_to_date'};
      if(command==='assistant'&&args.name==='services')return {storage:true,ai:true};
      return null;
    }};
  },{url:handshake.url,token});
  await page.goto(parentOrigin);
  await page.locator('.sidebar').getByRole('button',{name:'VEXORA',exact:true}).click();
  await page.getByRole('button',{name:'Открыть VEXORA'}).click();
  await page.locator('.app-tab-status[data-phase=active]').waitFor();
  const embedded=page.frameLocator('iframe[title="VEXORA"]');
  await embedded.getByRole('button',{name:'Начать работу'}).click();
  await embedded.getByRole('heading',{name:'Рынок в фокусе.'}).waitFor();
  await embedded.getByRole('button',{name:'Открыть каталог'}).click();
  await embedded.getByText('Каталог пока пуст').waitFor();
  const iframe=page.locator('iframe[title="VEXORA"]');
  const frame=await (await iframe.elementHandle()).contentFrame();
  const settings=async()=>(await fetch(handshake.url+'api/settings',{headers:{Authorization:'Bearer '+token}})).json();
  await frame.waitForFunction(()=>document.querySelector('.app-shell')?.dataset.fx==='on',null,{polling:100});
  assert.equal((await settings()).visual_fx,true);
  await page.getByRole('tab',{name:'NEXORA',exact:true}).click();
  await page.locator('.sidebar').getByRole('button',{name:'Настройки',exact:true}).click();
  const fx=page.getByRole('switch',{name:'Интерактивные FX',exact:true});
  assert.equal(await fx.isChecked(),true);
  await fx.click();await page.waitForFunction(()=>document.documentElement.dataset.fx==='off');
  await frame.waitForFunction(()=>document.querySelector('.app-shell')?.dataset.fx==='off',null,{polling:100});
  assert.equal(await frame.locator('.app-shell').getAttribute('data-local-fx'),'on');
  assert.equal((await settings()).visual_fx,true);
  assert.equal(await iframe.isVisible(),false);
  await page.getByRole('tab',{name:'VEXORA',exact:true}).click();
  await embedded.getByText('Каталог пока пуст').waitFor();
  assert.equal(await frame.locator('.app-shell').getAttribute('data-fx'),'off');
  const shotDirFx=process.env.NEXORA_TEST_SCREENSHOTS;
  if(shotDirFx){await mkdir(shotDirFx,{recursive:true});await page.screenshot({path:join(shotDirFx,'vexora-inherits-host-fx-off.png')});}
  await page.getByRole('tab',{name:'NEXORA',exact:true}).click();
  assert.equal(await fx.isChecked(),false);
  await fx.click();await page.waitForFunction(()=>document.documentElement.dataset.fx==='on');
  await frame.waitForFunction(()=>document.querySelector('.app-shell')?.dataset.fx==='on',null,{polling:100});
  assert.equal((await settings()).visual_fx,true);
  await page.getByRole('tab',{name:'VEXORA',exact:true}).click();
  await embedded.getByText('Каталог пока пуст').waitFor();
  assert.equal(await page.evaluate(secret=>document.documentElement.outerHTML.includes(secret),token),false);
  const shotDir=process.env.NEXORA_TEST_SCREENSHOTS;
  if(shotDir){await mkdir(shotDir,{recursive:true});await page.screenshot({path:join(shotDir,'vexora-full-window.png')});}
  await page.getByRole('tab',{name:'NEXORA',exact:true}).click();
  assert.equal(await page.locator('iframe[title="VEXORA"]').count(),1);
  assert.equal(await page.locator('iframe[title="VEXORA"]').isVisible(),false);
  if(shotDir){await page.locator('.sidebar').getByRole('button',{name:'Сегодня',exact:true}).click();await page.locator('.finance-dashboard').waitFor();await page.screenshot({path:join(shotDir,'nexora-tab.png')});}
  await page.getByRole('tab',{name:'VEXORA',exact:true}).click();
  await embedded.getByText('Каталог пока пуст').waitFor();
  await page.getByRole('button',{name:'Закрыть вкладку VEXORA и остановить ядро',exact:true}).click();
  await page.locator('.app-tabs').waitFor({state:'detached'});
  assert.equal(await page.locator('iframe[title="VEXORA"]').count(),0);
  await writeFile(stop,'stop\n');
  for(let attempt=0;child.exitCode===null&&attempt<80;attempt++)await delay(100);
  assert.equal(child.exitCode,0);
  assert.equal(errors.length,0,errors.join('\n'));
  console.log('PASS actual VEXORA embedded core+production Svelte UI through NEXORA iframe, authorized status, empty catalog, real host master FX propagation/restoration without durable child preference mutation and clean stop. Native Tauri process creation remains mocked.');
}catch(error){
  if(procError)console.error('Embedded process diagnostic:',procError.replaceAll(token,'[redacted]'));
  throw error;
}finally{
  await browser?.close();
  if(child&&child.exitCode===null){
    await writeFile(stop,'stop\n').catch(()=>{});
    for(let attempt=0;child.exitCode===null&&attempt<50;attempt++)await delay(100);
    if(child.exitCode===null)child.kill();
  }
  server.close();
  await rm(sessionDir,{recursive:true,force:true});
}
