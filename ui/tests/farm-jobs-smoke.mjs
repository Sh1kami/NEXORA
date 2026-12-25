// Browser QA of the actual built NEXORA UI with the exact checked-in job policy.
// Tauri IPC is synthetic; no game capture, inputs, accounts, financial records or external requests.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile,mkdir} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {resolve,extname,sep,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {tmpdir} from 'node:os';
const root=resolve(fileURLToPath(new URL('../dist/',import.meta.url)));
const policy=JSON.parse(await readFile(new URL('../../assets/majestic-farm-capabilities.json',import.meta.url),'utf8'));
const catalog=JSON.parse(await readFile(new URL('../../assets/majestic-jobs.json',import.meta.url),'utf8'));
const jobs=catalog.flatMap(group=>group.jobs.map(([name])=>name));
assert.equal(jobs.length,23);assert.equal(jobs.filter(name=>policy[name].mode==='manual').length,10);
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
const out=process.env.NEXORA_FARM_QA_OUTPUT??join(tmpdir(),'nexora-farm-mode-qa');
await mkdir(out,{recursive:true});
let browser;
try{
  browser=await chromium.launch({executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE,headless:true,args:['--no-sandbox','--disable-gpu','--disable-dev-shm-usage']});
  const page=await browser.newPage({viewport:{width:1280,height:900},reducedMotion:'reduce'});
  const errors=[];page.on('pageerror',error=>errors.push(error.message));
  await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
  await page.addInitScript(({policy})=>{
    // Explicitly seeded browser-only test DB, not genuine earnings/history.
    const region={x:100,y:100,width:320,height:180};
    const workspace={server:'Phoenix',nickname:'Фарм · QA',accounts:[{id:'cash',name:'Наличные',balance:'10000',available:true}],archived:[],capital:'10000',available:'10000',
      deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},
      farm:JSON.parse(localStorage.getItem('qa-farm-sessions')||'[]'),assets:[],days:[],achievements:[],game:false,advanced:false,templates:[],cloudActive:false,lastReconciliation:null,lastAccount:'cash',favoriteFarm:'Дальнобойщик',farmWidget:false,farmCaptureReady:true};
    const db=JSON.parse(localStorage.getItem('qa-farm-resources')||'{}');
    const configs={};
    const fixture=window.fixture={actions:[],capture:[],active:'',payout:null,delay:false,workspace,db};
    function persist(){localStorage.setItem('qa-farm-sessions',JSON.stringify(workspace.farm));localStorage.setItem('qa-farm-resources',JSON.stringify(db));}
    function mode(job){return policy[job]??{mode:'manual',balance:false,report:null,reason:'unverified_report'};}
    function defaultConfig(job){
      const cap=mode(job);
      return {slots:cap.mode==='balance_only'||cap.mode==='truck_report'?[{account:'cash',region:{x:10,y:10,width:110,height:24},track:true}]:[],
        interval:3,maxDelta:1000000,delivery:cap.mode==='truck_report',reportRegion:cap.mode==='hunter_report'?region:null};
    }
    const getConfig=job=>configs[job]??defaultConfig(job);
    function resources(session){
      const item=workspace.farm.find(row=>row.id===session);
      const eligible=mode(item?.title).resources===true;
      const items=Object.entries(db[session]??{}).filter(([,count])=>count>0).map(([name,count])=>({name,count}));
      return {session,eligible,editable:eligible&&['Running','Paused'].includes(item?.state),localOnly:true,items};
    }
    window.__TAURI_INTERNALS__={transformCallback:()=>1,invoke:async(command,args)=>{
      if(command==='bootstrap')return {locale:'ru',server:'Phoenix',nickname:workspace.nickname,cloudActive:false,cloudPromptDismissed:true};
      if(command==='workspace')return structuredClone(workspace);
      if(command==='preferences')return {ui_experimental_glass:'0',ui_fx_enabled:'0',ui_star_dismissed:'1'};
      if(command==='action'){
        const {name,data}=args;fixture.actions.push({name,data:structuredClone(data)});
        if(name==='advanced'){workspace.advanced=data.enabled;return null;}
        if(name==='farm-start'){
          const id='session-'+crypto.randomUUID();
          const item={id,title:data.title,state:'Running',active_seconds:75,account:data.unified?'cash':data.account,income:'0',expense:'0',net:'0',hourly:null,comment:'',needsConfirmation:false,trips:[]};
          workspace.farm.unshift(item);
          if(data.autoCapture){fixture.active=id;if(data.title==='Охотник')fixture.payout={id:'actual-fixture-receipt',session:id,amount:'9475',observedAt:Date.now()/1000,format:'hunter',recorded:false};}
          persist();return id;
        }
        if(name==='entry'){
          const item=workspace.farm.find(s=>s.id===data.session);assertItem(item);
          if(data.type==='income')item.income=String(Number(item.income)+Number(data.amount));else item.expense=String(Number(item.expense)+Number(data.amount));
          item.net=String(Number(item.income)-Number(item.expense));persist();return null;
        }
        if(name==='farm-state'){
          const item=workspace.farm.find(s=>s.id===data.id);assertItem(item);
          item.state=data.state==='2'?'Finished':data.state===1?'Paused':'Running';
          if(item.id===fixture.active&&item.state!=='Running')fixture.active='';
          persist();return null;
        }
        if(name==='farm-edit'){
          const item=workspace.farm.find(s=>s.id===data.id);assertItem(item);
          item.title=data.title;persist();return null;
        }
        return null;
      }
      if(command==='farm_capture'){
        const {name,data}=args;fixture.capture.push({name,data:structuredClone(data)});
        if(name==='status'){
          if(fixture.delay&&data.job==='Дальнобойщик')await new Promise(resolve=>setTimeout(resolve,500));
          const job=data.job,cap=mode(job),config=getConfig(job);
          const current=workspace.farm.find(item=>item.id===fixture.active&&item.state==='Running');
          return {config,session:current?.id??'',activeJob:current?.title??null,
            ready:cap.mode!=='manual'&&(config.slots.some(slot=>slot.track&&slot.region)||config.delivery||!!config.reportRegion),capability:cap,
            status:current?.title===job?{rows:[],aggregate:fixture.aggregate??null,payout:fixture.payout}:null};
        }
        if(name==='save'){configs[data.job]={slots:data.slots,interval:data.interval,maxDelta:data.maxDelta,delivery:data.delivery,reportRegion:data.reportRegion};return null;}
        if(name==='activate'){fixture.active=data.session??'';return null;}
        if(name==='preview')return {region,image:'data:image/svg+xml;charset=utf-8,'+encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><rect width="320" height="180" fill="#253040"/></svg>')};
        if(name==='confirm-payout'){
          if(data.id!=='actual-fixture-receipt'||data.session!==fixture.payout?.session)throw Error('invalid payout');
          if(!fixture.payout.recorded){fixture.payout.recorded=true;const item=workspace.farm.find(row=>row.id===data.session);item.income='9475';item.net='9475';persist();}
          return {recorded:true};
        }
        if(name==='resources-index')return workspace.farm.map(s=>({...resources(s.id),hasItems:resources(s.id).items.length>0}));
        if(name==='resources')return resources(data.session);
        if(name==='resource-adjust'||name==='resource-clear'){
          const state=resources(data.session);
          if(!state.editable||!data.requestId)throw Error('readonly');
          const rows=db[data.session]??(db[data.session]={});
          const key=Object.keys(rows).find(value=>value.toLowerCase()===data.name.toLowerCase())??data.name;
          const count=name==='resource-clear'?0:(rows[key]??0)+data.delta;
          if(count<0||count>1e9)throw Error('invalid count');
          rows[key]=count;persist();return resources(data.session);
        }
      }
      if(command==='assistant'&&args?.name==='services')return {storage:true,ai:true};
      if(command==='update_command'&&args?.name==='status')return {current_version:'0.6.0'};
      if(command==='update_command'&&args?.name==='check')return {status:'up_to_date'};
      if(command==='native'&&args?.name==='noop')return null;
      return null;
    }};
    function assertItem(item){if(!item)throw Error('unknown fixture session');}
  },{policy});
  await page.goto(origin+'/');
  const dashboard=page.locator('.simple-dashboard');await dashboard.waitFor();
  await dashboard.getByRole('button',{name:'Начать фарм',exact:true}).click();
  const dialog=page.getByRole('dialog');const job=dialog.locator('#form-title');
  const checkbox=dialog.getByRole('checkbox',{name:'Включить настроенный автоучёт',exact:true});
  await checkbox.waitFor();await page.waitForFunction(()=>document.querySelector('.farm-form-capture input')?.checked===true);
  for(const title of jobs){
    await job.selectOption(title);
    const mode=policy[title].mode;
    await dialog.locator('.farm-form-mode[data-mode="'+mode+'"]').waitFor();
    if(mode==='manual'){
      assert.equal(await checkbox.count(),0,title);
      assert.equal(await page.evaluate(title=>window.fixture.capture.some(call=>call.name==='status'&&call.data.job===title),title),false,title);
    }else{
      await checkbox.waitFor();await page.waitForFunction(()=>document.querySelector('.farm-form-capture input')?.disabled===false);
      assert.equal(await checkbox.isChecked(),mode==='truck_report',title);
    }
  }
  // A delayed supported query cannot turn on capture for a subsequently
  // selected manual/custom job.
  await page.evaluate(()=>window.fixture.delay=true);
  await job.selectOption('Дальнобойщик');
  await job.selectOption('__custom');
  await dialog.getByRole('textbox',{name:'Название работы',exact:true}).fill('Дальнобойщик подмена');
  await page.waitForTimeout(650);
  assert.equal(await checkbox.count(),0);
  await job.selectOption('Рыбак');
  await dialog.getByRole('button',{name:'Начать сессию',exact:true}).click();
  await dialog.waitFor({state:'hidden'});
  const fishStart=await page.evaluate(()=>window.fixture.actions.find(call=>call.name==='farm-start').data);
  assert.equal(fishStart.title,'Рыбак');assert.equal(fishStart.unified,true);assert.equal(fishStart.account,undefined);assert.equal(fishStart.autoCapture,false);
  await dashboard.getByRole('button',{name:'Записать доход фарма',exact:true}).waitFor();
  await page.locator('.bottom-nav').getByRole('button',{name:'Фарм',exact:true}).click();
  const fish=page.locator('.farm-card').filter({hasText:'Рыбак'});await fish.waitFor();
  const configure=page.locator('.capture-settings');
  assert.equal(await configure.getAttribute('data-job-mode'),'manual');
  assert.equal(await configure.locator('summary').count(),0);
  await fish.getByRole('button',{name:'Записать доход фарма',exact:true}).click();
  assert.equal(await dialog.getByLabel('Счёт',{exact:true}).count(),0);
  await dialog.getByLabel('Сумма, $',{exact:true}).fill('250');
  await dialog.getByRole('button',{name:'Записать',exact:true}).click();
  await dialog.waitFor({state:'hidden'});
  await fish.getByRole('button',{name:'Записать расход фарма',exact:true}).click();
  await dialog.getByLabel('Сумма, $',{exact:true}).fill('50');
  await dialog.getByRole('button',{name:'Записать',exact:true}).click();await dialog.waitFor({state:'hidden'});
  const entries=await page.evaluate(()=>window.fixture.actions.filter(call=>call.name==='entry').map(call=>call.data));
  assert.equal(entries.length,2);assert.equal(entries[0].session,entries[1].session);assert.equal(entries[0].account,'cash');assert.equal(entries[1].type,'expense');
  assert.equal(await page.evaluate(()=>window.fixture.workspace.farm.find(s=>s.title==='Рыбак').net),'200');
  const resourceMode=policy['Рыбак'].resources===true;
  if(resourceMode){
    const resources=fish.locator('.farm-resource-details');await resources.waitFor();
    const preset=policy['Рыбак'].resourcePresets?.[0];
    if(preset){
      await resources.getByRole('button',{name:'Прибавить 1 · '+preset,exact:true}).click();
      await resources.locator('.resource-row').filter({hasText:preset}).locator('.resource-amount').waitFor();
      await page.waitForFunction(preset=>Object.values(window.fixture.db).some(row=>row[preset]===1),preset);
    }
    await resources.getByLabel('Название предмета',{exact:true}).fill('Тестовый предмет');
    await resources.getByLabel('Количество',{exact:true}).fill('3');
    await resources.getByRole('button',{name:'Прибавить',exact:true}).click();
    const custom=resources.locator('.resource-row').filter({hasText:'Тестовый предмет'});await custom.waitFor();
    assert.equal(await custom.locator('.resource-amount').innerText(),'3');
    await custom.getByRole('button',{name:'Вычесть 1 · Тестовый предмет',exact:true}).click();
    await page.waitForFunction(()=>Object.values(window.fixture.db).some(row=>row['Тестовый предмет']===2));
    await custom.getByRole('button',{name:'Обнулить · Тестовый предмет',exact:true}).click();
    await resources.getByRole('button',{name:'Отмена',exact:true}).click();
    assert.equal(await custom.locator('.resource-amount').innerText(),'2');
    // Reload proves the component fetches the persisted fixture count rather
    // than recreating a browser-only ephemeral count.
    await page.reload();await page.locator('.bottom-nav').getByRole('button',{name:'Фарм',exact:true}).click();
    await fish.locator('.resource-row').filter({hasText:'Тестовый предмет'}).waitFor();
    assert.equal(await fish.locator('.resource-row').filter({hasText:'Тестовый предмет'}).locator('.resource-amount').innerText(),'2');
    await fish.getByRole('button',{name:'Обнулить · Тестовый предмет',exact:true}).click();
    await fish.locator('.resource-confirm').getByRole('button',{name:'Обнулить',exact:true}).click();
    await page.waitForFunction(()=>Object.values(window.fixture.db).some(row=>row['Тестовый предмет']===0));
    assert.equal(await page.evaluate(()=>window.fixture.workspace.farm.find(s=>s.title==='Рыбак').net),'200');
    await fish.getByLabel('Название предмета',{exact:true}).fill('Сохранить в историю');
    await fish.getByLabel('Количество',{exact:true}).fill('4');
    await fish.getByRole('button',{name:'Прибавить',exact:true}).click();
    await fish.locator('.resource-row').filter({hasText:'Сохранить в историю'}).waitFor();
    await page.screenshot({path:join(out,'manual-resources.png')});
  }
  await fish.getByRole('button',{name:'Завершить сессию',exact:true}).click();
  assert.equal(await dialog.getByLabel('Фактический остаток, $',{exact:true}).isVisible(),false);
  await dialog.getByRole('button',{name:'Завершить сессию',exact:true}).click();await dialog.waitFor({state:'hidden'});
  if(resourceMode){
    const historical=page.locator('article').filter({hasText:'Рыбак'}).filter({has:page.locator('details.farm-resource-details')});
    await historical.locator('summary').click();
    await historical.getByText('Сохранить в историю',{exact:true}).waitFor();
    assert.equal(await historical.locator('.resource-buttons').count(),0);
  }
  const select=configure.locator('#capture-job');
  for(const title of jobs){
    await select.selectOption(title);const cap=policy[title];
    await configure.locator('.farm-mode-summary').waitFor();
    assert.equal(await configure.getAttribute('data-job-mode'),cap.mode,title);
    if(cap.mode==='manual')assert.equal(await configure.locator('details.disclosure').count(),0,title);
    else {await configure.locator('details.disclosure').waitFor();assert.equal(await configure.getByText('Отчёт дальнобойщика',{exact:true}).count(),cap.mode==='truck_report'?1:0);}
  }
  await select.selectOption('Охотник');await configure.locator('details.disclosure').waitFor();
  await configure.locator('details.disclosure summary').click();
  await configure.getByText('Отчёт заказа охотника',{exact:true}).waitFor();
  assert.equal(await configure.getByRole('button',{name:'Добавить строку HUD',exact:true}).count(),0);
  await configure.getByRole('button',{name:'Баланс HUD',exact:true}).click();
  await configure.getByRole('button',{name:'Добавить строку HUD',exact:true}).waitFor();
  assert.equal(await configure.getByText('Отчёт заказа охотника',{exact:true}).count(),0);
  await configure.getByRole('button',{name:'Отмена',exact:true}).click();
  await configure.getByText('Отчёт заказа охотника',{exact:true}).waitFor();
  await configure.getByRole('button',{name:'Выбрать область',exact:true}).click();
  await page.getByRole('dialog').waitFor();
  const preview=await page.evaluate(()=>window.fixture.capture.filter(call=>call.name==='preview').at(-1).data);
  assert.deepEqual(preview,{job:'Охотник'});
  await page.getByRole('dialog').getByRole('button',{name:'Отмена',exact:true}).click();
  await configure.getByRole('button',{name:'Начать выбранную работу',exact:true}).click();
  await checkbox.waitFor();await page.waitForFunction(()=>!document.querySelector('.farm-form-capture input')?.disabled);
  assert.equal(await checkbox.isChecked(),false);await checkbox.check();
  await dialog.getByRole('button',{name:'Начать сессию',exact:true}).click();await dialog.waitFor({state:'hidden'});
  await configure.locator('.hunter-payout').waitFor({timeout:10000});
  await configure.getByRole('button',{name:'Подтвердить полученную выплату',exact:true}).click();
  await configure.getByText('Выплата учтена',{exact:true}).waitFor();
  const confirmed=await page.evaluate(()=>window.fixture.capture.filter(call=>call.name==='confirm-payout'));
  assert.equal(confirmed.length,1);assert.equal(confirmed[0].data.id,'actual-fixture-receipt');
  assert.ok(confirmed[0].data.session.startsWith('session-'));
  assert.equal(await configure.getByRole('button',{name:'Подтвердить полученную выплату',exact:true}).count(),0);
  await page.screenshot({path:join(out,'hunter-report-reviewed.png')});
  await select.selectOption('Дальнобойщик');
  await configure.locator('details.disclosure').waitFor();
  if(!await configure.locator('details.disclosure').evaluate(el=>el.open))await configure.locator('details.disclosure summary').click();
  await configure.getByText('Отчёт дальнобойщика',{exact:true}).waitFor();
  assert.equal(await configure.getByText('Отчёт заказа охотника',{exact:true}).count(),0);
  await page.screenshot({path:join(out,'truck-preserved.png')});
  await configure.getByRole('button',{name:'Начать выбранную работу',exact:true}).click();
  await checkbox.waitFor();await page.waitForFunction(()=>document.querySelector('.farm-form-capture input')?.checked===true);
  await dialog.getByRole('button',{name:'Начать сессию',exact:true}).click();await dialog.waitFor({state:'hidden'});
  await page.evaluate(()=>window.fixture.aggregate={state:'partial'});
  await configure.getByText(/Нет одновременного чтения наличных и банка/).waitFor();
  await page.evaluate(()=>window.fixture.aggregate={state:'review',visible:'10500'});
  await configure.getByText(/Показания требуют сверки с журналом/).waitFor();
  await configure.getByRole('button',{name:'Сверить баланс',exact:true}).click();
  await dialog.getByLabel('Фактический баланс, $',{exact:true}).waitFor();
  assert.equal(await dialog.getByLabel('Счёт',{exact:true}).count(),0);
  await dialog.getByRole('button',{name:'Отмена',exact:true}).click();

  // Compact widths remain accessible without content clipping.
  for(const width of [600,900,1280]){
    await page.setViewportSize({width,height:700});
    assert.equal(await page.locator('.workspace').evaluate(el=>el.scrollWidth<=el.clientWidth+2),true);
  }
  assert.deepEqual(errors,[]);
  console.log('PASS 23-job policy, manual/no OCR, supported capture, stale status protection, linked ledger actions, manual resources/history, hunter exclusive report confirmation, preserved truck, compact geometry. Fixture-only screenshots:',out);
}finally{await browser?.close();await new Promise(resolve=>app.close(resolve));}
