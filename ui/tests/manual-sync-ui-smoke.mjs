// Compiled Svelte UI smoke using only synthetic Tauri requests; no real account or network.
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
const out=process.env.NEXORA_SYNC_QA_OUTPUT??join(tmpdir(),'nexora-manual-sync-smoke');
await mkdir(out,{recursive:true});
let browser;
try {
  browser=await chromium.launch({...(process.env.NEXORA_CHROMIUM_EXECUTABLE?{executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE}:{}),
    headless:true,args:['--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--no-zygote']});
  const page=await browser.newPage({viewport:{width:1280,height:920},deviceScaleFactor:1});
  const errors=[];page.on('pageerror',err=>errors.push(err.message));
  await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
  await page.addInitScript(()=>{
    const owner='12345678-1234-4234-8234-123456789abc',endpoint='https://script.google.com/macros/s/synthetic/exec';
    const workspace={server:'Phoenix',nickname:'Sync QA',accounts:[],archived:[],capital:'0',available:'0',deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},farm:[],assets:[],days:[],achievements:[],game:false,advanced:true,templates:[],cloudActive:true,lastReconciliation:null,lastAccount:null};
    const f=window.__fixture={calls:[],copy:true,verified:true,pending:0,pullPending:false,pullCursor:12,globalRevision:12,financeRevision:12};
    const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
    window.__TAURI_INTERNALS__={transformCallback:()=>1,invoke:async(command,args)=>{
      if(command==='bootstrap')return {locale:new URLSearchParams(location.search).get('syncLocale')??'ru',server:'Phoenix',nickname:workspace.nickname,cloudActive:true,cloudAvailable:true,cloudPromptDismissed:true};
      if(command==='cloud'&&args?.name==='session')return {state:'online'};
      if(command==='workspace')return structuredClone(workspace);
      if(command==='preferences')return {ui_experimental_glass:'0',ui_fx_enabled:'1',ui_window_opacity:'100'};
      if(command==='action'&&args?.name==='profile_summary')return {id:owner,createdAt:1};
      if(command==='action'&&args?.name==='static-status')return {server:'Phoenix',id:'12345',state:'locked',legacy:null,legacy_ambiguous:false};
      if(command==='google_drive'&&args?.name==='status')return {available:true,connected:true};
      if(command==='cloud'&&args?.name==='status')return {owner,endpoint,profileEndpoint:endpoint,enabled:true,available:true,connected:true,staged:true,status:{pending:f.pending,conflicts:0,blocked:0,pull_pending:f.pullPending,pull_cursor:f.pullCursor},conflicts:[],stockRejections:[]};
      if(command==='cloud'&&args?.name==='sync'){f.calls.push('sync');await pause(500);return {pending:f.pending,conflicts:0,blocked:0,pull_pending:f.pullPending,pull_cursor:f.pullCursor,refreshed:true};}
      if(command==='google_drive'&&args?.name==='backup-linked'){f.calls.push('backup-linked');await pause(450);return {copied:f.copy};}
      if(command==='google_drive'&&args?.name==='publish-finances'){f.calls.push('publish-finances');await pause(450);return {revision:f.globalRevision,finance_revision:f.financeRevision,verified:f.verified};}
      if(command==='google_drive'&&args?.name!=='status'){f.calls.push('unexpected:'+args?.name);throw Error('unexpected drive mutation');}
      if(command==='cloud'&&args?.name==='privacy')return {};
      if(command==='cloud'&&args?.name==='static-identity')return {server:'Phoenix',id:'12345',state:'locked',legacy:null,legacy_ambiguous:false};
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
  const panel=page.getByTestId('manual-sync-panel');
  const button=panel.getByRole('button',{name:'Синхронизировать',exact:true});
  await button.waitFor();
  assert.equal(await panel.getByText("Облачная синхронизация",{exact:true}).isVisible(),true);
  assert.equal(await panel.getByText("Копия для восстановления профиля и финансовых записей хранится на вашем Google Диске.",{exact:true}).isVisible(),true);
  assert.equal(await panel.getByTestId('automatic-cloud-sync').textContent(),'Автосинхронизация: каждую минуту, пока приложение запущено.');
  assert.deepEqual(await page.evaluate(()=>window.__fixture.calls),[],'read-only UI does not start automatic Drive writes');
  const details=panel.locator("details.sync-details");
  assert.equal(await details.evaluate(el=>el.open),false);
  assert.equal(await panel.getByText(/Не заменяет полную локальную резервную копию/).isVisible(),false);
  await details.locator("summary").click();
  assert.equal(await panel.getByText(/Не заменяет полную локальную резервную копию/).isVisible(),true);
  await details.locator("summary").click();
  await button.evaluate(el=>{el.click();el.click();});
  await panel.getByText('Синхронизируем…',{exact:true}).waitFor();
  assert.equal(await button.isDisabled(),true);
  // Navigate to the other consumer while the shared operation is in flight.
  await page.locator('.sidebar nav').getByRole('button',{name:'Настройки',exact:true}).click();
  await panel.waitFor();
  assert.equal(await page.getByText('Синхронизация выполняется при запуске, затем раз в минуту.',{exact:true}).count(),0);
  await panel.getByText('Данные синхронизированы. Копия сохранена на Google Диске.',{exact:true}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__fixture.calls),['sync','backup-linked','publish-finances']);
  assert.equal(await page.getByRole('button',{name:'Сохранить копию профиля',exact:true}).count(),0);
  assert.equal(await page.getByRole('button',{name:'Передать финансы в Drive',exact:true}).count(),0);
  assert.equal(await page.getByRole('button',{name:'Загрузить финансы из Drive',exact:true}).count(),0);
  await panel.screenshot({path:join(out,'sync-complete.png')});
  // The older five-second global toast used to disappear below the fold.
  await page.waitForTimeout(5500);
  assert.equal(await panel.getByText('Данные синхронизированы. Копия сохранена на Google Диске.',{exact:true}).isVisible(),true);
  await page.evaluate(()=>{window.__fixture.copy=false;window.__fixture.calls=[];});
  await button.click();
  await panel.getByText(/резервное копирование завершено не полностью/).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__fixture.calls),['sync','backup-linked']);
  await panel.screenshot({path:join(out,'sync-partial.png')});
  await page.evaluate(()=>{window.__fixture.pending=2;window.__fixture.copy=true;window.__fixture.calls=[];});
  await button.click();
  await panel.getByText(/Не все изменения синхронизированы/).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__fixture.calls),['sync']);
  assert.match(await panel.textContent(),/В очереди: 2/u);
  await page.evaluate(()=>{Object.assign(window.__fixture,{pending:0,pullPending:true,calls:[]});});
  await button.click();
  await panel.getByText(/Загрузка облачной истории ещё не завершена/).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__fixture.calls),['sync']);
  await page.evaluate(()=>{Object.assign(window.__fixture,{pullPending:false,globalRevision:150,financeRevision:12,calls:[]});});
  await button.click();
  await panel.getByText('Данные синхронизированы. Копия сохранена на Google Диске.',{exact:true}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__fixture.calls),['sync','backup-linked','publish-finances']);
  await page.evaluate(()=>{Object.assign(window.__fixture,{financeRevision:13,calls:[]});});
  await button.click();
  await panel.getByText(/Загрузка облачной истории ещё не завершена/).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__fixture.calls),['sync','backup-linked','publish-finances']);
  // Every supported locale renders the same concise one-button panel and
  // hides technical backup explanation until the reader expands it.
  for(const [locale,title,description] of [
    ['uk','Хмарна синхронізація','Копія для відновлення профілю й фінансових записів зберігається на вашому Google Диску.'],
    ['en','Cloud sync','A recovery copy of your profile and finance records is stored in your Google Drive.'],
    ['kk','Бұлттық синхрондау','Профиль мен қаржы жазбаларын қалпына келтіруге арналған көшірме Google Дискіңізде сақталады.'],
  ]){
    await page.goto(origin+'/?syncLocale='+locale);
    await page.locator('.window-profile').click();
    await panel.getByText(title,{exact:true}).waitFor();
    assert.equal(await panel.getByText(description,{exact:true}).isVisible(),true);
    assert.equal(await panel.getByRole('button').count(),1);
    assert.equal(await panel.locator('details.sync-details').evaluate(el=>el.open),false);
    await panel.screenshot({path:join(out,'sync-'+locale+'.png')});
  }
  assert.deepEqual(errors,[]);
  console.log('Manual sync UI: one action across Profile and Settings, progress and permanent result, double click dedup, partial/pending, explicit recovery separate. Screenshots:',out);
}finally{await browser?.close();await new Promise(resolve=>app.close(resolve));}
