// Real built NEXORA UI, synthetic Tauri transport only. No live account,
// game, financial journal, clipboard or network mutation.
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
  try{
    const path=new URL(req.url,'http://127.0.0.1').pathname;
    const file=resolve(root,'.'+(path==='/'?'/index.html':path));
    if(!file.startsWith(root+sep))return res.writeHead(404).end();
    res.writeHead(200,{'Content-Type':mime[extname(file)]??'application/octet-stream'}).end(await readFile(file));
  }catch{res.writeHead(404).end();}
});
await new Promise(resolve=>app.listen(0,'127.0.0.1',resolve));
const origin='http://127.0.0.1:'+app.address().port;
const out=process.env.NEXORA_NAV_QA_OUTPUT??join(tmpdir(),'nexora-navigation-glass');
await mkdir(out,{recursive:true});
async function fixture(page,locale='ru',activeFarm=false,advanced=false,variant={}){
  await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
  await page.addInitScript(({locale,activeFarm,advanced,variant})=>{
    const now=Math.floor(Date.now()/1000);
    const work={id:'farm-1',title:'Таксист',state:'Running',active_seconds:3660,account:'cash',income:'2400',expense:'400',net:'2000',hourly:'1967',comment:'',trips:[],needsConfirmation:false};
    const rows=[{id:'operation-demo',date:now,kind:3,amount:'400',debit:'Наличные',credit:null,debit_id:'cash',credit_id:null,category:'Заправка',comment:'Тестовый расход',version:1}];
    const workspace={server:'Phoenix',nickname:'Демо · QA',accounts:[
      {id:'cash',name:'Наличные',balance:'12000',available:true},
      {id:'bank',name:'Банк',balance:'18000',available:true},
      {id:'deposit',name:'Резерв',balance:'50000',available:false}
    ],capital:'80000',available:'30000',archived:[],deposits:[],goals:[],stock:[],trades:[],
      trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},
      farm:activeFarm?[work]:[],assets:[{asset:{id:'asset-1',title:'Автомобиль QA',category:'Транспорт',value:'10000'},rentals:[
        {id:'rent-1',renter:'Игрок QA',static_id:'1234',rate:'200',period_days:1,due:now+86400,ended:null,paid:'0',costs:'0'}]}],
      days:[{unix_day:Math.floor(now/86400),capital:'80000',available:'30000',income:'400',expense:'100',interest:'0',realized_trade:'0'}],
      achievements:[],game:false,advanced,templates:[],cloudActive:true,lastReconciliation:null,lastAccount:'cash',favoriteFarm:'Таксист',farmWidget:false,farmCaptureReady:false};
    const prefs={ui_experimental_glass:'1',ui_effects:'balanced',ui_window_opacity:'65',ui_fx_enabled:'1',ui_star_dismissed:'1',ui_reduced_motion:'0',ui_theme:'graphite'};
    Object.assign(workspace,variant.workspace??{});Object.assign(prefs,variant.prefs??{});
    const callbacks=new Map(),listeners=new Map();let next=1;
    const state=window.fixture={workspace,prefs,actions:[],native:[],rows,clipboard:null};
    Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:async value=>{state.clipboard=value;}}});
    state.emit=(event,payload)=>{for(const [id,entry] of listeners)if(entry.event===event)callbacks.get(entry.handler)?.({event,id,payload});};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(event,id){listeners.delete(id)}};
    window.__TAURI_INTERNALS__={transformCallback:fn=>{const id=next++;callbacks.set(id,fn);return id;},invoke:async(command,args)=>{
      if(command==='plugin:event|listen'){const id=next++;listeners.set(id,args);return id;}
      if(command==='plugin:event|unlisten'){listeners.delete(args.eventId);return null;}
      if(command==='bootstrap')return {locale,server:workspace.server,nickname:workspace.nickname,cloudActive:true,cloudPromptDismissed:true};
      if(command==='workspace')return structuredClone(workspace);
      if(command==='preferences')return {...prefs};
      if(command==='history')return structuredClone(rows);
      if(command==='action'){
        const {name,data}=args;state.actions.push({name,data:structuredClone(data)});
        if(name==='advanced'){workspace.advanced=data.enabled;return null;}
        if(name==='preference'){prefs[data.key]=data.value;return null;}
        if(name==='analytics')return {days:workspace.days,categories:[]};
        if(name==='entry'){
          const delta=Number(String(data.amount).replace(/\s/g,''))*(data.type==='expense'?-1:1);
          const posting=workspace.accounts.find(a=>a.id===(data.unified?'bank':data.account));
          posting.balance=String(Number(posting.balance)+delta);
          workspace.available=String(Number(workspace.available)+delta);workspace.capital=String(Number(workspace.capital)+delta);
          return null;
        }
        if(name==='stock-buy'){
          workspace.stock.push({id:'stock-1',name:data.title,units:Number(data.units),cost:String(Number(String(data.amount).replace(/\s/g,''))*Number(data.units))});return 'stock-1';
        }
        if(name==='farm-state'){
          const session=workspace.farm.find(item=>item.id===data.id);
          if(session){session.state=data.state===1?'Paused':data.state===0?'Running':'Finished';}
          return null;
        }
        if(name==='rental-payments')return [];
        return null;
      }
      if(command==='native'){state.native.push({name:args.name,data:structuredClone(args.data)});return null;}
      if(command==='farm_capture'){
        if(args.name==='resources-index')return [];
        if(args.name==='status')return {ready:false,session:null,activeJob:null,config:{slots:[],interval:3,maxDelta:1000000,delivery:false,reportRegion:null},capability:{mode:'manual',balance:false,report:null},status:null};
        return null;
      }
      if(command==='cloud'&&args.name==='session'&&variant.session)return {state:variant.session};
      if(command==='cloud'&&args.name==='directory')return {players:[{nickname:'Игрок QA',server:'Phoenix',static_id:'3795',stats:{achievements:'2'},goals:[],cosmetics:null}],more:false};
      if(command==='cloud'&&args.name==='status')return {available:false,enabled:false,connected:false,staged:false,status:{pending:0,conflicts:0},conflicts:[],stockRejections:[]};
      if(command==='google_drive'&&args.name==='status')return {available:false,connected:false};
      if(command==='get_vexora_status')return {state:'idle',detail:null};
      if(command==='legal'){
        if(args.name==='catalog')return {titles:[],snapshots:[]};
        if(args.name==='refresh-status')return {checked:0,unavailable:0,archiveStale:true};
        return [];
      }
      if(command==='assistant'&&args.name==='history')return [];
      if(command==='assistant'&&args.name==='setup')return {ram:32,vram:7,threads:16,running:false,cloud:false,cloudAuthenticated:false,recommended:null,saved:null,freeGiB:100,cpuOnly:false,lowGame:false,allowGame:false,managedBackend:false,backends:{},models:[]};
      if(command==='speech'&&args.name==='status')return {installed:false};
      if(command==='assistant'&&args.name==='services')return {storage:true,ai:true};
      if(command==='update_command'&&args.name==='status')return {current_version:'0.6.0'};
      if(command==='update_command'&&args.name==='check')return {status:'up_to_date'};
      return null;
    }};
  },{locale,activeFarm,advanced,variant});
}
async function screenshot(page,name){
  await page.screenshot({path:join(out,name+'.png'),animations:'disabled',omitBackground:false});
}
async function noOverflow(page){
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1),true);
  assert.equal(await page.locator('.workspace').evaluate(el=>el.scrollWidth<=el.clientWidth+1),true);
}
const button=(scope,name)=>scope.getByRole('button',{name,exact:true});
const dialog=page=>page.locator('dialog[open]');
async function cancel(page){await dialog(page).getByRole('button',{name:'Отмена',exact:true}).click();await dialog(page).waitFor({state:'hidden'});}


