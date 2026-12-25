// Real compiled Svelte UI; synthetic local Tauri IPC/events only.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile,mkdir} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {resolve,extname,sep,join} from 'node:path';
import {tmpdir} from 'node:os';
import {fileURLToPath} from 'node:url';
const root=resolve(process.env.NEXORA_STATIC_QA_DIST??fileURLToPath(new URL('../dist/',import.meta.url)));
const {chromium}=createRequire(new URL('../package.json',import.meta.url))('playwright-core');
const mime={'.html':'text/html','.css':'text/css','.js':'application/javascript','.ttf':'font/ttf','.woff2':'font/woff2','.svg':'image/svg+xml','.png':'image/png'};
const http=createServer(async(req,res)=>{
  try{
    const pathname=new URL(req.url,'http://127.0.0.1').pathname;
    const file=resolve(root,'.'+(pathname==='/'?'/index.html':pathname));
    if(!file.startsWith(root+sep))return res.writeHead(404).end();
    res.writeHead(200,{'Content-Type':mime[extname(file)]??'application/octet-stream'}).end(await readFile(file));
  }catch{res.writeHead(404).end();}
});
await new Promise(resolve=>http.listen(0,'127.0.0.1',resolve));
const origin='http://127.0.0.1:'+http.address().port;
const out=process.env.NEXORA_STATIC_QA_OUTPUT??join(tmpdir(),'nexora-static-identity-qa');
await mkdir(out,{recursive:true});
let browser;
try{
  browser=await chromium.launch({...(process.env.NEXORA_CHROMIUM_EXECUTABLE?{executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE}:{}),
    headless:true,args:['--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--no-zygote']});
  const page=await browser.newPage({viewport:{width:1280,height:920},deviceScaleFactor:1,reducedMotion:'no-preference'});
  const errors=[];page.on('pageerror',error=>errors.push(error.message));
  await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
  await page.addInitScript(()=>{
    const workspace={server:'Phoenix',nickname:'Static Test',accounts:[],archived:[],capital:'0',available:'0',deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},farm:[],assets:[],days:[],achievements:[],game:false,advanced:true,templates:[],cloudActive:true,lastReconciliation:null,lastAccount:null};
    const state={server:'Phoenix',id:null,state:'unconfirmed',legacy:'123',legacy_ambiguous:false};
    const f=window.__fixture={local:{...state},remote:{...state},reads:0,remoteReads:0,workspaceReads:0,writes:[],syncs:0,emitReadRefresh:true,delayRemote:600,delayLocal:90};
    const callbacks=new Map(),listeners=new Map();let id=0;
    function emit(event,payload=null){for(const [key,c] of listeners){if(c.event===event)callbacks.get(c.handler)?.({event,id:key,payload});}}
    f.refresh=()=>emit('nexora-refresh');
    f.navig=()=>emit('nexora-navigate','profile');
    window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener:(_event,id)=>listeners.delete(id)};
    const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
    window.__TAURI_INTERNALS__={transformCallback:cb=>{callbacks.set(++id,cb);return id;},invoke:async(command,args)=>{
      if(command==='plugin:event|listen'){listeners.set(++id,args);return id;}
      if(command==='plugin:event|unlisten'){listeners.delete(args.eventId);return null;}
      if(command==='bootstrap')return {locale:'ru',server:'Phoenix',nickname:workspace.nickname,cloudActive:true,cloudAvailable:true,cloudPromptDismissed:true};
      if(command==='workspace'){f.workspaceReads++;return {...structuredClone(workspace),staticIdentity:structuredClone(f.local)};}
      if(command==='preferences')return {ui_experimental_glass:'1',ui_fx_enabled:'1',ui_effects:'high',ui_window_opacity:'100'};
      if(command==='action'&&args?.name==='profile_summary')return {id:'synthetic-profile',createdAt:1};
      if(command==='action'&&args?.name==='static-status'){
        f.reads++;const result=structuredClone(f.local);await delay(f.delayLocal);
        if(f.emitReadRefresh&&f.reads<35)setTimeout(()=>emit('nexora-refresh'),0);
        return result;
      }
      if(command==='cloud'&&args?.name==='static-identity'){f.remoteReads++;const delayMs=f.delayRemote;await delay(delayMs);f.local=structuredClone(f.remote);return structuredClone(f.remote);}
      if(command==='action'&&args?.name==='static-confirm'){
        f.writes.push(structuredClone(args.data));
        const current=f.local;
        if(args.data.server!==current.server||args.data.previousStaticId!==current.legacy||!args.data.staticConfirmed||current.legacy_ambiguous
          ||((current.state==='locked'||current.state==='pending')&&current.id!==args.data.staticId))throw Error('ID changed after review');
        f.local={...current,id:args.data.staticId,state:'pending'};f.remote={...f.local};return structuredClone(f.local);
      }
      if(command==='cloud'&&args?.name==='sync'){f.syncs++;emit('nexora-refresh');return {refreshed:true};}
      if(command==='google_drive'&&args?.name==='status')return {available:true,connected:true};
      if(command==='cloud'&&args?.name==='identity-style')return {entitled:false,style:null};
      if(command==='cloud'&&args?.name==='admin-panel-status')return {authorized:false,installed:false,launched:false};
      if(command==='cloud'&&args?.name==='shared')return {pending:0};
      if(command==='assistant'&&args?.name==='services')return {storage:true,ai:true};
      if(command==='get_vexora_status')return {state:'idle',detail:null};
      if(command==='update_command'&&args?.name==='status')return {current_version:'0.6.0'};
      if(command==='update_command'&&args?.name==='check')return {status:'up_to_date'};
      return null;
    }};
  });
  await page.goto(origin+'/');
  await page.locator('.window-profile').click();
  const editor=page.locator('.static-editor');
  await editor.waitFor();
  // First measure the read/event feedback loop independently of keyboard.
  await page.waitForTimeout(1400);
  const before=await page.evaluate(()=>({reads:window.__fixture.reads,workspaceReads:window.__fixture.workspaceReads,writes:window.__fixture.writes.length,hasInput:!!document.querySelector('.static-editor input')}));
  console.log('After old-core synthetic status refresh events:',before);
  if(process.env.NEXORA_STATIC_REPRO_ONLY==='1'){
    console.log('reproduction data collected');await page.screenshot({path:join(out,'before.png')});process.exitCode=before.reads>3?0:1;
  }else{
    assert.ok(before.reads<=2,'read-only status must not restart on identical workspace refresh');
    assert.equal(before.writes,0);
    const field=editor.getByRole('textbox',{name:'Игровой статик'});
    await field.waitFor();
    await field.fill('00098765');
    const instance=await field.elementHandle();
    await page.evaluate(()=>{const f=window.__fixture;for(let i=0;i<15;i++)setTimeout(f.refresh,20*i);});
    await field.press('End');await field.pressSequentially('4',{delay:30});
    await page.waitForTimeout(500);
    assert.equal(await field.inputValue(),'000987654');
    assert.equal(await field.evaluate(el=>el===document.activeElement),true);
    assert.equal(await instance.evaluate(el=>el.isConnected),true);
    assert.equal(await page.evaluate(()=>window.__fixture.writes.length),0);
    await field.press('Enter');
    const review=editor.getByRole('region',{name:'Перепроверьте статик'});
    await review.waitFor();
    assert.match(await review.textContent(),/#987654/);
    const reviewElement=await review.elementHandle();
    await page.evaluate(()=>{const f=window.__fixture;for(let i=0;i<20;i++)setTimeout(f.refresh,25*i);});
    await page.waitForTimeout(700);
    assert.equal(await reviewElement.evaluate(el=>el.isConnected),true);
    assert.equal(await editor.getByRole('region').count(),1);
    assert.equal(await page.evaluate(()=>window.__fixture.writes.length),0);
    await review.screenshot({path:join(out,'static-review.png')});
    await review.getByRole('button',{name:'Изменить введённый ID',exact:true}).click();
    await field.waitFor();assert.equal(await field.inputValue(),'000987654');
    assert.equal(await page.evaluate(()=>window.__fixture.writes.length),0);
    await field.fill('0');await field.press('Enter');await editor.getByRole('alert').waitFor();
    assert.equal(await editor.getByRole('region').count(),0);
    await field.fill('98765');await field.press('Enter');await review.waitFor();
    // Backend changed during review: never silently lock the edited ID.
    await page.evaluate(()=>{const f=window.__fixture;f.local={...f.local,state:'locked',id:'54321',legacy:null};f.remote={...f.local};f.refresh();});
    await page.waitForTimeout(300);
    assert.equal(await page.evaluate(()=>window.__fixture.writes.length),0);
    assert.equal(await editor.getByRole('button',{name:'Подтвердить статик',exact:true}).count(),0);
    await editor.getByText('#54321',{exact:true}).waitFor();
    // A newly opened profile must keep its draft through a delayed, identical
    // remote reply. The button stays disabled while the initial read settles.
    await page.locator('.sidebar nav button').first().click();
    await editor.waitFor({state:'detached'});
    await page.evaluate(()=>{const f=window.__fixture;f.local={server:'Phoenix',id:null,state:'unconfirmed',legacy:'123',legacy_ambiguous:false};f.remote={...f.local};f.delayRemote=900;f.refresh();});
    await page.locator('.window-profile').click();
    await field.waitFor();await field.fill('000777');await field.press('Enter');await review.waitFor();
    const button=review.getByRole('button',{name:'Подтвердить статик',exact:true});
    const lateReview=await review.elementHandle();
    await page.waitForTimeout(1200);
    assert.equal(await lateReview.evaluate(el=>el.isConnected),true);
    assert.match(await review.textContent(),/#777/);
    // Changing the stored identity without delivering an event still fails
    // the final local preflight, with no mutation.
    await page.evaluate(()=>{const f=window.__fixture;f.local={...f.local,legacy:'456'};f.remote={...f.local};});
    await button.click();await field.waitFor();
    assert.equal(await page.evaluate(()=>window.__fixture.writes.length),0);
    await field.fill('000789');await field.press('Enter');await review.waitFor();
    // Double-click before rerender: one explicit action, one durable write.
    await button.evaluate(el=>{el.click();el.click();});
    await editor.getByText('#789',{exact:true}).waitFor();
    await page.waitForTimeout(1200);
    assert.deepEqual(await page.evaluate(()=>window.__fixture.writes),[
      {server:'Phoenix',staticId:'789',staticConfirmed:true,previousStaticId:'456'}
    ]);
    assert.equal(await editor.getByRole('textbox').count(),0);
    assert.equal(await editor.getByRole('button',{name:'Подтвердить статик',exact:true}).count(),0);
    assert.deepEqual(errors,[]);
    console.log('Static identity: stable input/review, cancel, invalid/stale ID rejection, delayed reply and exact one explicit write. Screenshot:',out);
  }
}finally{await browser?.close();await new Promise(resolve=>http.close(resolve));}
