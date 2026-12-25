import {createRequire} from 'node:module';
const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
import assert from 'node:assert/strict';
import {execFile,execFileSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {mkdirSync,writeFileSync,readFileSync} from 'node:fs';
import {resolve} from 'node:path';
const [, , port,mode,output,database,appPid]=process.argv;
const browser=await chromium.connectOverCDP('http://127.0.0.1:'+port,{timeout:15000});
const context=browser.contexts()[0];
let page;
const startupDeadline=Date.now()+15000;
while(Date.now()<startupDeadline&&!page){
  page=context.pages().find(candidate=>!candidate.isClosed()&&candidate.url().startsWith('http://tauri.localhost/'));
  if(!page)await new Promise(resolve=>setTimeout(resolve,100));
}
assert.ok(page,'WebView2 did not open the Tauri app');
page.setDefaultTimeout(10000);
const errors=[];
page.on('pageerror',error=>errors.push(error.message));
mkdirSync(output,{recursive:true});
const screenshot=name=>page.screenshot({path:resolve(output,name+'.png'),animations:'disabled',omitBackground:true});
const premium=mode==='premium';
function captureProcessTree(seconds=2){
  const script=fileURLToPath(new URL('./premium_measure.ps1',import.meta.url));
  let announce;
  const ready=new Promise(resolve=>announce=resolve);
  const result=new Promise((resolve,reject)=>{
    const child=execFile('pwsh',['-NoProfile','-File',script,'-RootPid',appPid,'-SampleSeconds',String(seconds)],{windowsHide:true},(error,stdout)=>{
      announce();
      if(error)reject(error);
      else {
        try{resolve(JSON.parse(stdout.trim().split(/\r?\n/).at(-1)));}
        catch(cause){reject(cause);}
      }
    });
    child.stdout?.on('data',chunk=>{if(String(chunk).includes('READY'))announce();});
  });
  return {ready,result};
}
async function captureTransition(){
  if(process.env.NEXORA_CAPTURE_MOTION!=='1')return;
  const session=await context.newCDPSession(page);
  const frames=[];
  session.on('Page.screencastFrame',event=>{
    frames.push(event.data);
    void session.send('Page.screencastFrameAck',{sessionId:event.sessionId}).catch(()=>{});
  });
  try{
    await session.send('Page.startScreencast',{format:'jpeg',quality:82,maxWidth:1280,maxHeight:800,everyNthFrame:1});
    await page.getByRole('button',{name:'Простой',exact:true}).click();
    await page.getByRole('heading',{name:'BMW M5 F90'}).waitFor();
    await page.waitForTimeout(230);
    await page.getByRole('button',{name:'Расширенный',exact:true}).click();
    await page.locator('.finance-dashboard').waitFor();
    await page.waitForTimeout(230);
    await session.send('Page.stopScreencast');
  }finally{
    await session.detach();
  }
  if(frames.length>1){
    const folder=resolve(output,'motion-frames');
    mkdirSync(folder,{recursive:true});
    frames.forEach((data,index)=>writeFileSync(resolve(folder,`frame-${String(index).padStart(3,'0')}.jpg`),Buffer.from(data,'base64')));
    console.log(JSON.stringify({transitionFrames:frames.length}));
  }
}
async function navigate(name){
  const main=page.getByRole('main');
  const nav=page.getByRole('navigation',{name:'Разделы NEXORA'});
  const direct=nav.getByRole('button',{name,exact:true});
  if(await direct.count()){
    await direct.click();
  }else{
    await nav.getByRole('button',{name:'Ещё',exact:true}).click();
    await main.getByRole('button',{name,exact:true}).click();
  }
  await page.getByRole('main',{name,exact:true}).waitFor();
}
async function form(title,submit,fields){
  const dialog=page.getByRole('dialog').filter({hasText:title});
  await dialog.waitFor();
  assert.equal(await dialog.locator('#form-account,#form-target,#form-debit,#form-credit').count(),0,'Ordinary financial forms use one combined balance');
  for(const [label,value] of Object.entries(fields)) await dialog.getByLabel(label,{exact:true}).fill(value);
  await dialog.getByRole('button',{name:submit,exact:true}).click();
  await dialog.waitFor({state:'hidden'});
}
const command=(name,args={})=>page.evaluate(([command,args])=>window.__TAURI_INTERNALS__.invoke(command,args),[name,args]);
const action=(name,data)=>command('action',{name,data});
const testImage=(fill='#9175de')=>page.evaluate((fill)=>{
  const canvas=document.createElement('canvas');canvas.width=48;canvas.height=32;
  const drawing=canvas.getContext('2d');drawing.fillStyle=fill;drawing.fillRect(0,0,48,32);
  return canvas.toDataURL('image/png').split(',')[1];
},fill);
async function onboard(nickname,walkGuide=false){
  await page.getByRole('heading',{name:'Добро пожаловать',exact:true}).waitFor();
  await page.getByRole('button',{name:'Продолжить без Google',exact:true}).click();
  await page.getByLabel('Игровой сервер').selectOption('Phoenix');
  await page.getByLabel('Игровой никнейм').fill(nickname);
  await page.getByLabel('Игровой статик').fill('0012345');
  await page.getByRole('button',{name:'Продолжить',exact:true}).click();
  await page.getByRole('heading',{name:'Перепроверьте статик'}).waitFor();
  await page.getByText('#12345',{exact:true}).waitFor();
  await page.getByRole('button',{name:'Подтвердить статик',exact:true}).click();
  if(walkGuide){
    const guide=page.locator('aside.guide');
    for(const heading of ['Сегодня','Цели','Перекуп','Фарм','Правовой центр','Виджеты']){
      await guide.getByRole('heading',{name:heading,exact:true}).waitFor();
      assert.equal(await page.locator('dialog[open]').count(),0);
      const bounds=await guide.evaluate(node=>({bottom:node.getBoundingClientRect().bottom,contentTop:document.querySelector('.workspace-content').getBoundingClientRect().top,blur:getComputedStyle(node).backdropFilter}));
      assert.ok(bounds.contentTop>=bounds.bottom-1&&bounds.blur==='none',JSON.stringify(bounds));
      await guide.getByRole('button',{name:heading==='Виджеты'?'Начать пользоваться':'Продолжить',exact:true}).click();
    }
  }else await page.getByRole('button',{name:'Пропустить обучение',exact:true}).click();
  await page.getByRole('heading',{name:'Привет, '+nickname+'!',exact:true}).waitFor();
}
async function fillModes(){
  const iso=days=>new Date(Date.now()-days*86400000).toISOString().slice(0,10);
  const {accounts}=await command('workspace');
  const bank=accounts.find(account=>account.name==='Банк').id;
  const cash=accounts.find(account=>account.name==='Наличные').id;
  const reserve=await action('account-add',{title:'Резерв',enabled:false});
  const entry=(type,account,amount,days,category,session)=>action('entry',{type,account,amount,date:iso(days),category,session});
  await entry('opening',bank,14205000,10,'Начальный баланс');
  await entry('opening',cash,2650000,10,'Начальный баланс');
  await entry('opening',reserve,8150000,10,'Начальный баланс');
  for(const [day,income,expense] of [[6,525000,80000],[5,350000,95000],[4,640000,120000],[3,420000,170000],[2,590000,75000],[1,520000,160000]]){
    await entry('income',bank,income,day,'Контракты');
    await entry('expense',bank,expense,day,'Транспорт');
  }
  await action('goal-add',{title:'BMW M5 F90',amount:38900000,priority:2,enabled:true});
  await action('goal-add',{title:'Гараж на 6 мест',amount:24000000,priority:1});
  await action('goal-add',{title:'Дом у побережья',amount:62000000,priority:0});
  const product=await action('stock-buy',{account:bank,title:'Диски BBS',units:7,amount:180000});
  await new Promise(resolve=>setTimeout(resolve,1050));
  await action('stock-sell',{account:bank,product,units:4,amount:280000,commission:300,quotedCost:720000});
  await action('stock-buy',{account:bank,title:'Комплект тюнинга',units:2,amount:210000});
  const session=await action('farm-start',{account:cash,title:'Контракты Los Santos'});
  await entry('income',cash,815000,0,'Выполненные контракты',session);
  await entry('expense',cash,90000,0,'Топливо',session);
  await action('farm-state',{id:session,state:1});
  // Age the paused session in the private fixture without waiting 53 minutes.
  execFileSync('python',['-c',`
import sqlite3, sys
with sqlite3.connect(sys.argv[1]) as db:
    change = db.execute("UPDATE farm_sessions SET active_seconds=3180, started=transition_at-3180 WHERE id=? AND state=1", (sys.argv[2],))
    assert change.rowcount == 1
`,database,session],{windowsHide:true});
  await action('farm-edit',{id:session,title:'Контракты Los Santos'});
}
try{
  if(!mode.startsWith('updater')){
    const choice=page.locator('#startup-language');
    await choice.or(page.locator('.shell')).or(page.locator('.welcome-shell')).waitFor();
    if(await choice.count()){
      if(mode==='profile-rules'){
        await choice.selectOption('uk');
        await page.getByRole('button',{name:'Продовжити',exact:true}).click();
        await page.getByRole('heading',{name:'Ласкаво просимо'}).waitFor();
        assert.equal((await command('bootstrap')).locale,'uk');
        await page.getByLabel('Ігровий сервер').selectOption('Phoenix');
        await page.getByLabel('Ігровий нікнейм').fill('NEXORA_QA_Locale');
        await page.getByRole('button',{name:'Продовжити без хмари'}).click();
        await page.getByRole('button',{name:'Пропустити навчання',exact:true}).click();
        await page.getByRole('heading',{name:'Вітаю, NEXORA_QA_Locale!'}).waitFor();
      }else{
        await page.getByRole('button',{name:'Продолжить',exact:true}).click();
      }
    }
  }
  if(mode==='assistant-local'){
    await onboard('NEXORA_QA_Assistant');
    await navigate('NEXORA AI');
    const invokeAssistant=(name,data={})=>command('assistant',{name,data});
    const model='qwen2.5:1.5b';
    await invokeAssistant('load_options',{cpuOnly:true});
    const status=await invokeAssistant('setup');
    assert.equal(status.running,true);
    if(!status.models.find(entry=>entry.id===model)?.installed){
      assert.equal(process.env.NEXORA_QA_ALLOW_OLLAMA_PULL,'1','Offline check requires the model to be present');
      await invokeAssistant('pull',{model});
    }
    assert.equal((await invokeAssistant('model_test',{model})).ok,true);
    await command('legal',{name:'sources',data:{}});
    execFileSync('python',['-c',`
import sqlite3, sys
from pathlib import Path
with sqlite3.connect(Path(sys.argv[1]).with_name('legal-library.sqlite3')) as db:
    db.execute("INSERT INTO documents(id,server,title,section,source,text) VALUES (9000001,'Phoenix','Fixture parking rule','QA','https://forum.majestic-rp.ru/','For this test scenario, all visitors must park at Blue Lot.')")
    db.execute("INSERT INTO documents(id,server,title,section,source,text) VALUES (9000002,'Denver','Fixture parking rule','QA','https://forum.majestic-rp.ru/','For this test scenario, all visitors must park at Orange Lot.')")
`,database],{windowsHide:true});
    await action('locale',{locale:'en'});
    const answer=await invokeAssistant('ask',{provider:'local',model,question:'Where must visitors park in this test?'});
    assert.match(answer.answer??'',/Blue Lot/i);
    assert.deepEqual(answer.sources.map(source=>source.id),[9000001]);
    assert.equal((await invokeAssistant('ask',{provider:'local',model,question:'Saxophone frequency'})).answer,null);
    await action('preference',{key:'game_processes',value:'ollama.exe'});
    const gameDeadline=Date.now()+12000;
    while(!(await command('workspace')).game&&Date.now()<gameDeadline)await new Promise(resolve=>setTimeout(resolve,200));
    assert.equal((await command('workspace')).game,true);
    await assert.rejects(invokeAssistant('ask',{provider:'local',model,question:'Where must visitors park?'}),
      cause=>String(cause).includes('GTA'));
    await invokeAssistant('load_options',{lowGame:true});
    const lowLoad=await invokeAssistant('ask',{provider:'local',model,question:'Where must visitors park in this test?'});
    assert.match(lowLoad.answer??'',/Blue Lot/i);
    const deadline=Date.now()+5000;
    let loaded;
    do{
      loaded=(await (await fetch('http://127.0.0.1:11434/api/ps')).json()).models;
      if(loaded.length)await new Promise(resolve=>setTimeout(resolve,150));
    }while(loaded.length&&Date.now()<deadline);
    assert.deepEqual(loaded,[]);
    console.log('Native Ollama offline answer, server isolation, GTA pause, CPU profile and unload passed');
  }else if(mode==='profile-rules'){
    await page.getByRole('button',{name:'Мій профіль',exact:true}).click();
    await page.getByRole('heading',{name:'Мій профіль'}).waitFor();
    await page.getByLabel('Мова інтерфейсу').selectOption('kk');
    await page.getByRole('heading',{name:'Менің профилім'}).waitFor();
    await page.getByLabel('Интерфейс тілі').selectOption('en');
    await page.getByRole('heading',{name:'My profile'}).waitFor();
    await page.getByLabel('Interface language').selectOption('ru');
    await page.getByRole('heading',{name:'Мой профиль'}).waitFor();
    await page.getByRole('button',{name:'Изменить никнейм',exact:true}).click();
    await page.getByLabel('Игровой никнейм',{exact:true}).fill('NEXORA_QA_Profile');
    await page.getByRole('button',{name:'Продолжить',exact:true}).click();
    await page.getByRole('button',{name:'Подтвердить',exact:true}).click();
    await page.getByRole('heading',{name:'NEXORA_QA_Profile',exact:true}).waitFor();
    await navigate('Правовой центр');
    await page.getByRole('heading',{name:'Официальные источники'}).waitFor();
    await page.getByRole('button',{name:'Основные правила проекта'}).waitFor();
    await page.getByRole('searchbox').fill('парковка');
    await page.getByRole('button',{name:'Поиск по правилам'}).click();
    await page.getByText('История',{exact:true}).click();
    await page.getByRole('button',{name:'парковка',exact:true}).waitFor();
    await screenshot('profile-rules-library');
    await navigate('NEXORA AI');
    await page.getByRole('heading',{name:'Дневной резерв Workers AI'}).waitFor();
    await navigate('О программе');
    await page.getByRole('heading',{name:/^NEXORA \d+\.\d+\.\d+/}).waitFor();
    await page.getByRole('button',{name:'Shikami',exact:true}).waitFor();
    console.log('Native locale, profile rename, rules history, AI and About passed');
  }else if(mode==='locale-overlays'){
    await onboard('NEXORA_QA_Languages');
    await action('preference',{key:'cloud_prompt_dismissed',value:'1'});
    await action('goal-add',{title:'QA goal localization',amount:1500,enabled:true});
    const variants={ru:['Цели','Фото ·','Выберите фото или перетащите сюда','Доход','Закрыть окно','Быстрый доход'],
      uk:['Цілі','Фото ·','Виберіть фото або перетягніть сюди','Дохід','Закрити вікно','Швидкий дохід'],
      en:['Goals','Photo ·','Choose or drop a photo here','Income','Close window','Quick income'],
      kk:['Мақсаттар','Фото ·','Фотосуретті таңдаңыз немесе осында сүйреңіз','Кіріс','Терезені жабу','Жылдам кіріс']};
    for(const [locale,labels] of Object.entries(variants)){
      await action('locale',{locale});await page.reload();
      await page.locator('.shell').waitFor();
      assert.equal(await page.evaluate(()=>document.documentElement.lang),locale);
      await page.locator('.bottom-nav').getByRole('button',{name:labels[0],exact:true}).click();
      await page.getByRole('button',{name:labels[1]+' QA goal localization'}).click();
      await page.getByText(labels[2],{exact:true}).waitFor();await screenshot('locale-photo-'+locale);
      await page.keyboard.press('Escape');
      const popup=context.waitForEvent('page');await command('native',{name:'quick',data:{}});const quick=await popup;
      await quick.getByRole('button',{name:labels[3],exact:true}).click();
      await quick.getByRole('heading',{name:labels[5],exact:true}).waitFor();
      await quick.screenshot({path:resolve(output,'locale-quick-'+locale+'.png')});
      await quick.getByRole('button',{name:labels[4],exact:true}).click();
    }
    console.log('Native photo dialog and quick forms localized in RU, UK, EN and KK');
  }else if(mode==='appearance'){
    await page.getByRole('heading',{name:'Добро пожаловать'}).waitFor();
    assert.equal(await page.getByLabel('Игровой сервер').inputValue(),'');
    await onboard('NEXORA_QA_Local');
    await page.locator('.nexora-workspace .lg-host .lg-view').first().waitFor();
    assert.deepEqual(await page.evaluate(()=>[
      getComputedStyle(document.querySelector('#app')).borderTopLeftRadius,
      getComputedStyle(document.querySelector('.main-glass-frame')).borderTopLeftRadius,
      document.documentElement.style.getPropertyValue('--window-alpha'),
    ]),['26px','26px','0.7']);
    // Native window controls still perform real maximize / restore; the
    // emitted state synchronizes the optical and client shapes.
    const maximize=page.getByRole('button',{name:'Развернуть',exact:true});
    await maximize.click();
    await page.waitForFunction(()=>document.documentElement.dataset.windowMaximized==='1');
    assert.deepEqual(await page.evaluate(()=>[
      getComputedStyle(document.querySelector('#app')).borderTopLeftRadius,
      getComputedStyle(document.querySelector('.main-glass-frame')).borderTopLeftRadius
    ]),['0px','0px']);
    await screenshot('main-window-maximized');
    await maximize.click();
    await page.waitForFunction(()=>document.documentElement.dataset.windowMaximized==='0');
    assert.equal(await page.locator('#app').evaluate(node=>getComputedStyle(node).borderRadius),'26px');
    await screenshot('main-window-rounded');
    await navigate('Настройки');
    await page.getByLabel('Игровой никнейм').fill('NEXORA_QA_Renamed');
    await page.getByRole('button',{name:'Сохранить никнейм'}).click();
    await page.getByText('Никнейм сохранён',{exact:true}).waitFor();
    assert.equal(await page.getByLabel('Прозрачность фона окна').isVisible(),true);
    assert.equal(await page.getByLabel('Прозрачность фона окна').inputValue(),'30');
    assert.equal(await page.getByRole('switch',{name:'Размытие рабочего стола и окон Windows'}).isChecked(),false);
    await page.getByLabel('Цветовая гамма').selectOption('ocean');
    const extras=page.locator('details.appearance-advanced');
    if(!await extras.evaluate(el=>el.open))await extras.locator('summary').click();
    await page.getByLabel('Фон окна').selectOption('solid');
    const fx=page.getByRole('switch',{name:'Интерактивные FX',exact:true});
    await fx.click();await page.waitForFunction(()=>document.documentElement.dataset.fx==='off');
    assert.equal((await command('preferences')).ui_fx_enabled,'0');
    assert.equal(await fx.isChecked(),false);
    await assert.rejects(action('preference',{key:'ui_fx_enabled',value:'invalid'}));
    assert.equal((await command('preferences')).ui_fx_enabled,'0');
    await fx.click();await page.waitForFunction(()=>document.documentElement.dataset.fx==='on');
    assert.equal((await command('preferences')).ui_fx_enabled,'1');
    assert.equal(await page.getByRole('switch',{name:'Сворачивать в трей при закрытии'}).isChecked(),true);
    await page.getByLabel('Прозрачность фона окна').fill('0');
    assert.deepEqual(await page.evaluate(()=>[document.documentElement.dataset.theme,document.documentElement.dataset.background,
      getComputedStyle(document.querySelector('#app')).backgroundColor,getComputedStyle(document.querySelector('#app')).backgroundImage]),['ocean','solid','rgb(12, 26, 40)','none']);
    await screenshot('settings-ocean-opaque');
    await page.getByLabel('Прозрачность фона окна').fill('35');
    await page.getByLabel('Размытие поверхностей интерфейса').fill('80');
    await page.getByLabel('Снижать нагрузку стекла при запущенной GTA').check();
    assert.deepEqual(await page.evaluate(()=>{
      const root=document.documentElement;
      return [root.style.getPropertyValue('--window-alpha'),parseFloat(root.style.getPropertyValue('--liquid-blur')).toFixed(1),root.dataset.glassAdaptive];
    }),['0.65','14.4','1']);
    await page.getByLabel('Прозрачность фона окна').fill('0');
    await navigate('Виджеты');
    const popup=context.waitForEvent('page');
    const widgetSwitch=page.getByRole('switch').first();
    await widgetSwitch.check();
    const widgetWindow=await popup;
    await widgetWindow.getByRole('button',{name:'Закрыть окно'}).click();
    await page.waitForFunction(()=>!(document.querySelector('input[role="switch"]')?.checked));
  }else if(mode==='offline-rules'){
    await onboard('NEXORA_QA_Rules',true);
    await navigate('Фарм');
    await page.getByRole('button',{name:'Начать сессию',exact:true}).click();
    const farmDialog=page.getByRole('dialog').filter({hasText:'Начать фарм'});
    const jobs=farmDialog.getByLabel('Работа',{exact:true});
    assert.equal(await jobs.locator('optgroup[label="Легальные работы"] option').count(),19);
    assert.equal(await jobs.locator('optgroup[label="Нелегальные работы"] option').count(),4);
    await jobs.selectOption('Дальнобойщик');
    assert.equal(await jobs.inputValue(),'Дальнобойщик');
    await jobs.selectOption('__custom');
    await farmDialog.getByLabel('Название работы').fill('Тестовая работа');
    await farmDialog.getByRole('button',{name:'Отмена',exact:true}).click();
    const catalog=await command('legal',{name:'catalog',data:{}});
    assert.ok(catalog.titles.some(item=>item.server==='Phoenix'&&item.title==='Уголовный кодекс'));
    assert.ok(catalog.titles.some(item=>item.server==='Phoenix'&&item.title==='Дорожный кодекс'));
    assert.ok(catalog.titles.some(item=>item.server===''&&item.title==='Основные правила проекта'));
    await navigate('Правовой центр');
    await page.getByRole('button',{name:/^Уголовный кодекс\s+\d+$/}).click();
    await page.getByRole('searchbox').fill('1.1');
    await page.getByRole('button',{name:'Поиск по правилам'}).click();
    const result=page.getByRole('button',{name:/Уголовный кодекс.*1\.1/}).first();
    await result.click();
    const reader=page.getByRole('dialog',{name:/Уголовный кодекс/});
    await reader.waitFor();
    assert.ok((await reader.locator('article p').first().innerText()).length>20);
    await screenshot('offline-rule-reader');
    await reader.getByRole('button',{name:'Закрыть',exact:true}).click();
    await reader.waitFor({state:'hidden'});
    await page.getByRole('button',{name:'Общие правила (OOC)',exact:true}).click();
    await page.getByRole('button',{name:/^Основные правила проекта\s+\d+$/}).waitFor();
    assert.equal(await page.getByRole('button',{name:/^Уголовный кодекс\s+\d+$/}).count(),0);
    await page.getByRole('searchbox').fill('ДК 1');
    await page.getByRole('button',{name:'Поиск по правилам'}).click();
    await page.getByRole('button',{name:/Дорожный кодекс.*1\.1/}).first().waitFor();
    await page.getByRole('button',{name:/Дорожный кодекс.*1\.2/}).first().waitFor();
    await action('preference',{key:'game_processes',value:'nexora-qa-never-game.exe'});
    await page.waitForTimeout(3500);
    for(const provider of ['local']){
      const direct=await command('assistant',{name:'ask',data:{provider,consent:true,model:'qwen2.5:1.5b',question:'Может ли госник меня кафать по 2.2 дк если я просто рубил дерево?'}});
      assert.equal(direct.verdict,'uncertain');
      assert.equal(direct.definition,true);
      assert.notEqual(direct.reference,true);
      assert.match(direct.evidenceQuote,/Бронированный автомобиль/);
      assert.match(direct.answer,/не самостоятельное основание задержания/u);
      assert.equal(direct.sources[0].section,'ДК · 2.2');
      const definition=await command('assistant',{name:'ask',data:{provider,consent:true,model:'qwen2.5:1.5b',question:'ДК 2.2'}});
      assert.equal(definition.reference,true);
      assert.equal(definition.answer,direct.evidenceQuote);
      const civil=await command('assistant',{name:'ask',data:{provider,consent:true,model:'qwen2.5:1.5b',question:'гк 21'}});
      assert.equal(civil.sources[0].section,'ГК · 21');
    }
    for(const question of ['гк 21','Что означает NRD?','Привет, что такое НРП?'])await assert.rejects(command('assistant',{name:'ask',data:{provider:'cloud',consent:true,model:'qwen2.5:1.5b',question}}),cause=>String(cause).includes('Google'));
    await navigate('NEXORA AI');
    await page.getByRole('combobox').first().waitFor();
    assert.equal(await page.getByRole('button',{name:'Облако',exact:true}).isDisabled(),true);
    const modelStatus=page.locator('button.secondary').filter({hasText:'Обновить статус'});
    await modelStatus.waitFor();
    await page.waitForFunction(()=>[...document.querySelectorAll('button.secondary')].some(button=>button.textContent.trim()==='Обновить статус'&&!button.disabled));
    const emit=(event,payload)=>page.evaluate(({event,payload})=>{
      const listeners=window.__internal_unstable_listeners_object_id__[event];
      if(!listeners)throw new Error('Missing native event listener: '+event);
      window.__internal_unstable_listeners_function_id__({event,payload},Object.getOwnPropertyNames(listeners).map(Number));
    },{event,payload});
    await emit('nexora-ai-download',{status:'aiDownloadModel',completed:500000000,total:1000000000,transferred:500000000});
    await page.getByText('50%',{exact:true}).waitFor();
    await page.waitForTimeout(650);
    await emit('nexora-ai-download',{status:'aiDownloadModel',completed:550000000,total:1000000000,transferred:550000000});
    await page.getByText('55%',{exact:true}).waitFor();
    await page.locator('.ai-download-progress').getByText(/МБ\/с/).waitFor();
    await screenshot('ai-download-progress');
    await emit('nexora-ai-calibration',{backend:'Vulkan',trial:2,completed:6,total:12});
    await page.getByText(/Vulkan · Контрольный запрос 2\/3/).waitFor();
    await page.locator('.ai-download-progress').getByRole('button',{name:'Отмена',exact:true}).waitFor();
    await screenshot('ai-calibration-progress');
    console.log('Offline corpus contains separate Phoenix criminal and traffic codes and OOC rules');
  }else if(mode==='sidebar-profile'){
    await onboard('NEXORA QA Whitelock');
    await page.getByRole('button',{name:'Расширенный',exact:true}).click();
    await page.locator('.sidebar-profile').waitFor();
    await navigate('Настройки');
    for(const scale of ['1','1.15','1.3','1.5']){
      await page.getByLabel('Масштаб интерфейса').selectOption(scale);
      await page.waitForTimeout(250);
      const layout=await page.locator('.sidebar-profile').evaluate(profile=>{
        const name=profile.querySelector('strong'), status=profile.querySelector('small');
        const nav=profile.parentElement.querySelector('nav');
        const box=profile.getBoundingClientRect(), text=name.getBoundingClientRect(), detail=status.getBoundingClientRect();
        return {height:text.height,line:parseFloat(getComputedStyle(name).lineHeight),nameTop:text.top,boxTop:box.top,statusTop:detail.top,nameBottom:text.bottom,statusBottom:detail.bottom,boxBottom:box.bottom,navBottom:nav.getBoundingClientRect().bottom};
      });
      assert.ok(layout.height>0&&layout.nameTop>=layout.boxTop&&layout.nameBottom<=layout.statusTop&&layout.statusBottom<=layout.boxBottom&&layout.navBottom<=layout.boxTop+1,JSON.stringify(layout));
      await screenshot('sidebar-profile-'+scale);
    }
    await page.getByLabel('Масштаб интерфейса').selectOption('1');
    await page.waitForFunction(()=>parseFloat(document.querySelector('.workspace').style.getPropertyValue('--workspace-fade-bottom'))>0);
    await page.locator('.workspace').evaluate(node=>node.scrollTop=node.scrollHeight);
    await page.waitForFunction(()=>parseFloat(document.querySelector('.workspace').style.getPropertyValue('--workspace-fade-bottom'))===0&&parseFloat(document.querySelector('.workspace').style.getPropertyValue('--workspace-fade-top'))>0);
    await screenshot('workspace-fade-bottom');
    await page.locator('.nexora-workspace .lg-host .lg-view').first().waitFor();
    execFileSync('python',['-c','import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute("INSERT OR REPLACE INTO local_settings(key,value) VALUES(\'ui_theme\',\'custom\')"); c.commit()',database],{windowsHide:true});
    assert.equal((await command('preferences')).ui_theme,'violet');
    await assert.rejects(action('preference',{key:'ui_theme',value:'custom'}));
  }else if(mode==='mini-assistant'){
    await onboard('NEXORA QA Assistant');
    await action('preference',{key:'game_processes',value:'nexora-qa-never-game.exe'});
    await page.waitForTimeout(3500);
    await command('assistant',{name:'ask',data:{provider:'local',model:'qwen2.5:1.5b',question:'ГК 21'}});
    await action('preference',{key:'ai_hotkey',value:'J'});
    await assert.rejects(action('preference',{key:'ai_voice_hotkey',value:'J'}));
    const quickPromise=context.waitForEvent('page');
    await command('native',{name:'quick',data:{}});
    const quick=await quickPromise;
    const assistantPromise=context.waitForEvent('page');
    await quick.getByRole('button',{name:'NEXORA AI',exact:true}).click();
    const mini=await assistantPromise;
    await mini.locator('.assistant-overlay').waitFor();
    await mini.getByText('История диалога',{exact:false}).waitFor();
    assert.match(await mini.locator('.legal-article').first().innerText(),/Гражданский кодекс|гражданских прав/);
    await mini.screenshot({path:resolve(output,'mini-assistant.png'),animations:'disabled',omitBackground:true});
    await Promise.all([mini.waitForEvent('close'),mini.getByRole('button',{name:'Закрыть',exact:true}).click()]);
  }else if(mode==='voice-bundle'){
    await onboard('NEXORA QA Voice');
    const status=await command('speech',{name:'status',data:{}});assert.equal(status.installed,true);
    const wav=readFileSync(new URL('../target/whisper-b5907-qa/qa-question.wav',import.meta.url)).toString('base64');
    const result=await command('speech',{name:'transcribe',data:{wav}});assert.match(result.text,/drivers.*park|park.*vehicles/i);console.log(result.text);
  }else if(mode==='model-delete'){
    await onboard('NEXORA QA Models');
    const initial=await command('assistant',{name:'setup',data:{}});assert.equal(initial.models.find(model=>model.id==='qwen2.5:1.5b').installed,true);assert.equal(initial.models.find(model=>model.id==='qwen2.5:3b').installed,true);
    await command('assistant',{name:'select_model',data:{model:'qwen2.5:1.5b'}});
    await assert.rejects(command('assistant',{name:'delete_model',data:{model:'qwen2.5:1.5b'}}));
    await command('assistant',{name:'delete_model',data:{model:'qwen2.5:1.5b',confirmed:true}});
    const final=await command('assistant',{name:'setup',data:{}});assert.equal(final.models.find(model=>model.id==='qwen2.5:1.5b').installed,false);assert.equal(final.models.find(model=>model.id==='qwen2.5:3b').installed,true);assert.equal(final.saved,'qwen2.5:3b');
  }else if(mode==='ai-calibration'){
    await onboard('NEXORA QA AI Calibration');
    const model='qwen2.5:1.5b';
    const result=await command('assistant',{name:'calibrate',data:{model}});
    assert.ok(result.scores.length>=1);
    assert.ok(result.scores.every(score=>score.tokensPerSecond>0&&score.scoreMs>0));
    assert.equal(result.backend,[...result.scores].sort((a,b)=>a.scoreMs-b.scoreMs)[0].backend);
    const setup=await command('assistant',{name:'setup',data:{}});
    assert.equal(setup.backends[model],result.backend);
    writeFileSync(resolve(output,'actual-calibration.json'),JSON.stringify(result,null,2));
    console.log(JSON.stringify({calibration:result}));
  }else if(mode==='ai-quality'){
    await onboard('NEXORA QA AI Quality');
    execFileSync('python',['-c','import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute("INSERT OR REPLACE INTO local_settings(key,value) VALUES(\'ai_backend_v3/qwen2.5:1.5b\',\'CUDA\')"); c.commit()',database],{windowsHide:true});
    const cases=JSON.parse(readFileSync(new URL('./assistant_eval_cases.json',import.meta.url),'utf8'));
    const results=[];
    for(const item of cases){
      if(!item.followup)await command('assistant',{name:'clear_history',data:{provider:'local'}});
      const start=performance.now();
      try{const result=await command('assistant',{name:'ask',data:{provider:'local',model:'qwen2.5:1.5b',question:item.question}});results.push({...item,result,elapsedMs:Math.round(performance.now()-start)});}
      catch(cause){results.push({...item,error:String(cause),elapsedMs:Math.round(performance.now()-start)});}
      writeFileSync(resolve(output,'assistant-quality.json'),JSON.stringify(results,null,2));
      if(results.at(-1)?.error?.includes('GTA'))break;
    }
    assert.equal(results.length,cases.length,'Evaluation interrupted');
  }else if(mode==='rc9-features'){
    await onboard('NEXORA_QA_RC9');
    const cancelled=crypto.randomUUID();
    await command('google_drive',{name:'cancel',requestId:cancelled});
    await assert.rejects(command('google_drive',{name:'connect',requestId:cancelled}),cause=>String(cause).includes('отменён'));
    await navigate('Имущество');
    await page.getByRole('button',{name:'Добавить имущество',exact:true}).first().click();
    const assetForm=page.getByRole('dialog').filter({hasText:'Добавить имущество'});
    await assetForm.getByLabel('Название',{exact:true}).fill('QA Sedan');
    await assetForm.getByLabel('Стоимость, $',{exact:true}).fill('50000');
    await assetForm.getByLabel('Категория',{exact:true}).selectOption('Транспортное средство');
    await assetForm.getByRole('button',{name:'Сохранить',exact:true}).click();
    await page.getByRole('heading',{name:'QA Sedan'}).waitFor();
    await page.getByRole('button',{name:'Действия имущества'}).click();
    await page.getByRole('button',{name:'Изменить',exact:true}).click();
    const edit=page.getByRole('dialog').filter({hasText:'Изменить имущество'});
    await edit.getByLabel('Стоимость, $',{exact:true}).fill('55000');
    await edit.getByRole('button',{name:'Сохранить',exact:true}).click();
    await edit.waitFor({state:'hidden'});
    assert.equal(String((await command('workspace')).assets[0].asset.value),'55000');
    await screenshot('owned-assets');
    await navigate('Фарм');
    await page.evaluate(()=>window.dispatchEvent(new PointerEvent('pointerup',{button:3,cancelable:true})));
    await page.getByRole('main',{name:'Имущество',exact:true}).waitFor();
    await page.evaluate(()=>window.dispatchEvent(new PointerEvent('pointerup',{button:4,cancelable:true})));
    await page.getByRole('main',{name:'Фарм',exact:true}).waitFor();
    await navigate('Настройки');
    assert.equal(await page.getByLabel('Адрес облачного API').count(),0);
    await page.getByLabel('Цветовая гамма').selectOption('ocean');
    await page.getByLabel('Масштаб интерфейса').selectOption('1.15');
    assert.equal(await page.getByLabel('Масштаб интерфейса').locator('option:checked').innerText(),'115%');
    assert.ok(await page.getByLabel('Язык интерфейса').evaluate(node=>parseFloat(getComputedStyle(node).paddingInlineEnd)>=12));
    await page.getByRole('button',{name:'Сбросить настройки интерфейса'}).click();
    await page.getByText('Оформление сброшено',{exact:true}).waitFor();
    assert.equal(await page.getByLabel('Цветовая гамма').inputValue(),'violet');
    assert.equal(await page.getByLabel('Масштаб интерфейса').inputValue(),'1');
    await page.getByText('Оформление сброшено',{exact:true}).waitFor({state:'hidden',timeout:7000});
    await screenshot('settings-reset');
  }else if(mode==='supporters-live'){
    await onboard('NEXORA_QA_Supporters');
    assert.equal(await page.getByRole('button',{name:/Поддержать проект|Поддержка проекта/}).count(),0);
    await navigate('О программе');
    const hall=await command('assistant',{name:'supporters',data:{period:'all'}});assert.ok(hall.count===null||Number.isInteger(hall.count));assert.ok(Array.isArray(hall.providers));
    await screenshot('deferred-support-help');
  }else if(mode==='service-live'){
    await onboard('NEXORA_QA_Service');
    const services=await command('assistant',{name:'services',data:{}});
    assert.equal(services.storage,true);
    assert.equal(services.ai,true);
    await page.locator('.service-indicator .server-dot[data-state="ready"]').waitFor({timeout:60000});
    await screenshot('live-service-health');
  }else if(mode==='backdrop'){
    await onboard('NEXORA_QA_Backdrop');
    await page.waitForFunction(()=>document.querySelector('.lg-host .lg-pane .lg-view')&&
      Array.from(document.querySelectorAll('feDisplacementMap')).some(node=>Number(node.getAttribute('scale'))!==0)&&
      Array.from(document.querySelectorAll('.lg-view')).some(node=>getComputedStyle(node).backdropFilter.includes('url(')));
    const radius=strength=>command('native',{name:'backdrop-radius',data:{strength}});
    for(const strength of [0,1,2,5,12,20,48,100,0,1,0]){
      const result=await radius(strength);
      assert.ok(strength===0?result.state==='clear':['active','fallback'].includes(result.state));
    }
    await assert.rejects(radius(101));
    console.log('WebView2 applies the optical filter; native backdrop requests return active, clear or explicit capability fallback. Actual native blur requires separate pixel proof.');
  }else if(mode==='rc12-reported-bugs'){
    await onboard('NEXORA QA Reported Bugs',true);
    const results=await command('legal',{name:'search',data:{query:'УК5.5',scope:'ooc',title:'Дорожный кодекс',favorites:false}});
    assert.ok(results.some(item=>item.server==='Phoenix'&&item.title==='Уголовный кодекс'&&item.section.endsWith('5.5')));
    const ask=question=>command('assistant',{name:'ask',data:{provider:'local',model:'qwen2.5:1.5b',question}});
    const missing=await ask('Меня кафают по 1.12 УК че делать я просто деревья рубил');
    assert.ok(missing.missingReference.includes('1.12')&&missing.guidance.includes('основание задержания'));
    const known=await ask('Меня кафают по УК 5.5 что делать');
    assert.equal(known.verdict,'uncertain');assert.notEqual(known.reference,true);
    assert.ok(known.answer&&known.answer!=='null'&&known.guidance.includes('жалоб'));
    assert.match(known.evidenceQuote,/добровольно сдавшее/u);
    assert.match(known.answer,/не автоматическое оправдание/u);
    assert.ok(known.sources.some(item=>item.section.endsWith('5.5')));
    const compact=await ask('Меня кафают по УК5.5 что делать');
    assert.equal(compact.verdict,'uncertain');assert.notEqual(compact.reference,true);
    assert.equal(compact.evidenceQuote,known.evidenceQuote);
    assert.ok(compact.sources.some(item=>item.section.endsWith('5.5')));
    await navigate('NEXORA AI');
    await page.getByRole('textbox',{name:'Задать вопрос'}).fill('Меня кафают по УК 5.5 что делать');
    await page.getByRole('button',{name:'Задать вопрос',exact:true}).click();
    await page.getByRole('heading',{name:'Что сделать сейчас'}).waitFor();
    await page.getByRole('heading',{name:'Недостаточно данных для однозначной оценки'}).waitFor();
    await page.getByText('Цитата из сохранённой редакции',{exact:true}).waitFor();
    assert.equal(await page.locator('[aria-label="Ответ помощника"]').getByText('null',{exact:true}).count(),0);
    assert.equal(await page.getByRole('switch',{name:'Озвучивать ответы (локальный голос Windows)'}).count(),0);
    assert.equal(await page.getByRole('button',{name:'Установить голос Windows'}).count(),0);
    await page.getByRole('button',{name:'Голосовой ввод'}).waitFor();
    await page.getByRole('heading',{name:'Что сделать сейчас'}).scrollIntoViewIfNeeded();
    await screenshot('reported-practical-answer');
    await page.getByRole('textbox',{name:'Задать вопрос'}).fill('1.12 УК');
    await page.getByRole('button',{name:'Задать вопрос',exact:true}).click();
    await page.getByRole('heading',{name:'Статья не найдена'}).waitFor();
    assert.equal(await page.getByRole('heading',{name:'Недостаточно данных для однозначной оценки'}).count(),0);
    const gameSwitch=page.getByRole('switch',{name:/Разрешить выбранную модель во время GTA/});
    await gameSwitch.check();
    await page.waitForFunction(()=>[...document.querySelectorAll('input[role="switch"]')].some(input=>input.parentElement.textContent.includes('Разрешить выбранную модель')&&input.checked&&!input.disabled));
    assert.equal((await command('assistant',{name:'setup',data:{}})).allowGame,true);
    await action('preference',{key:'game_processes',value:'Nexora.exe'});
    const gameDeadline=Date.now()+12000;
    while(!(await command('workspace')).game&&Date.now()<gameDeadline)await new Promise(resolve=>setTimeout(resolve,200));
    assert.equal((await command('workspace')).game,true);
    const setup=await command('assistant',{name:'setup',data:{}});
    const downloadable=setup.models.find(item=>item.id!=='qwen2.5:1.5b'&&!item.installed&&item.min<=setup.ram&&(setup.freeGiB===null||setup.freeGiB>=item.gb));
    if(downloadable){
      await page.getByLabel('Qwen2.5',{exact:true}).selectOption(downloadable.id);
      await page.waitForFunction(()=>[...document.querySelectorAll('button')].some(button=>/^(Скачать модель|Установить локальный ИИ)$/.test(button.textContent.trim())&&!button.disabled));
    }
  }else if(mode==='rc11-farm-and-rules'){
    await onboard('NEXORA_QA_RC11');
    const account=(await command('workspace')).accounts[0].id;
    const settings={slots:[{account,region:{x:0,y:0,width:40,height:20},track:true}],interval:3,maxDelta:1000000,delivery:true,reportRegion:null};
    await command('farm_capture',{name:'save',data:{...settings,job:'Дальнобойщик'}});
    await command('farm_capture',{name:'save',data:{...settings,job:'Таксист',interval:7}});
    const truck=await command('farm_capture',{name:'status',data:{job:'Дальнобойщик'}});
    const taxi=await command('farm_capture',{name:'status',data:{job:'Таксист'}});
    assert.equal(truck.config.delivery,true);assert.equal(taxi.config.delivery,false);assert.equal(taxi.config.interval,7);assert.equal(truck.config.interval,3);
    assert.equal(truck.capability.report,'truck');
    assert.equal(taxi.capability.mode,'balance_only');
    const manual=await command('farm_capture',{name:'status',data:{job:'Рыбак'}});
    assert.equal(manual.capability.mode,'manual');assert.equal(manual.ready,false);
    // Preview must reject before hiding the window or reading any pixel.
    await assert.rejects(command('farm_capture',{name:'preview',data:{job:'Рыбак'}}));
    await assert.rejects(command('farm_capture',{name:'save',data:{...settings,job:'Рыбак'}}));
    const hunter=await command('farm_capture',{name:'status',data:{job:'Охотник'}});
    assert.equal(hunter.capability.report,'hunter');assert.equal(hunter.ready,false);
    await assert.rejects(command('farm_capture',{name:'save',data:{...settings,job:'Охотник',reportRegion:{x:0,y:0,width:300,height:300}}}));
    await command('farm_capture',{name:'save',data:{...settings,slots:[],job:'Охотник',reportRegion:{x:0,y:0,width:300,height:300}}});
    const hunterReport=await command('farm_capture',{name:'status',data:{job:'Охотник'}});
    assert.equal(hunterReport.config.delivery,false);assert.equal(hunterReport.ready,true);

    const chapter=await command('legal',{name:'search',data:{query:'дк 1',scope:'ic'}});
    assert.ok(chapter.some(item=>item.section==='ДК · 1.1')&&chapter.some(item=>item.section==='ДК · 1.2'));
    // The pinned Phoenix archive has exactly one ДК 2.2, a definition of
    // an armored vehicle, not an independent ground for detention. It cannot
    // establish all facts of the reported incident. A bare citation is a
    // separate extractive lookup, not a situational verdict.
    const lookup=await command('assistant',{name:'ask',data:{provider:'local',question:'ДК 2.2'}});
    assert.equal(lookup.reference,true);
    assert.equal(lookup.sources.length,1);
    assert.equal(lookup.sources[0].server,'Phoenix');
    assert.equal(lookup.sources[0].title,'Дорожный кодекс');
    assert.equal(lookup.sources[0].section,'ДК · 2.2');
    assert.match(lookup.answer,/Бронированный автомобиль/u);
    assert.ok(lookup.verdict==null);
    const exact=await command('assistant',{name:'ask',data:{provider:'local',question:'Может ли госник кафать по ДК 2.2, если я рубил дерево?'}});
    assert.equal(exact.verdict,'uncertain');
    assert.equal(exact.definition,true);
    assert.notEqual(exact.reference,true);
    assert.equal(exact.evidenceQuote,lookup.answer);
    assert.match(exact.answer,/не самостоятельное основание задержания/u);
    assert.match(exact.guidance,/основани[ея] задержания/u);
    assert.ok(exact.sources.some(item=>item.server==='Phoenix'&&item.title==='Дорожный кодекс'&&item.section==='ДК · 2.2'));
    assert.ok(exact.sources.every(item=>item.server===''||item.server==='Phoenix'));
    // Real user's contextual NRD question, without article number. The
    // archived common rule speaks about unrealistic driving, not forestry.
    const contextual=await command('assistant',{name:'ask',data:{provider:'local',question:'Меня кафают за НРД, хотя я просто рубил деревья'}});
    assert.equal(contextual.verdict,'uncertain');
    assert.ok(contextual.missingReference==null);
    assert.match(contextual.answer,/OOC/u);
    assert.match(contextual.answer,/неправдоподобному вождению/u);
    assert.match(contextual.evidenceQuote,/Drive\s*[-–—]\s*вождение/iu);
    assert.ok(contextual.sources.some(item=>item.server===''&&item.title==='Основные правила проекта'));
    assert.ok(contextual.sources.every(item=>item.server===''||item.server==='Phoenix'));
    const unknown=await command('assistant',{name:'ask',data:{provider:'local',question:'Меня кафают по 1.12 УК за то, что я рубил дерево'}});
    assert.equal(unknown.verdict,'uncertain');
    assert.equal(unknown.missingReference,'Уголовный кодекс 1.12');
    assert.match(unknown.guidance,/основани[ея] задержания/u);
    assert.ok(unknown.evidenceQuote==null);
    assert.ok(!unknown.sources.some(item=>item.server==='Phoenix'&&item.title==='Уголовный кодекс'&&item.section.endsWith(' · 1.12')));
    await action('preference',{key:'ui_experimental_glass',value:'1'});
    await action('preference',{key:'ui_effects',value:'high'});
    await navigate('Виджеты');
    await page.locator('.widget-setting').first().waitFor();
    await page.waitForFunction(()=>document.documentElement.dataset.liquid==='on');
    const cardStyles=await page.locator('.widget-setting').evaluateAll(elements=>elements.map(element=>{
      const style=getComputedStyle(element);return [element.classList.contains('lg-host'),style.backgroundColor,style.backgroundImage,style.borderColor,style.boxShadow];
    }));
    assert.ok(cardStyles.length>=10&&cardStyles.every(style=>!style[0]&&JSON.stringify(style)===JSON.stringify(cardStyles[0])));
    await screenshot('widget-settings-uniform');
    const widgetEvent=context.waitForEvent('page');
    await action('farm-start',{account,title:'Дальнобойщик',showWidget:true,autoCapture:false});
    const widget=await widgetEvent;
    await widget.locator('.farm-widget-controls').waitFor({state:'attached'});
    const collapsed=await widget.evaluate(()=>innerHeight);
    assert.ok(collapsed<=130);
    const sampleMotion=event=>widget.evaluate(async event=>{
      const pane=document.querySelector('.farm-widget');
      const frames=[];
      pane.dispatchEvent(new PointerEvent(event));
      const start=performance.now();
      while(performance.now()-start<460){await new Promise(requestAnimationFrame);frames.push([innerHeight,pane.getBoundingClientRect().height]);}
      return frames;
    },event);
    const opening=await sampleMotion('pointerenter');
    await widget.waitForFunction(before=>innerHeight>=before+40,collapsed);
    await widget.locator('.widget-controls-visible').waitFor();
    const expanded=await widget.evaluate(()=>innerHeight);
    assert.ok(opening.some(([,height])=>height>collapsed+3&&height<expanded-3),'Widget did not animate its visible height');
    assert.ok(new Set(opening.map(([height])=>height)).size<=2,'Native window resized repeatedly');
    await widget.screenshot({path:resolve(output,'farm-widget-expanded.png'),animations:'disabled',omitBackground:true});
    const closing=await sampleMotion('pointerleave');
    await widget.waitForFunction(before=>Math.abs(innerHeight-before)<2,collapsed);
    assert.ok(closing.some(([,height])=>height>collapsed+3&&height<expanded-3),'Widget did not animate its closing height');
    assert.ok(new Set(closing.map(([height])=>height)).size<=2,'Native window resized repeatedly while closing');
    await widget.screenshot({path:resolve(output,'farm-widget-collapsed.png'),animations:'disabled',omitBackground:true});
  }else if(mode==='auxiliary'){
    await onboard('NEXORA_QA_Windows');
    const {accounts}=await command('workspace');
    await action('entry',{type:'opening',account:accounts[0].id,amount:20850000,date:new Date().toISOString().slice(0,10)});
    const capture=async (popup,name)=>{
      await popup.locator('.overlay').waitFor();
      assert.deepEqual(await popup.evaluate(()=>[document.documentElement,document.body,document.querySelector('#app')].map(node=>getComputedStyle(node).backgroundColor)),Array(3).fill('rgba(0, 0, 0, 0)'));
      await popup.screenshot({path:resolve(output,name+'.png'),animations:'disabled',omitBackground:true});
    };
    await navigate('Виджеты');
    const widgetEvent=context.waitForEvent('page');
    await page.getByRole('switch').first().check();
    const widget=await widgetEvent;
    await widget.getByText('Баланс',{exact:true}).waitFor();
    await capture(widget,'window-balance');
    const sizeBefore=await widget.evaluate(()=>({width:innerWidth,height:innerHeight}));
    await page.getByLabel('Размер виджета').selectOption('1.3');
    await widget.waitForFunction(before=>innerWidth>=before.width*1.25&&innerHeight>=before.height*1.25,sizeBefore);
    await page.getByLabel('Непрозрачность',{exact:true}).fill('80');
    await widget.locator('.widget-low-opacity').waitFor();
    await capture(widget,'window-balance-low-opacity');
    await page.getByRole('checkbox',{name:'Фон виджета'}).uncheck();
    await page.getByRole('checkbox',{name:'Обводка без фона'}).check();
    await widget.locator('.widget-outline-only').waitFor();
    assert.equal(await widget.locator('.widget-outline-only').evaluate(node=>getComputedStyle(node).backgroundColor),'rgba(0, 0, 0, 0)');
    await capture(widget,'window-balance-outline');
    const quickEvent=context.waitForEvent('page');
    await command('native',{name:'quick',data:{}});
    const quick=await quickEvent;
    const income=quick.getByRole('button',{name:'Доход',exact:true});
    await income.waitFor();
    await capture(quick,'window-quick');
    await income.click();
    await quick.getByRole('heading',{name:'Быстрый доход'}).waitFor();
    await capture(quick,'window-income');
    await quick.getByRole('button',{name:'В главное меню'}).click();
    await quick.getByRole('button',{name:'Расход',exact:true}).click();
    await quick.getByRole('heading',{name:'Быстрый расход'}).waitFor();
    await capture(quick,'window-expense');
    await command('native',{name:'minimize',data:{}});
    await capture(widget,'window-widget-after-main-minimize');
  }else if(mode.startsWith('updater')){
    const locale=mode==='updater'?'ru':mode.split('-')[1];
    const headings={ru:'Обновление NEXORA',uk:'Оновлення NEXORA',en:'NEXORA update',kk:'NEXORA жаңартуы'};
    await page.getByRole('heading',{name:headings[locale],exact:true}).waitFor();
    assert.equal(await page.evaluate(()=>document.documentElement.lang),locale);
    await page.screenshot({path:resolve(output,'window-updater-'+locale+'.png'),animations:'disabled',omitBackground:true});
    for(const [width,height] of [[540,530],[420,415]]){
      await page.setViewportSize({width,height});
      const dimensions=await page.locator('.updater-window').evaluate(node=>({clientWidth:node.clientWidth,scrollWidth:node.scrollWidth,clientHeight:node.clientHeight,scrollHeight:node.scrollHeight,overflow:getComputedStyle(node).overflow,progressScrollbar:getComputedStyle(node.querySelector('.updater-progress')).scrollbarWidth}));
      assert.equal(dimensions.overflow,'hidden');assert.equal(dimensions.progressScrollbar,'none');
      assert.ok(dimensions.scrollWidth<=dimensions.clientWidth+1&&dimensions.scrollHeight<=dimensions.clientHeight+1,JSON.stringify(dimensions));
    }
  }else if(mode==='offline'){
    assert.equal((await command('bootstrap')).cloudAvailable,true);
    await onboard('NEXORA_QA_Offline');
    await page.getByRole('button',{name:'Записать доход',exact:true}).click();
    await form('Новый доход','Записать',{'Сумма, $':'500'});
    await page.getByText('$500',{exact:true}).waitFor();
    const status=await command('cloud',{name:'status',data:{}});
    assert.equal(status.connected,false);
    assert.equal(status.staged,false);
    assert.equal(status.enabled,false);
    assert.ok(status.status.pending>0);
    assert.equal(await command('cloud',{name:'sync',data:{}}),null);
    await assert.rejects(command('cloud',{name:'enable',data:{}}));
    const account=(await command('workspace')).accounts[0].id;
    const goal=await action('goal-add',{title:'Цель без сети',amount:1500,enabled:true});
    const trade=await action('stock-buy',{title:'Товар без сети',account,amount:50,units:1});
    await action('rental-asset',{title:'Имущество без сети',category:'Гараж',amount:500});
    const rental=(await command('workspace')).assets[0].asset.id;
    const first=await testImage('#a361ba'),replacement=await testImage('#3074ab');
    for(const [entity,id] of Object.entries({goal,trade,rental})){
      const media=(name,bytes)=>command('photo',{name,entity,id,bytes});
      assert.match(await media('put',first),/^data:image\/webp/);
      const old=await media('thumb');
      await media('put',replacement);
      assert.notEqual(await media('thumb'),old);
      assert.match(await media('full'),/^data:image\/webp/);
      await media('remove');
      assert.equal(await media('thumb'),null);
    }
    const photosQueued=await command('cloud',{name:'status',data:{}});
    assert.ok(photosQueued.status.pending>=status.status.pending+3);
    console.log(JSON.stringify({offlinePhotos:['goal','trade','rental']}));
  }else if(mode==='glass-performance'||mode==='glass-live-gta'){
    const live=mode==='glass-live-gta';
    const presentMon=process.env.NEXORA_PRESENTMON_PATH;
    const gamePid=process.env.NEXORA_GTA_PID;
    if(live)assert.ok(presentMon&&gamePid,'PresentMon path and active GTA PID are required');
    await page.setViewportSize({width:1280,height:800});
    await onboard('NEXORA_QA_Glass');
    await fillModes();
    await page.getByRole('button',{name:'Расширенный',exact:true}).click();
    await page.getByRole('heading',{name:'Финансовый центр'}).waitFor();
    const results=[];
    for(const config of [
      {name:'ordinary',glass:false,blur:false,adaptive:false},
      {name:'liquid',glass:true,blur:false,adaptive:false},
      {name:'liquid-blur',glass:true,blur:true,adaptive:false},
      {name:'liquid-adaptive-simulated',glass:true,blur:true,adaptive:true},
    ]){
      for(const [key,value] of Object.entries({ui_effects:'high',ui_experimental_glass:config.glass?'1':'0',
        ui_window_opacity:config.glass?'65':'100',ui_glass_system_blur:config.blur?'1':'0',ui_backdrop_strength:'60',ui_glass_adaptive:config.adaptive?'1':'0'})){
        await action('preference',{key,value});
      }
      const rendered=({glass,adaptive})=>document.documentElement.dataset.liquid===(glass?'on':'off')&&
        document.documentElement.dataset.glassAdaptive===(adaptive?'1':'0')&&document.documentElement.dataset.effects==='high';
      // Preference notifications can overtake one another while native composition is changing.
      // Reapply the final value so the measurement starts only after the target state is rendered.
      try{await page.waitForFunction(rendered,config,{timeout:5000});}
      catch{await action('preference',{key:'ui_glass_adaptive',value:config.adaptive?'1':'0'});await page.waitForFunction(rendered,config,{timeout:10000});}
      await command('native',{name:'backdrop-radius',data:{strength:config.blur?60:0}});
      if(live)await page.waitForFunction(()=>document.documentElement.dataset.glassGame==='1');
      else if(config.adaptive)await page.evaluate(()=>document.documentElement.dataset.glassGame='1');
      await page.waitForTimeout(600);
      await screenshot('glass-'+config.name);
      const seconds=12;
      const sampler=captureProcessTree(seconds);
      await sampler.ready;
      const gtaCapture=live?new Promise((resolveCapture,reject)=>execFile(presentMon,['--process_id',gamePid,'--session_name',`NexoraQA-${appPid}-${config.name}`,'--timed',String(seconds),'--terminate_after_timed','--no_console_stats','--v1_metrics','--output_file',resolve(output,config.name+'-gta.csv')],{windowsHide:true},(cause)=>cause?reject(cause):resolveCapture())):Promise.resolve();
      const frames=page.evaluate(duration=>new Promise(resolve=>{
        const intervals=[];let previous=performance.now(),started=previous;
        function frame(now){intervals.push(now-previous);previous=now;if(now-started<duration)requestAnimationFrame(frame);
          else{intervals.sort((a,b)=>a-b);resolve({frames:intervals.length,medianMs:intervals[Math.floor(intervals.length*.5)],p95Ms:intervals[Math.floor(intervals.length*.95)],p99Ms:intervals[Math.floor(intervals.length*.99)]});}}
        requestAnimationFrame(frame);
      }),seconds*1000+100);
      const metric=page.getByRole('group',{name:'Показатель графика'});
      for(let index=0;index<6;index++){
        await metric.getByRole('button',{name:index%2?'Капитал':'Расходы',exact:true}).click();
        await page.waitForTimeout(250);
      }
      await gtaCapture;
      results.push({mode:config.name,...await sampler.result,...await frames});
      writeFileSync(resolve(output,'glass-performance.json'),JSON.stringify({liveGta:live,results},null,2));
    }
    writeFileSync(resolve(output,'glass-performance.json'),JSON.stringify({liveGta:live,results},null,2));
    console.log(JSON.stringify({glassPerformance:results}));
    await page.evaluate(()=>document.documentElement.dataset.glassGame='0');
  }else if(mode==='website-screens'){
    await page.setViewportSize({width:1280,height:800});
    await onboard('Alex Morgan');
    await fillModes();
    await page.getByRole('heading',{name:'BMW M5 F90'}).waitFor();
    const highResolution=async(target,name,width,height)=>{
      const session=await context.newCDPSession(target);
      try{
        await session.send('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor:2,mobile:false});
        await target.waitForTimeout(450);
        const frame=await session.send('Page.captureScreenshot',{format:'png',fromSurface:true,captureBeyondViewport:false});
        writeFileSync(resolve(output,'web-'+name+'.png'),Buffer.from(frame.data,'base64'));
      }finally{await session.send('Emulation.clearDeviceMetricsOverride');await session.detach();}
    };
    await highResolution(page,'simple',1280,800);
    await page.getByRole('button',{name:'Расширенный',exact:true}).click();
    await page.getByRole('heading',{name:'Финансовый центр'}).waitFor();
    await highResolution(page,'dashboard',1280,800);
    await navigate('Цели');await highResolution(page,'goals',1280,800);
    await navigate('Фарм');await highResolution(page,'farm',1280,800);
    await navigate('Правовой центр');
    await page.getByRole('searchbox').fill('дк 1');
    await page.getByRole('button',{name:'Поиск по правилам'}).click();
    await page.getByRole('button',{name:/Дорожный кодекс.*1\.1/}).first().waitFor();
    await highResolution(page,'rules',1280,800);
    const popup=context.waitForEvent('page');
    await command('native',{name:'quick',data:{}});
    const quick=await popup;await quick.locator('.quick-menu').waitFor();
    const size=await quick.evaluate(()=>({width:innerWidth,height:innerHeight}));
    await highResolution(quick,'quick',size.width,size.height);
  }else if(mode==='modes'||premium){
    await page.setViewportSize({width:1280,height:800});
    await onboard('Shikami QA');
    if(premium){
      await screenshot('00-simple-empty');
      await navigate('Склад');
      await screenshot('01-stock-empty');
      await navigate('Сегодня');
    }
    await fillModes();
    await page.getByRole('heading',{name:'BMW M5 F90'}).waitFor();
    await page.getByText(/00:53:00/).waitFor();
    assert.equal(await page.locator('.chart').count(),0);
    assert.deepEqual(await page.getByRole('navigation',{name:'Разделы NEXORA'}).getByRole('button').allTextContents(),
      ['Сегодня','Цели','Перекуп','Фарм','Ещё']);
    const viewport=await page.locator('.workspace').evaluate(node=>({client:node.clientHeight,scroll:node.scrollHeight,dpi:devicePixelRatio}));
    assert.ok(Math.abs(viewport.dpi-1)<1e-5);
    assert.ok(viewport.scroll<=viewport.client,JSON.stringify(viewport));
    const balance=await page.locator('.simple-balance .display-money').innerText();
    await screenshot('24-mode-simple');
    await page.getByRole('button',{name:'Расширенный',exact:true}).click();
    await page.getByRole('heading',{name:'Финансовый центр'}).waitFor();
    const operations=page.locator('.finance-recent li strong');
    await operations.first().waitFor();
    assert.equal(await operations.count(),5);
    assert.equal(await page.locator('.finance-metrics dt').first().innerText(),'Общий баланс');
    assert.equal(await page.locator('.finance-metrics dd').count(),4);
    assert.equal(await page.locator('.finance-metrics dd').first().innerText(),balance);
    const fullNavigation=page.getByRole('navigation',{name:'Разделы NEXORA'});
    for(const [name,count] of [['Финансы',6],['Игра',6],['Сообщество',4],['Приложение',6]]){
      assert.equal(await fullNavigation.getByRole('group',{name,exact:true}).getByRole('button').count(),count);
    }
    const chart=page.getByRole('img',{name:/График/});
    const original=await chart.getAttribute('aria-label');
    await page.getByRole('button',{name:'14 дн.',exact:true}).click();
    assert.equal(await page.getByRole('button',{name:'14 дн.',exact:true}).getAttribute('aria-pressed'),'true');
    const metric=page.getByRole('group',{name:'Показатель графика'});
    await metric.getByRole('button',{name:'Расходы',exact:true}).click();
    assert.notEqual(await chart.getAttribute('aria-label'),original);
    await metric.getByRole('button',{name:'Капитал',exact:true}).click();
    await page.getByRole('button',{name:'7 дн.',exact:true}).click();
    await page.locator('.workspace').evaluate(node=>node.scrollTo(0,0));
    await screenshot('25-mode-advanced');
    if(!premium){
      await navigate('Доходы');
      await page.getByRole('button',{name:'Действия операции'}).first().click();
      const menu=page.locator('.row-menu-popover:popover-open');
      await menu.waitFor();
      assert.ok(await menu.evaluate(node=>{const r=node.getBoundingClientRect();return node.contains(document.elementFromPoint(r.left+r.width/2,r.top+r.height/2));}));
      await screenshot('operation-row-popover');
      await page.keyboard.press('Escape');
      await menu.waitFor({state:'hidden'});
      await navigate('Сегодня');
    }
    if(premium){
      const keyboard=page.getByRole('button',{name:'Изучить значения графика стрелками'});
      await keyboard.focus();
      await keyboard.press('Home');
      await page.locator('.chart-tooltip').waitFor();
      await screenshot('26-chart-point');
      const idle=await captureProcessTree().result;
      const activeSample=captureProcessTree();
      await activeSample.ready;
      await page.getByRole('button',{name:'Всё время',exact:true}).click();
      await chart.waitFor();
      await page.getByRole('group',{name:'Период графика'}).getByRole('button',{name:'Сегодня',exact:true}).click();
      assert.equal(await page.locator('.chart-timeline span').count(),1);
      await page.getByRole('button',{name:'Свой',exact:true}).click();
      const today=new Date().toISOString().slice(0,10);
      await page.getByLabel('С',{exact:true}).fill(today);
      await page.getByLabel('По',{exact:true}).fill(today);
      await chart.waitFor();
      await metric.getByRole('button',{name:'Чистая прибыль'}).click();
      await page.locator('.finance-entry').first().click();
      await page.getByRole('dialog',{name:'Подробности операции'}).waitFor();
      await screenshot('27-operation-detail');
      await page.getByRole('dialog',{name:'Подробности операции'}).getByRole('button',{name:'Закрыть'}).click();
      await page.getByRole('button',{name:'Свернуть панель'}).click();
      await page.locator('.sidebar-collapsed').waitFor();
      await page.getByRole('button',{name:'Развернуть панель'}).click();
      await page.getByRole('button',{name:'7 дн.',exact:true}).click();
      await metric.getByRole('button',{name:'Капитал',exact:true}).click();
      const drawStart=Date.now();
      while(Date.now()-drawStart<1900){
        await metric.getByRole('button',{name:'Расходы',exact:true}).click();
        await metric.getByRole('button',{name:'Капитал',exact:true}).click();
        await page.getByRole('button',{name:'14 дн.',exact:true}).click();
        await page.getByRole('button',{name:'7 дн.',exact:true}).click();
      }
      const active=await activeSample.result;
      await captureTransition();
      const sizes=[[1024,768],[1280,800],[1920,1080],[2560,1440],[3440,1440],[3840,2160]];
      for(const modeLabel of ['Расширенный','Простой']){
        await page.getByRole('button',{name:modeLabel,exact:true}).click();
        await page.locator(modeLabel==='Простой'?'.simple-dashboard':'.finance-dashboard').waitFor();
        for(const [width,height] of sizes){
          await page.setViewportSize({width,height});
          await page.locator('.workspace').evaluate(node=>node.scrollTo(0,0));
          const over=await page.locator('.workspace').evaluate(node=>node.scrollWidth-node.clientWidth);
          assert.ok(over<=1,`${modeLabel} ${width}x${height} horizontal overflow ${over}`);
          await screenshot(`size-${modeLabel==='Простой'?'simple':'advanced'}-${width}x${height}`);
        }
      }
      const devtools=await context.newCDPSession(page);
      const scales=[1,1.25,1.5,1.75,2];
      const scaleResults=[];
      for(const deviceScaleFactor of scales){
        const width=Math.round(1280/deviceScaleFactor), height=Math.round(800/deviceScaleFactor);
        await page.setViewportSize({width,height});
        await devtools.send('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor,mobile:false});
        const result=await page.locator('.workspace').evaluate(node=>({dpi:devicePixelRatio,width:innerWidth,height:innerHeight,over:node.scrollWidth-node.clientWidth}));
        assert.ok(result.over<=1,JSON.stringify(result));
        assert.equal(result.dpi,deviceScaleFactor);
        scaleResults.push(result);
        const shot=await devtools.send('Page.captureScreenshot',{format:'png'});
        writeFileSync(resolve(output,'dpi-simple-'+Math.round(deviceScaleFactor*100)+'.png'),Buffer.from(shot.data,'base64'));
      }
      await devtools.send('Emulation.clearDeviceMetricsOverride');
      await devtools.detach();
      await page.setViewportSize({width:1280,height:800});
      await page.getByRole('button',{name:'Расширенный',exact:true}).click();
      await page.locator('.finance-dashboard').waitFor();
      await navigate('Настройки');
      const quality=page.getByLabel('Качество эффектов');
      await quality.selectOption('minimal');
      assert.equal(await page.locator('.settings-card').first().evaluate(node=>getComputedStyle(node).backdropFilter),'none');
      await quality.selectOption('high');
      await screenshot('28-settings-effects');
      await quality.selectOption('balanced');
      await navigate('Сегодня');
      console.log(JSON.stringify({sizes,scaleResults,idle,active}));
    }
    console.log(JSON.stringify({viewport,balance,operations:5}));
  }else if(mode==='modes-reopen'||mode==='premium-reopen'){
    await page.getByRole('heading',{name:'Финансовый центр'}).waitFor();
    if((await command('bootstrap')).cloudAvailable){
      const prompt=page.getByRole('dialog').filter({hasText:'Подключить облако NEXORA?'});
      await prompt.getByRole('button',{name:'Позже',exact:true}).click();
      await prompt.waitFor({state:'hidden'});
      assert.equal((await command('bootstrap')).cloudPromptDismissed,true);
    }
    assert.equal(await page.getByRole('button',{name:'Расширенный',exact:true}).getAttribute('aria-pressed'),'true');
    await page.getByRole('button',{name:'Простой',exact:true}).click();
    await page.getByRole('heading',{name:'BMW M5 F90'}).waitFor();
  }else if(mode==='fresh'){
    await page.getByRole('heading',{name:'Добро пожаловать',exact:true}).waitFor();
    assert.equal(await page.getByLabel('Игровой сервер').locator('option:not([disabled])').count(),19);
    assert.equal(await page.locator('input[type=url]').count(),0);
    assert.equal(await page.getByText(/очередь|SQLite|конфликт/i).count(),0);
    await page.getByRole('button',{name:'Уже есть профиль? Восстановить'}).click();
    await page.getByLabel('Код восстановления').waitFor();
    await screenshot('02-recover-profile');
    await page.getByRole('button',{name:'К первому запуску'}).click();
    await page.getByRole('button',{name:'Продолжить без Google',exact:true}).click();
    await page.getByLabel('Игровой сервер').selectOption('Phoenix');
    await page.getByLabel('Игровой никнейм').fill('Shikami QA');
    await page.getByLabel('Игровой статик').fill('12345');
    await screenshot('01-onboarding');
    await page.getByRole('button',{name:'Продолжить',exact:true}).click();
    await page.getByRole('button',{name:'Подтвердить статик',exact:true}).click();
    await page.getByRole('button',{name:'Пропустить обучение',exact:true}).click();
    await page.getByRole('heading',{name:'Привет, Shikami QA!',exact:true}).waitFor();
    await page.getByRole('button',{ name:'Записать доход',exact:true}).first().click();
    await form('Новый доход','Записать',{'Сумма, $':'250000'});
    await page.getByText('$250 000',{exact:true}).first().waitFor();
    await page.getByRole('button',{ name:'Записать расход',exact:true}).first().click();
    await form('Быстрый расход','Записать',{'Сумма, $':'6500','Категория':'Заправка'});
    await page.getByText('$243 500',{exact:true}).waitFor();
    await screenshot('03-today');
    await navigate('Склад');
    await page.getByRole('button',{name:'Записать покупку',exact:true}).click();
    await page.getByLabel('Добавить фото товара').setInputFiles({
      name:'nexora-test.png', mimeType:'image/png', buffer:Buffer.from(await testImage(),'base64')
    });
    await form('Новая покупка','Записать покупку',{'Название товара':'Диски','Цена покупки за штуку, $':'1000','Количество':'3'});
    await page.getByRole('heading',{name:'Диски',exact:true}).waitFor();
    await page.getByRole('button',{name:'Фото · Диски'}).click();
    const photo=page.getByRole('dialog').filter({hasText:'Фото · Диски'});
    await photo.getByRole('img',{name:'Диски'}).waitFor();
    const transfer=await page.evaluateHandle(async()=>{
      const canvas=document.createElement('canvas');canvas.width=128;canvas.height=96;
      const drawing=canvas.getContext('2d');drawing.fillStyle='#b8a4e8';drawing.fillRect(0,0,128,96);
      const blob=await new Promise(resolve=>canvas.toBlob(resolve,'image/png'));
      const input=new DataTransfer();input.items.add(new File([blob],'qa-photo.png',{type:'image/png'}));
      return input;
    });
    await photo.locator('.photo-drop').dispatchEvent('drop',{dataTransfer:transfer});
    await photo.getByRole('img',{name:'Диски'}).waitFor();
    await photo.getByRole('button',{name:'Закрыть',exact:true}).click();
    await photo.waitFor({state:'hidden'});

    await new Promise(r=>setTimeout(r,1100));
    await page.getByRole('button',{name:'Учесть продажу',exact:true}).click();
    const sale=page.getByRole('dialog').filter({hasText:'Новая продажа'});
    await sale.getByLabel('Цена продажи за штуку, $').fill('1800');
    await sale.getByRole('button',{name:'Проверить расчёт'}).click();
    await sale.getByText('Чистая прибыль').waitFor();
    await screenshot('04-sale');
    await sale.getByRole('button',{name:'Записать продажу'}).click();
    await sale.waitFor({state:'hidden'});
    await page.getByText('2 шт. · $2 000').waitFor();
    await screenshot('05-stock');
    await navigate('История');
    await page.getByText(/Диски.*шт/).first().waitFor();
    assert.equal(await page.getByText(/commission_bps/).count(),0);
    await screenshot('06-history');
    await navigate('Виджеты');
    const checkbox=page.getByRole('switch').first();
    const popup=context.waitForEvent('page');
    await checkbox.check();
    const balanceWidget=await popup;
    await balanceWidget.getByText('Баланс',{exact:true}).waitFor();
    await balanceWidget.screenshot({path:resolve(output,'21-widget-balance.png'),animations:'disabled'});
    await balanceWidget.getByRole('button',{name:'Закрыть окно'}).click();
    await navigate('Ещё');
    const quickWindow=context.waitForEvent('page');
    await page.getByRole('button',{name:/Быстрое меню поверх игры/}).click();
    const quick=await quickWindow;
    await quick.getByRole('button',{name:'Доход',exact:true}).waitFor();
    await quick.screenshot({path:resolve(output,'22-quick-menu.png'),animations:'disabled'});
    await quick.getByRole('button',{name:'Расход',exact:true}).click();
    await quick.getByRole('heading',{name:'Быстрый расход'}).waitFor();
    const closed=quick.waitForEvent('close');
    await quick.getByRole('button',{name:'Закрыть окно'}).click();
    await closed;
    await navigate('Баланс');
    await page.getByRole('button',{name:'Сверить баланс',exact:true}).first().click();
    const totalReconcile=page.getByRole('dialog').filter({hasText:'Сверить баланс'});
    await totalReconcile.getByLabel('Фактический баланс, $').waitFor();
    assert.equal(await totalReconcile.locator('#form-account,#form-target').count(),0);
    assert.equal(await totalReconcile.getByRole('button',{name:'Сверить несколько счетов'}).count(),0);
    await screenshot('23-reconcile');
    await page.getByRole('dialog').getByRole('button',{name:'Отмена'}).click();
    await navigate('Цели');
    await page.getByRole('button',{name:'Новая цель'}).click();
    await form('Новая цель','Сохранить',{'Название':'Автомобиль','Стоимость, $':'500000'});
    await page.getByRole('heading',{name:'Автомобиль'}).waitFor();
    for(const [name,file] of [['Перекуп','07-trade'],['Цели','08-goals'],['Фарм','09-farm'],['Баланс','10-accounts'],['Доходы','11-income'],['Расходы','12-expense'],['Аренда','13-rentals'],['Аналитика','14-analytics'],['Игроки','15-players'],['Рейтинги','16-rankings'],['Достижения','17-achievements'],['Виджеты','18-widgets'],['Настройки','19-settings']]){
      await navigate(name);
      await screenshot(file);
    }
    await page.getByText('Расширенные технические настройки').click();
    await page.getByLabel('Адрес облачного API').waitFor();
  }else{
    await page.getByRole('heading',{name:'Финансовый центр'}).waitFor();
    await page.getByText('Phoenix · Upgrade QA',{exact:true}).waitFor();
    await page.getByText('$500',{exact:true}).first().waitFor();
    await screenshot('20-upgrade');
  }
  assert.deepEqual(errors,[]);
  console.log(JSON.stringify({mode,success:true,url:page.url(),pageErrors:errors}));
}finally{
  await browser.close();
}
