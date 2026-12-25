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
const out=process.env.NEXORA_FRIENDLY_QA_OUTPUT??join(tmpdir(),'nexora-friendly-workspace');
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
      achievements:[],game:false,advanced,templates:[],cloudActive:false,lastReconciliation:null,lastAccount:'cash',favoriteFarm:'Таксист',farmWidget:false,farmCaptureReady:false};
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
  browser=await chromium.launch({executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE,headless:true,args:['--no-sandbox','--disable-gpu','--disable-dev-shm-usage']});
  const errors=[];
  const page=await browser.newPage({viewport:{width:1280,height:850},reducedMotion:'reduce'});page.setDefaultTimeout(10000);
  page.on('pageerror',e=>errors.push(e.message));
  await fixture(page,'ru',true,false);await page.goto(origin+'/');
  const simple=page.locator('.simple-dashboard');await simple.waitFor();
  if(process.env.NEXORA_EXPECT_FRIENDLY_NAV==='1'){
    await page.locator('.bottom-nav').getByRole('button',{name:'Ещё',exact:true}).click();
    const essentials=page.locator('.simple-priority-group .more-link');
    assert.deepEqual((await essentials.evaluateAll(links=>links.map(link=>link.getAttribute('aria-label')))).slice(0,2),['Баланс','История']);
    assert.equal(await page.locator('.friendly-more-link small').count(),await page.locator('.friendly-more-link').count());
    assert.ok(await page.locator('.more-grid').getByRole('button',{name:'VEXORA',exact:true}).getAttribute('aria-describedby'));
    await page.locator('.more-grid').getByText('Анализ рынка и виртуальные сделки',{exact:true}).waitFor();
    await screenshot(page,'friendly-more-navigation');
    await page.locator('.bottom-nav').getByRole('button',{name:'Сегодня',exact:true}).click();await simple.waitFor();
  }

  await simple.getByText('По записанным операциям NEXORA').waitFor();
  await simple.getByText('Баланс ещё не сверялся').waitFor();
  await simple.getByRole('button',{name:/Меню в игре/}).waitFor();
  await simple.getByText('Сессия идёт',{exact:true}).waitFor();
  assert.equal(await button(simple,'Записать продажу').isDisabled(),true);
  await simple.getByText('Сначала запиши покупку товара',{exact:true}).waitFor();
  await screenshot(page,'simple-overview');
  // New captions open the exact pre-existing form/payload; cancel never
  // writes a transaction, submitting writes exactly one synthetic record.
  await button(simple,'Записать доход').click();await dialog(page).getByRole('heading',{name:'Новый доход'}).waitFor();
  assert.equal(await dialog(page).getByLabel('Счёт',{exact:true}).count(),0);
  await dialog(page).getByLabel('Сумма, $').fill('500');await dialog(page).getByRole('button',{name:'Записать',exact:true}).click();
  await dialog(page).waitFor({state:'hidden'});
  assert.equal(await page.evaluate(()=>window.fixture.actions.filter(a=>a.name==='entry').length),1);
  const recorded=await page.evaluate(()=>window.fixture.actions.find(a=>a.name==='entry').data);
  assert.equal(recorded.type,'income');assert.equal(recorded.account,undefined);assert.equal(recorded.unified,true);assert.equal(recorded.amount,'500');
  await button(simple,'Записать расход').click();await dialog(page).getByRole('heading',{name:'Быстрый расход'}).waitFor();await cancel(page);
  await button(simple,'Записать покупку').click();await dialog(page).getByRole('heading',{name:'Новая покупка'}).waitFor();
  await dialog(page).getByLabel('Название товара').fill('Товар QA');
  await dialog(page).getByLabel('Цена покупки за штуку, $').fill('1000');await dialog(page).getByLabel('Количество').fill('2');
  await dialog(page).getByRole('button',{name:'Записать покупку',exact:true}).click();await dialog(page).waitFor({state:'hidden'});
  await button(simple,'Записать продажу').waitFor();
  assert.equal(await button(simple,'Записать продажу').isEnabled(),true);
  const purchase=await page.evaluate(()=>window.fixture.actions.find(a=>a.name==='stock-buy').data);
  assert.equal(purchase.title,'Товар QA');assert.equal(purchase.amount.replace(/\s/g,''),'1000');assert.equal(purchase.units,'2');assert.equal(purchase.account,undefined);assert.equal(purchase.unified,true);
  await button(simple,'Записать продажу').click();await dialog(page).getByRole('heading',{name:'Новая продажа'}).waitFor();await cancel(page);
  // One total, no new account/deposit or payment destination controls.
  await button(simple,'Баланс').click();await page.getByRole('heading',{name:'Баланс',exact:true}).waitFor();
  for(const caption of ['Добавить счёт','Записать перевод между счетами','Добавить вклад','Исторические счета'])
    assert.equal(await button(page,caption).count(),0);
  await button(page,'Сверить баланс').click();await dialog(page).getByRole('heading',{name:'Сверить баланс'}).waitFor();
  assert.equal(await dialog(page).getByLabel('Счёт',{exact:true}).count(),0);
  await dialog(page).getByLabel('Фактический баланс, $').fill('30500');
  await dialog(page).getByRole('button',{name:'Подтвердить',exact:true}).click();
  await dialog(page).waitFor({state:'hidden'});
  const reconciliation=await page.evaluate(()=>window.fixture.actions.find(a=>a.name==='reconcile-total').data);
  assert.equal(reconciliation.expected.replace(/\s/g,''),'30500');assert.equal(reconciliation.actual.replace(/\s/g,''),'30500');
  const menu=page.locator('.row-menu-popover:popover-open');
  await screenshot(page,'simple-accounts');
  await page.locator('.bottom-nav').getByRole('button',{name:'Сегодня',exact:true}).click();await simple.waitFor();
  await button(simple,'Все цели').click();await page.getByRole('heading',{name:'Цели',exact:true}).waitFor();
  await button(page,'Показать архив').click();await button(page,'Активные цели').click();
  await page.locator('.bottom-nav').getByRole('button',{name:'Фарм',exact:true}).click();await page.getByRole('heading',{name:'Фарм',exact:true}).waitFor();
  const farm=page.locator('.farm-card').first();
  await button(farm,'Завершить сессию').waitFor();
  await farm.getByRole('button',{name:/Ещё.*Действия сессии/}).click();
  await button(menu,'Изменить сессию').waitFor();await button(menu,'Отменить сессию').waitFor();
  await button(menu,'Привязать операцию').click();await dialog(page).getByLabel('ID операции').waitFor();
  await dialog(page).getByText(/Копировать ID операции/).waitFor();await cancel(page);
  await screenshot(page,'farm-actions');
  // Record link help and visible clipboard confirmation, with a synthetic
  // clipboard implementation, no real system clipboard access.
  await page.locator('.bottom-nav').getByRole('button',{name:'Сегодня',exact:true}).click();
  await simple.waitFor();await button(simple,'Все операции').click();
  await page.getByRole('heading',{name:'История',exact:true}).waitFor();
  const transaction=page.locator('.list-row').filter({hasText:'Тестовый расход'});
  await transaction.getByRole('button',{name:/Ещё.*Действия операции/}).click();
  await button(menu,'Копировать ID операции').click();
  assert.equal(await page.evaluate(()=>window.fixture.clipboard),'operation-demo');
  await page.getByRole('status').filter({hasText:'ID операции скопирован'}).waitFor();
  await page.locator('.bottom-nav').getByRole('button',{name:'Сегодня',exact:true}).click();await simple.waitFor();
  // Advanced remains a complete finance console, not a reduced mode.
  await button(page,'Расширенный').click();
  const advanced=page.locator('.finance-dashboard');await advanced.waitFor();
  if(process.env.NEXORA_EXPECT_FRIENDLY_NAV==='1'){
    const market=page.locator('.sidebar').getByRole('button',{name:'VEXORA',exact:true});
    assert.equal(await market.getAttribute('title'),'VEXORA · Анализ рынка и виртуальные сделки');
    assert.equal(await page.locator('.sidebar').getByRole('button',{name:'Баланс',exact:true}).getAttribute('aria-label'),'Баланс');
  }

  await button(advanced,'Записать доход').waitFor();await button(advanced,'Записать расход').waitFor();
  await advanced.getByText('Общий баланс',{exact:true}).waitFor();
  assert.equal(await advanced.getByText('Все активные счета',{exact:true}).count(),0);
  for(const caption of ['К сделкам','К фарму','Сверить баланс','Все цели','Вся история'])await button(advanced,caption).waitFor();
  await screenshot(page,'advanced-overview');
  await button(advanced,'К сделкам').click();await page.getByRole('heading',{name:'Перекуп',exact:true}).waitFor();
  await button(page,'Записать покупку').waitFor();
  const stockRow=page.locator('.list-row').filter({hasText:'Товар QA'});
  await button(stockRow,'Добавить партию').waitFor();await button(stockRow,'Составить объявление').waitFor();
  await button(stockRow,'Учесть продажу').click();await dialog(page).getByRole('heading',{name:'Новая продажа'}).waitFor();
  assert.equal(await dialog(page).getByLabel('Товар со склада').inputValue(),'stock-1');await cancel(page);
  await screenshot(page,'trade-clear-actions');
  await page.locator('.sidebar').getByRole('button',{name:'Аренда',exact:true}).click();
  await page.getByRole('heading',{name:'Аренда',exact:true}).waitFor();
  for(const caption of ['Добавить имущество','Записать договор','Записать платёж','Записать расход','Продлить договор','Завершить договор'])await button(page,caption).waitFor();
  await screenshot(page,'rentals-clear-actions');
  await page.locator('.sidebar').getByRole('button',{name:'Сегодня',exact:true}).click();await advanced.waitFor();
  // Windows scale equivalents: keep all text accessible and no horizontal
  // work-area overflow in either interface (vertical scroll is normal).
  for(const [width,height] of [[1024,640],[850,600],[600,450]]){
    await page.setViewportSize({width,height});await noOverflow(page);await screenshot(page,`advanced-${width}`);
  }
  await button(page,'Простой').click();await simple.waitFor();
  for(const [width,height] of [[1024,640],[850,600],[600,450]]){
    await page.setViewportSize({width,height});await noOverflow(page);await screenshot(page,`simple-${width}`);
  }
  assert.deepEqual(errors,[]);await page.close();

  // All four supported languages render complete visible labels; narrow
  // layout remains safe even when translations are longer than Russian.
  for(const [locale,income,sale,mode] of [
    ['uk','Записати дохід','Записати продаж','Розширений'],
    ['en','Record income','Record sale','Advanced'],
    ['kk','Кірісті жазу','Сатуды жазу','Кеңейтілген'],
  ]){
    const local=await browser.newPage({viewport:{width:850,height:620},reducedMotion:'reduce'});
    local.on('pageerror',e=>errors.push(e.message));await fixture(local,locale,false,false);await local.goto(origin+'/');
    await button(local.locator('.simple-dashboard'),income).waitFor();assert.equal(await button(local.locator('.simple-dashboard'),sale).isDisabled(),true);
    await noOverflow(local);await button(local,mode).click();await local.locator('.finance-dashboard').waitFor();
    await button(local.locator('.finance-dashboard'),income).waitFor();await noOverflow(local);
    await screenshot(local,'advanced-'+locale);await local.close();
  }
  assert.deepEqual(errors,[]);
  console.log('PASS friendly simple/advanced actions, actual existing form payloads, first-use sale guard, accounts/goals/farm/stock/rentals/history, clipboard and four locales at compact Windows widths. Synthetic screenshots:',out);
}finally{await browser?.close();await new Promise(resolve=>app.close(resolve));}