const goals=[{id:'goal-qa-car',name:'Автомобиль QA',price:'100000',main:true,archived:false,completed:false,description:'Синтетическая цель',category:'Транспорт',priority:1,desired_date:null,is_public:false,public_photo:false,forecast:null},{id:'goal-qa-home',name:'Дом QA',price:'50000',main:false,archived:false,completed:false,description:'Синтетическая цель',category:'Недвижимость',priority:2,desired_date:null,is_public:false,public_photo:false,forecast:null}];
assert.match('abb0dbcd95b3314b97d8d09cdbeb7d12cf12bd3f',/^[0-9a-f]{40}$/,'Exact integrated product commit required');
const stocks=(count)=>Array.from({length:count},(_,i)=>({id:'stock-qa-'+i,name:'Товар QA '+(i+1),units:i+1,cost:String((i+1)*1000)}));
const prefs={ui_theme:'rose-sunset',ui_window_opacity:'85',ui_backdrop_strength:'15',ui_fx_enabled:'0',ui_reduced_motion:'1',ui_effects:'balanced'};
const browserErrors=[];
const results=[];
let browser;
async function navigate(page,label){
  await page.locator('.sidebar').getByRole('button',{name:label,exact:true}).click();
  await page.locator('.workspace .page-enter').waitFor();
  await noOverflow(page);
}
// Required regression for actual built UI: a single-column glyph stack can pass
// horizontal-overflow checks. Measure title width and line count explicitly.
async function readableStockRows(page,expectedCount){
  const rows=page.locator('.stock-gallery .stock-card');
  await rows.first().waitFor();
  assert.equal(await rows.count(),expectedCount);
  const geometry=await rows.evaluateAll(items=>items.map(row=>{
    const body=row.querySelector('.item-body'), heading=body.querySelector('h3');
    const r=row.getBoundingClientRect(), h=heading.getBoundingClientRect();
    const line=parseFloat(getComputedStyle(heading).lineHeight);
    const contained=[...row.querySelectorAll('.row-actions button')].every(button=>{
      const b=button.getBoundingClientRect();return b.left>=r.left-1&&b.right<=r.right+1;
    });
    return {rowWidth:r.width,titleWidth:h.width,titleHeight:h.height,lineHeight:Number.isFinite(line)?line:parseFloat(getComputedStyle(heading).fontSize)*1.5,scrollWidth:row.scrollWidth,clientWidth:row.clientWidth,contained};
  }));
  for(const item of geometry){
    assert.ok(item.titleWidth>=Math.min(140,item.rowWidth*.3),JSON.stringify(item));
    assert.ok(item.titleHeight<=item.lineHeight*2.5,JSON.stringify(item));
    assert.ok(item.scrollWidth<=item.clientWidth+1,JSON.stringify(item));
    assert.ok(item.contained,JSON.stringify(item));
  }
  await noOverflow(page);
}
async function sample(width,height,count){
  const page=await browser.newPage({viewport:{width,height},deviceScaleFactor:1});
  page.setDefaultTimeout(15000);
  page.on('pageerror',e=>browserErrors.push(e.message));
  await fixture(page,'ru',true,true,{session:'online',prefs,workspace:{goals,stock:stocks(count)}});
  await page.goto(origin+'/');
  await page.locator('.finance-dashboard .rose-hero-balance').waitFor();
  await page.waitForFunction(()=>document.documentElement.dataset.theme==='rose-sunset');
  assert.equal((await page.locator('.rose-hero-balance strong').textContent()).replace(/\D/g,''),'30000');
  assert.equal(await page.locator('.finance-balance-metric').isVisible(),false);
  await noOverflow(page);await screenshot(page,'overview-'+width);
  const prior=await page.evaluate(()=>window.fixture.actions.filter(x=>x.name==='entry').length);
  await page.locator('.finance-heading .quick-row button').first().click();
  await page.locator('.operation-dialog[open]').waitFor();
  assert.equal(await page.locator('.operation-context').textContent(),'Phoenix');
  await page.waitForFunction(()=>document.activeElement?.id==='form-amount');
  await screenshot(page,'operation-'+width);
  await page.keyboard.press('Escape');
  await page.locator('.operation-dialog[open]').waitFor({state:'hidden'});
  assert.equal(await page.evaluate(()=>window.fixture.actions.filter(x=>x.name==='entry').length),prior);
  await navigate(page,'Фарм');await page.locator('.farm-card .live-numbers').waitFor();await screenshot(page,'farm-'+width);
  await navigate(page,'Перекуп');await page.locator('.workspace[data-page=trade] .metrics').waitFor();await readableStockRows(page,count);await screenshot(page,'resale-'+width);
  await navigate(page,'Склад');await page.locator('.stock-gallery .stock-card').first().waitFor();
  assert.equal(await page.locator('.stock-gallery .stock-card').count(),count);
  assert.equal(await page.locator('.stock-gallery').evaluate(e=>e.classList.contains('compact-stock')),count<=12);
  await readableStockRows(page,count);await screenshot(page,'stock-'+width);
  await navigate(page,'Цели');await page.locator('.goal-gallery .main-goal').waitFor();
  assert.equal(await page.locator('.goal-gallery .goal-item').count(),2);
  await screenshot(page,'goals-'+width);
  await navigate(page,'Рейтинги');await page.locator('.directory-grid .player-card').first().waitFor();
  await page.locator('.workspace[data-page=rankings] .toolbar select').nth(1).selectOption('achievements');
  await page.locator('.directory-grid .rank-featured').waitFor();
  await screenshot(page,'ranking-'+width);
  await navigate(page,'Настройки');await page.locator('#theme').waitFor();
  await page.waitForFunction(()=>document.querySelector('#theme')?.value==='rose-sunset');
  await screenshot(page,'settings-'+width);
  assert.equal(await page.evaluate(()=>window.fixture.actions.filter(x=>x.name==='entry').length),prior);
  results.push({viewport:[width,height],stockCount:count,syntheticOnly:true});
  await page.close();
}
try{
  const executablePath=process.env.NEXORA_CHROMIUM_EXECUTABLE;
  assert.ok(executablePath,'Reviewed installed browser executable is required; do not download a substitute');
  browser=await chromium.launch({executablePath,headless:true,args:['--no-sandbox','--disable-dev-shm-usage','--disable-background-networking','--disable-component-update','--no-first-run','--disable-default-apps']});
  await sample(1280,720,4);
  await sample(800,600,13);
  assert.deepEqual(browserErrors,[]);
  await (await import('node:fs/promises')).writeFile(join(out,'visual-proof.json'),JSON.stringify({schema:1,source:'abb0dbcd95b3314b97d8d09cdbeb7d12cf12bd3f',screenshots:'synthetic fixture only',results,browserErrors},null,2));
  console.log('PASS isolated synthetic design smoke',JSON.stringify(results));
}finally{await browser?.close();app.close();}
