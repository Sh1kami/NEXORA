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
const out=process.env.NEXORA_ACHIEVEMENT_QA_OUTPUT??join(tmpdir(),'nexora-achievement-qa');
await mkdir(out,{recursive:true});
async function fixture(page,locale='ru',activeFarm=false,advanced=false){
  await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
  await page.addInitScript(({locale,activeFarm,advanced})=>{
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
      achievements:[
        {id:'capital-1',name:'Капитал 1 млн',category:'Капитал',progress:'800000',target:'1000000'},
        {id:'farm-hours-10',name:'10 часов активного фарма',category:'Фарм',progress:'35999',target:'36000'},
        {id:'goal-count-1',name:'Куплено целей: 1',category:'Цели',progress:'1',target:'1'}
      ],game:false,advanced,templates:[],cloudActive:false,lastReconciliation:null,lastAccount:'cash',favoriteFarm:'Таксист',farmWidget:false,farmCaptureReady:false};
    const prefs={ui_experimental_glass:'0',ui_effects:'minimal',ui_window_opacity:'100',ui_fx_enabled:'0',ui_star_dismissed:'1',ui_reduced_motion:'1'};
    const callbacks=new Map(),listeners=new Map();let next=1;
    const state=window.fixture={workspace,prefs,actions:[],native:[],rows,clipboard:null};
    Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:async value=>{state.clipboard=value;}}});
    state.emit=(event,payload)=>{for(const [id,entry] of listeners)if(entry.event===event)callbacks.get(entry.handler)?.({event,id,payload});};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(event,id){listeners.delete(id)}};
    window.__TAURI_INTERNALS__={transformCallback:fn=>{const id=next++;callbacks.set(id,fn);return id;},invoke:async(command,args)=>{
      if(command==='plugin:event|listen'){const id=next++;listeners.set(id,args);return id;}
      if(command==='plugin:event|unlisten'){listeners.delete(args.eventId);return null;}
      if(command==='bootstrap')return {locale,server:workspace.server,nickname:workspace.nickname,cloudActive:false,cloudPromptDismissed:true};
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
      if(command==='cloud'&&args.name==='status')return {available:false,enabled:false,connected:false,staged:false,status:{pending:0,conflicts:0},conflicts:[],stockRejections:[]};
      if(command==='google_drive'&&args.name==='status')return {available:false,connected:false};
      if(command==='get_vexora_status')return {state:'idle',detail:null};
      if(command==='assistant'&&args.name==='services')return {storage:true,ai:true};
      if(command==='update_command'&&args.name==='status')return {current_version:'0.6.0'};
      if(command==='update_command'&&args.name==='check')return {status:'up_to_date'};
      return null;
    }};
  },{locale,activeFarm,advanced});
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

let browser;
try{
  browser=await chromium.launch({executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE,headless:true,args:['--no-sandbox','--disable-dev-shm-usage']});
  const errors=[];
  const page=await browser.newPage({viewport:{width:1200,height:800},deviceScaleFactor:1.25});
  page.on('pageerror',e=>errors.push(e.message));
  await fixture(page,'ru',false,true);await page.goto(origin+'/');await page.locator('.sidebar').waitFor();
  await page.locator('.sidebar').getByRole('button',{name:'Достижения',exact:true}).click();
  const card=page.getByRole('button',{name:'Капитал 1 млн · Подробнее'});
  await card.focus();await page.keyboard.press('Enter');
  const popup=page.locator('dialog.achievement-dialog[open]');await popup.waitFor();
  assert.equal(await popup.locator('progress').getAttribute('value'),'80');
  assert.equal(await popup.getByText('Текущий результат').count(),1);
  assert.equal(await popup.getByText('Условие достижения').count(),1);
  assert.match(await popup.innerText(),/800\s*000/);
  assert.match(await popup.innerText(),/1\s*000\s*000/);
  assert.match(await popup.innerText(),/В процессе/);
  await screenshot(page,'achievement-details');
  await page.keyboard.press('Escape');await popup.waitFor({state:'hidden'});
  assert.equal(await card.evaluate(e=>e===document.activeElement),true);
  const almost=page.getByRole('button',{name:'10 часов активного фарма · Подробнее'});
  await almost.click();await popup.waitFor();
  assert.match(await popup.innerText(),/09:59:59/);
  assert.match(await popup.innerText(),/10:00:00/);
  assert.doesNotMatch(await popup.innerText(),/Достижение открыто/);
  await popup.getByRole('button',{name:'Закрыть',exact:true}).click();
  await page.getByRole('button',{name:'Куплено целей: 1 · Подробнее'}).click();
  await popup.waitFor();assert.match(await popup.innerText(),/Достижение открыто/);
  await popup.getByRole('button',{name:'Закрыть',exact:true}).click();
  await screenshot(page,'achievement-list');
  assert.equal(await page.evaluate(()=>window.fixture.actions.length),0);
  await page.locator('.sidebar').getByRole('button',{name:'Настройки',exact:true}).click();
  const toggle=page.getByRole('switch',{name:'Уведомления о достижениях'});
  assert.equal(await toggle.isChecked(),true);await toggle.uncheck();
  await page.waitForFunction(()=>window.fixture.prefs.achievement_notices==='0');
  assert.equal(await toggle.isChecked(),false);await toggle.check();
  await page.waitForFunction(()=>window.fixture.prefs.achievement_notices==='1');
  await page.setViewportSize({width:650,height:650});await noOverflow(page);
  await page.close();

  const notice=await browser.newPage({viewport:{width:370,height:124},deviceScaleFactor:1.5});
  notice.on('pageerror',e=>errors.push(e.message));
  await fixture(notice,'ru',false,false);await notice.clock.install();
  await notice.goto(origin+'/?view=achievement&id=capital-1&locale=ru');
  const body=notice.locator('.achievement-notice');
  await body.waitFor();assert.match(await body.innerText(),/Достижение открыто/);
  assert.match(await body.innerText(),/Капитал 1 млн/);
  const close=notice.getByRole('button',{name:'Закрыть',exact:true});
  await body.hover();await notice.clock.runFor(160);
  await screenshot(notice,'notice-hover-close');
  assert.equal(await close.evaluate(e=>getComputedStyle(e).opacity),'1');
  await close.click();await body.waitFor({state:'hidden'});
  assert.deepEqual(await notice.evaluate(()=>window.fixture.native.map(v=>v.name)),['close']);

  await notice.goto(origin+'/?view=achievement&id=farm-hours-10&locale=en');
  await body.waitFor();assert.match(await body.innerText(),/Achievement unlocked/);
  await notice.clock.runFor(19_900);assert.equal(await body.isVisible(),true);
  await notice.clock.runFor(200);await body.waitFor({state:'hidden'});
  assert.deepEqual(await notice.evaluate(()=>window.fixture.native.map(v=>v.name)),['close']);
  await notice.goto(origin+'/?view=achievement&id=unknown-999&locale=ru');
  await notice.waitForFunction(()=>window.fixture.native.some(v=>v.name==='close'));
  assert.equal(await body.count(),0);
  assert.deepEqual(errors,[]);
  console.log('PASS achievement cards/details, exact progress not rounded to false completion, setting IPC, popup hover close/20-second timeout/invalid id, no live data. Evidence:',out);
}finally{await browser?.close();app.close();}
