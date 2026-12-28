// Focused stable equivalents of tauri_native_test.mjs fresh/upgrade/offline,
// rc11-farm-and-rules and offline-rules. Real WebView2 and Rust commands only;
// no fake Tauri bridge, game actions, provider account or internet request.
import {createRequire} from 'node:module';
import {randomUUID} from 'node:crypto';
import {writeFile} from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import assert from 'node:assert/strict';
const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const [, ,port,mode]=process.argv;
assert.match(port,/^[1-9]\d{0,4}$/);
assert.ok(Number(port)<=65535);
const modes=['fresh','upgrade','offline','farm-rules','resources-admin','resources-reopen'];
assert.ok(modes.includes(mode));
// The local CDP fixture is reachable only after the Python wrapper's protected
// hosted binding and disposable fixture checks. Reject accidental direct runs.
function assertHostedFixture(kind,version,container){
 const env=process.env;
 assert.equal(process.platform,'win32');
 for(const [key,value] of Object.entries({
  GITHUB_REPOSITORY:'Sh1kami/NEXORA',GITHUB_REPOSITORY_ID:'1493284579',
  GITHUB_REF:'refs/heads/main',GITHUB_ACTIONS:'true',RUNNER_ENVIRONMENT:'github-hosted',
  GITHUB_WORKFLOW_REF:'Sh1kami/NEXORA/.github/workflows/rc5-protected-native-test.yml@refs/heads/main',
  GITHUB_EVENT_NAME:'workflow_dispatch',GITHUB_RUN_ATTEMPT:'1',
 }))assert.equal(env[key],value);
 assert.match(env.GITHUB_SHA??'',/^[0-9a-f]{40}$/);
 assert.equal(env.GITHUB_SHA,env.GITHUB_WORKFLOW_SHA);
 assert.equal(env.GITHUB_SHA,env.RC5_APPROVED_CONTROLLER_SHA);
 assert.equal(env.RC5_NATIVE_FIXTURE_KIND,kind);
 assert.equal(env.RC5_NATIVE_FIXTURE_VERSION,version);
 const fixture=env.RC5_NATIVE_FIXTURE_ROOT;
 assert.ok(path.isAbsolute(fixture??'')&&path.isAbsolute(container??''));
 const below=(root,item)=>{const rel=path.relative(root,item);return rel!==''&&!path.isAbsolute(rel)&&rel!=='..'&&!rel.startsWith('..'+path.sep);};
 assert.ok(below(container,fixture),'Synthetic fixture must be below the disposable CI container');
 for(const key of ['LOCALAPPDATA','APPDATA','USERPROFILE','TEMP','TMP']){
  assert.ok(path.isAbsolute(env[key]??'')&&below(fixture,env[key]),'Non-isolated synthetic fixture path');
 }
 for(const key of ['HTTP_PROXY','HTTPS_PROXY','ALL_PROXY'])assert.equal(env[key],'http://127.0.0.1:1');
 assert.equal(env.NO_PROXY,'localhost,127.0.0.1');
 for(const key of ['NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_UPDATE_SIGNING_KEY','GH_TOKEN','GITHUB_TOKEN','QA_ARTIFACT_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN'])assert.ok(!env[key],'Unexpected credential in synthetic fixture');
}
const fixtureContainer=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..','target');
assertHostedFixture('stable-native-user','1.0.0-rc.5',fixtureContainer);
const browser=await chromium.connectOverCDP('http://127.0.0.1:'+port,{timeout:15000});
const context=browser.contexts()[0];
let page;
const deadline=Date.now()+20000;
while(Date.now()<deadline&&!page){
  page=context.pages().find(candidate=>!candidate.isClosed()&&candidate.url().startsWith('http://tauri.localhost/'));
  if(!page)await new Promise(resolve=>setTimeout(resolve,150));
}
assert.ok(page,'Expected actual NEXORA WebView2 window');
page.setDefaultTimeout(15000);
const errors=[];
page.on('pageerror',error=>errors.push(error.message));
const command=(name,args={})=>page.evaluate(([command,args])=>window.__TAURI_INTERNALS__.invoke(command,args),[name,args]);
const action=(name,data={})=>command('action',{name,data});
const cloud=(name,data={})=>command('cloud',{name,data});
const farm=(name,data={})=>command('farm_capture',{name,data});
const checks={};
const wait=async predicate=>{
  for(let i=0;i<60;i++){if(await predicate())return;await page.waitForTimeout(150);}
  throw Error('Stable UI/native state did not converge');
};
const form=async(title,submit,fields)=>{
  const dialog=page.getByRole('dialog').filter({hasText:title});
  await dialog.waitFor();
  assert.equal(await dialog.locator('#form-account,#form-target,#form-debit,#form-credit').count(),0,'Ordinary financial forms use one combined balance');
  for(const [label,value] of Object.entries(fields))await dialog.getByLabel(label,{exact:true}).fill(value);
  await dialog.getByRole('button',{name:submit,exact:true}).click();
  await dialog.waitFor({state:'hidden'});
};
async function navigate(name){
  const nav=page.getByRole('navigation',{name:'Разделы NEXORA'});
  const direct=nav.getByRole('button',{name,exact:true});
  if(await direct.count())await direct.click();
  else{
    await nav.getByRole('button',{name:'Ещё',exact:true}).click();
    await page.getByRole('main').getByRole('button',{name,exact:true}).click();
  }
  await page.getByRole('main',{name,exact:true}).waitFor();
}
async function onboard(nickname,recoveryView=false){
  await page.getByRole('heading',{name:'Добро пожаловать',exact:true}).waitFor();
  // Current first-run chooser must not prematurely claim a server/account.
  if(recoveryView){
    assert.equal(await page.locator('input[type=url]').count(),0);
    await page.waitForFunction(()=>document.documentElement.dataset.mainStage==='startup');
    const startup=await page.evaluate(()=>{
      const context=document.createElement('canvas').getContext('2d');
      const alpha=selector=>{
        context.clearRect(0,0,1,1);
        context.fillStyle=getComputedStyle(document.querySelector(selector)).backgroundColor;
        context.fillRect(0,0,1,1);
        return context.getImageData(0,0,1,1).data[3]/255;
      };
      const title=document.querySelector('.titlebar').getBoundingClientRect();
      const controls=[...document.querySelectorAll('.window-controls button')].map(b=>b.getBoundingClientRect());
      return {alpha:alpha('#app'),chrome:alpha('.titlebar'),controls:controls.length===3&&controls.every(r=>r.width>=30&&r.height>=30&&r.left>=0&&r.right<=innerWidth&&r.top>=title.top&&r.bottom<=title.bottom),rim:getComputedStyle(document.querySelector('.main-glass-frame')).borderTopWidth};
    });
    assert.ok(startup.alpha>=.84&&startup.chrome===0&&startup.controls&&startup.rim==='0px',JSON.stringify(startup));
    checks.startupReadable=true;
    await page.getByRole('button',{name:'Уже есть профиль? Восстановить'}).click();
    await page.getByLabel('Код восстановления').waitFor();
    await page.getByRole('button',{name:'К первому запуску'}).click();
    checks.recoveryView=true;
  }
  await page.getByRole('button',{name:'Продолжить без Google',exact:true}).click();
  const servers=page.getByLabel('Игровой сервер');
  await servers.waitFor();
  assert.equal(await servers.locator('option:not([disabled])').count(),19);
  await servers.selectOption('Phoenix');
  await page.getByLabel('Игровой никнейм').fill(nickname);
  await page.getByLabel('Игровой статик').fill('0012345');
  await page.getByRole('button',{name:'Продолжить',exact:true}).click();
  await page.getByRole('heading',{name:'Перепроверьте статик'}).waitFor();
  await page.getByText('#12345',{exact:true}).waitFor();
  await page.getByRole('button',{name:'Подтвердить статик',exact:true}).click();
  await page.getByRole('button',{name:'Пропустить обучение',exact:true}).click();
  await page.getByRole('heading',{name:'Привет, '+nickname+'!',exact:true}).waitFor();
  const workspace=await command('workspace');
  assert.equal(workspace.nickname,nickname);
  assert.equal(workspace.server,'Phoenix');
  assert.equal(workspace.staticIdentity.id,'12345');
  assert.equal(workspace.staticIdentity.state,'pending');
  assert.equal(workspace.cloudActive,false);
  checks.localOnboarding=true;checks.pendingStatic=true;
}
async function offlineGuard(){
  const w=await command('workspace');
  assert.equal(w.game,false);
  const status=await cloud('status');
  assert.equal(status.connected,false);
  assert.equal(status.staged,false);
  assert.equal(status.enabled,false);
  checks.noGame=true;checks.offline=true;
}
async function income(amount){
  await page.getByRole('button',{name:'Записать доход',exact:true}).first().click();
  await form('Новый доход','Записать',{'Сумма, $':String(amount)});
}
async function assertNativeNavigationPolicy(selector){
  await page.locator(selector).waitFor();
  await page.waitForFunction(selector=>{
    const nav=document.querySelector(selector);
    return nav&&!nav.matches('.lg-host')&&!nav.querySelector('.lg-host,.lg-pane,.lg-view')&&getComputedStyle(nav).backdropFilter==='none';
  },selector);
}
async function nativeNavigationAlpha(selector){
  await assertNativeNavigationPolicy(selector);
  const geometry=await page.evaluate(selector=>{
    const surface=document.querySelector(selector),r=surface.getBoundingClientRect();
    const style=getComputedStyle(surface);
    if(document.documentElement.style.getPropertyValue('--window-alpha')!=='0.65'||style.backgroundImage==='none')throw Error('Navigation tint/alpha configuration missing');
    let x=r.left+r.width/2,y=r.top+8;
    if(selector==='.bottom-nav'){
      const buttons=[...surface.querySelectorAll('button')];
      if(buttons.length!==5)throw Error('Expected five native navigation buttons');
      const a=buttons[1].getBoundingClientRect(),b=buttons[2].getBoundingClientRect();
      if(b.left-a.right<4)throw Error('No safe bare navigation gap for raster sample');
      x=(a.right+b.left)/2;y=r.top+r.height/2;
    }
    const points=[[-1,-1],[0,-1],[1,-1],[-1,0],[0,0],[1,0],[-1,1],[0,1],[1,1]].map(([dx,dy])=>({x:x+dx,y:y+dy}));
    if(points.some(p=>p.x<r.left+3||p.x>r.right-3||p.y<r.top+3||p.y>r.bottom-3||document.elementFromPoint(p.x,p.y)!==surface))throw Error('Navigation raster sample intersects text, descendant, edge or overlay');
    return {points,dpr:devicePixelRatio,width:innerWidth,height:innerHeight};
  },selector);
  // Real packaged WebView2 screenshot, not computed CSS alpha. No external images.
  const png=await page.screenshot({omitBackground:true,animations:'disabled'});
  const sampled=await page.evaluate(async({points,dpr,width,height,bytes})=>{
    const image=new Image();image.src='data:image/png;base64,'+bytes;await image.decode();
    if(Math.abs(image.width-width*dpr)>2||Math.abs(image.height-height*dpr)>2)throw Error('Unexpected native WebView raster scale');
    const canvas=document.createElement('canvas');canvas.width=image.width;canvas.height=image.height;
    const ctx=canvas.getContext('2d');ctx.drawImage(image,0,0);
    return points.map(p=>ctx.getImageData(Math.round(p.x*dpr),Math.round(p.y*dpr),1,1).data[3]);
  },{...geometry,bytes:png.toString('base64')});
  assert.equal(sampled.length,9);
  assert.ok(sampled.every(a=>a>=160&&a<224),`${selector} actual WebView navigation alpha: ${JSON.stringify(sampled)}`);
  return {selector,alpha:sampled,dpr:geometry.dpr,opticalHost:false,backdropFilter:'none'};
}
const testImage=fill=>page.evaluate(fill=>{
  const canvas=document.createElement('canvas');canvas.width=48;canvas.height=32;
  const drawing=canvas.getContext('2d');drawing.fillStyle=fill;drawing.fillRect(0,0,48,32);
  return canvas.toDataURL('image/png').split(',')[1];
},fill);
try{
  const choice=page.locator('#startup-language');
  if(mode==='fresh'){
    await choice.waitFor();
    const first=await command('bootstrap');
    assert.equal(first.locale,null);assert.equal(first.server,null);
    // The real application can receive a visibility refresh on this screen.
    // It must not surface a server validation error while choosing language.
    await page.evaluate(()=>document.dispatchEvent(new Event('visibilitychange')));
    await page.waitForTimeout(400);
    assert.equal(await page.getByRole('alert').count(),0);
    await choice.selectOption('ru');
    await page.getByRole('button',{name:'Продолжить',exact:true}).click();
    await page.getByRole('heading',{name:'Добро пожаловать',exact:true}).waitFor();
    const next=await command('bootstrap');
    assert.equal(next.locale,'ru');assert.equal(next.server,null);
    await page.evaluate(()=>document.dispatchEvent(new Event('visibilitychange')));
    await page.waitForTimeout(400);
    assert.equal(await page.getByRole('alert').count(),0);
    checks.languageBeforeServer=true;
  }else{
    await choice.or(page.locator('.shell')).or(page.locator('.welcome-shell')).first().waitFor();
    if(await choice.count()){
      await choice.selectOption('ru');
      await page.getByRole('button',{name:'Продолжить',exact:true}).click();
    }
  }
  // Native Rust app_details returns embedded Cargo metadata, not browser mock
  // or the numeric PE version shared by RCs. Check on every real native case.
  const appDetails=await command('app_details');
  assert.equal(appDetails.version,'1.0.0-rc.5');
  assert.equal(appDetails.revision,'6699a99e25f2');
  assert.equal(appDetails.architecture,'x86_64');
  if(mode==='fresh'){
    await onboard('NEXORA_QA_Stable_Fresh',true);
    await income(250000);
    await wait(async()=>BigInt((await command('workspace')).capital)===250000n);
    const funded=await command('workspace');
    const bank=funded.accounts.find(a=>a.name==='Банк');
    const cash=funded.accounts.find(a=>a.name==='Наличные');
    assert.equal(BigInt(bank.balance),250000n);assert.equal(BigInt(cash.balance),0n);
    // Legacy routing remains supported only as a compatibility fixture. Move
    // funds to the other wallet so the ordinary combined expense must work
    // even though its internal posting wallet has only $1,000.
    await action('entry',{type:'transfer',account:bank.id,target:cash.id,amount:249000,requestId:randomUUID()});
    await wait(async()=>BigInt((await command('workspace')).accounts.find(a=>a.id===cash.id).balance)===249000n);
    await page.getByRole('button',{name:'Записать расход',exact:true}).first().click();
    await form('Быстрый расход','Записать',{'Сумма, $':'6500','Категория':'Заправка'});
    await wait(async()=>BigInt((await command('workspace')).capital)===243500n);
    const combined=await command('workspace');
    assert.equal(BigInt(combined.available),243500n);
    assert.equal(BigInt(combined.accounts.find(a=>a.id===bank.id).balance),-5500n);
    assert.equal(BigInt(combined.accounts.find(a=>a.id===cash.id).balance),249000n);
    await navigate('Баланс');
    const balancePage=page.getByRole('main',{name:'Баланс',exact:true});
    for(const caption of ['Добавить счёт','Записать перевод между счетами','Добавить вклад'])
      assert.equal(await balancePage.getByRole('button',{name:caption,exact:true}).count(),0);
    assert.equal(await balancePage.getByText('Исторические счета',{exact:true}).count(),0);
    await balancePage.getByRole('button',{name:'Сверить баланс',exact:true}).click();
    await form('Сверить баланс','Подтвердить',{'Фактический баланс, $':'243500'});
    await wait(async()=>Boolean((await command('workspace')).lastReconciliation));
    assert.equal(BigInt((await command('workspace')).available),243500n);
    await page.getByRole('button',{name:'Расширенный',exact:true}).click();
    await navigate('Сегодня');
    const metrics=page.locator('.finance-metrics');
    await metrics.waitFor();
    assert.equal(await metrics.locator('dt').count(),4);
    assert.equal(await metrics.locator('dt').first().innerText(),'Общий баланс');
    assert.equal(await metrics.locator('dd').first().innerText(),'$243 500');
    await navigate('Баланс');
    await balancePage.getByText('Исторические счета',{exact:true}).click();
    await balancePage.getByText('Наличные',{exact:true}).waitFor();
    for(const caption of ['Добавить счёт','Изменить счёт','Записать перевод между счетами','Добавить вклад','Переместить в архив'])
      assert.equal(await balancePage.getByRole('button',{name:caption,exact:true}).count(),0);
    await page.getByRole('button',{name:'Простой',exact:true}).click();
    await wait(async()=>!(await command('workspace')).advanced);
    await page.locator('.bottom-nav').waitFor();
    await navigate('Сегодня');
    checks.financeForms=true;
    if(!(await command('workspace')).advanced)await navigate('Ещё');
    assert.equal(await page.getByRole('button',{name:'Поддержка проекта',exact:true}).count(),0);
    checks.noDonationNavigation=true;
    // Exercise actual packaged WebView2 + the Win32 custom window. The
    // Python hosted harness independently verifies the restored HWND shape.
    await assertNativeNavigationPolicy('.bottom-nav');
    await navigate('Сегодня');
    await page.locator('.nexora-workspace .glass-home .simple-balance.lg-host .lg-view').waitFor({state:'visible'});
    const waitRadii=radius=>page.waitForFunction(expected=>{
      const nodes=['#app','.main-glass-frame'];
      return nodes.every(selector=>{
        const node=document.querySelector(selector);
        return node&&getComputedStyle(node).borderTopLeftRadius===expected;
      });
    },radius);
    await waitRadii('26px');
    assert.deepEqual(await page.evaluate(()=>[
      getComputedStyle(document.documentElement).backgroundColor,
      getComputedStyle(document.body).backgroundColor,
      document.documentElement.style.getPropertyValue('--window-alpha')
    ]),['rgba(0, 0, 0, 0)','rgba(0, 0, 0, 0)','0.85']);
    assert.equal(await page.locator('.main-glass-frame .lg-view,.main-glass-frame.lg-host').count(),0,'No second tinted viewport-wide optical plane');
    const maximize=page.getByRole('button',{name:'Развернуть',exact:true});
    await maximize.click();
    await page.waitForFunction(()=>document.documentElement.dataset.windowMaximized==='1');
    await waitRadii('0px');
    await maximize.click();
    await page.waitForFunction(()=>document.documentElement.dataset.windowMaximized==='0');
    await waitRadii('26px');
    checks.mainWindowGeometry=true;
    checks.mainWindowControls=true;
    await navigate('Настройки');
    const opacity=page.getByLabel('Прозрачность фона окна');
    const blur=page.getByRole('switch',{name:'Размытие рабочего стола и окон Windows'});
    const strength=page.getByLabel('Сила размытия за окном');
    assert.equal(await opacity.isVisible(),true);
    assert.equal(await opacity.inputValue(),'15');
    assert.equal(await blur.isChecked(),true);
    assert.equal(await strength.isDisabled(),false);
    assert.equal(await strength.inputValue(),'15');
    assert.equal(await page.locator('details.appearance-advanced').evaluate(el=>el.open),false);
    const preference=async(key,value)=>wait(async()=>(await command('preferences'))[key]===value);
    const alpha=value=>page.waitForFunction(expected=>
      document.documentElement.style.getPropertyValue('--window-alpha')===expected, value);
    // The hosted runner may disable native Windows transparency effects.
    // Never change its OS settings or require a specific compositor theme:
    // check the real window region + client alpha and explicit preferences.
    await opacity.fill('35');await preference('ui_window_opacity','65');await alpha('0.65');
    await blur.uncheck();await preference('ui_glass_system_blur','0');
    await blur.check();await preference('ui_glass_system_blur','1');
    await strength.fill('63');await preference('ui_backdrop_strength','63');
    await blur.uncheck();await preference('ui_glass_system_blur','0');
    assert.equal(await strength.isDisabled(),true);
    await opacity.fill('0');await preference('ui_window_opacity','100');await alpha('1');
    await opacity.fill('35');await preference('ui_window_opacity','65');await alpha('0.65');
    assert.equal(await page.evaluate(()=>document.documentElement.dataset.fx),'off');
    checks.desktopTransparencySettings=true;
    // Fresh document, real SQLite/IPC, not a mocked preference/localStorage.
    await page.reload();
    await page.locator('.shell').waitFor();
    await alpha('0.65');
    await navigate('Настройки');
    await wait(async()=>await opacity.inputValue()==='35'&&!(await blur.isChecked())&&await strength.inputValue()==='63');
    assert.equal(await strength.isDisabled(),true);
    await waitRadii('26px');
    assert.equal(await page.evaluate(()=>document.documentElement.dataset.fx),'off');
    // At the already verified persisted 0.65 alpha, both real navigation
    // surfaces must transmit the backdrop. Sample only bare inner pixels.
    const bottom=await nativeNavigationAlpha('.bottom-nav');
    await page.getByRole('button',{name:'Расширенный',exact:true}).click();
    await wait(async()=>(await command('workspace')).advanced);
    const sidebar=await nativeNavigationAlpha('.sidebar');
    await page.getByRole('button',{name:'Простой',exact:true}).click();
    await wait(async()=>!(await command('workspace')).advanced);
    await navigate('Настройки');
    // Preserve only bounded numeric evidence, not raw screenshots or user data.
    assert.equal(process.env.GITHUB_REF,'refs/heads/main');
    assert.equal(process.env.GITHUB_WORKFLOW_REF,'Sh1kami/NEXORA/.github/workflows/rc5-protected-native-test.yml@refs/heads/main');
    assert.equal(process.env.GITHUB_EVENT_NAME,'workflow_dispatch');
    assert.ok(path.isAbsolute(process.env.RC5_NATIVE_EVIDENCE_DIR));
    assert.match(process.env.GITHUB_SHA,/^[0-9a-f]{40}$/);
    await writeFile(path.join(process.env.RC5_NATIVE_EVIDENCE_DIR,'native-navigation-alpha.json'),JSON.stringify({sourceSha:'6699a99e25f2aacb98e293d3efe3298ba28c7ed4',sourceTree:'72fe591ac4178f3b4308270cb3d1be96ab87e1d1',controllerSha:process.env.GITHUB_SHA,appVersion:appDetails.version,buildRevision:appDetails.revision,windowAlpha:0.65,bottom,sidebar})+'\n',{encoding:'utf8',flag:'wx'});
    // Persisted theme/alpha/blur must survive an upgrade. Test authored chrome
    // and the actual native WebView2 widget at non-default 1.3 zoom, without a
    // real game/account or changing native desktop preferences.
    assert.equal(await page.locator('.title-drag .nexora-brand-mark').count(),1);
    assert.deepEqual(await page.locator('.titlebar').evaluate(el=>[getComputedStyle(el).backgroundColor,getComputedStyle(el,'::after').content]),['rgba(0, 0, 0, 0)','none']);
    await navigate('Виджеты');
    const widgetEvent=context.waitForEvent('page');
    const widgetEnabled=page.getByRole('switch').first();
    await widgetEnabled.check();
    const widgetPage=await widgetEvent;
    const pane=widgetPage.locator('.widget-overlay');await pane.waitFor();
    await page.getByLabel('Размер виджета').selectOption('1.3');
    await widgetPage.waitForFunction(()=>Math.abs(new DOMMatrixReadOnly(getComputedStyle(document.querySelector('.widget-overlay')).transform).a-1.3)<.001);
    await page.getByRole('checkbox',{name:'Фон виджета'}).uncheck();
    await page.getByRole('checkbox',{name:'Обводка без фона'}).check();
    await widgetPage.locator('.widget-outline-only').waitFor();
    const ring=await pane.evaluate(el=>{
      const css=getComputedStyle(el),before=getComputedStyle(el,'::before'),scale=new DOMMatrixReadOnly(css.transform).a;
      return {radius:parseFloat(css.borderTopLeftRadius)*scale,root:parseFloat(getComputedStyle(document.querySelector('#app')).borderTopLeftRadius),inner:(parseFloat(before.borderTopLeftRadius)+parseFloat(css.borderTopWidth))*scale,ring:before.content,shadow:before.boxShadow,background:css.backgroundColor};
    });
    assert.ok(Math.abs(ring.radius-22)<.05&&Math.abs(ring.root-22)<.05&&Math.abs(ring.inner-22)<.05&&ring.ring!=='none'&&ring.shadow!=='none'&&ring.background==='rgba(0, 0, 0, 0)',JSON.stringify(ring));
    await widgetEnabled.uncheck();
    await wait(async()=>widgetPage.isClosed());
    checks.appearancePersisted=true;
  }else if(mode==='upgrade'){
    await page.locator('.shell').waitFor();
    const w=await command('workspace');
    assert.equal(w.nickname,'Upgrade QA');assert.equal(w.server,'Phoenix');
    assert.equal(BigInt(w.capital),500n);assert.equal(BigInt(w.available),500n);assert.equal(w.advanced,true);
    await navigate('Баланс');
    const legacyBalance=page.getByRole('main',{name:'Баланс',exact:true});
    await legacyBalance.getByText('$500',{exact:true}).first().waitFor();
    await legacyBalance.getByText('Исторические счета',{exact:true}).click();
    await legacyBalance.getByText('Банк',{exact:true}).waitFor();
    assert.equal(await legacyBalance.getByRole('button',{name:'Добавить счёт',exact:true}).count(),0);
    assert.equal(w.staticIdentity.id,null);assert.equal(w.staticIdentity.state,'unconfirmed');
    // Actual native profile refreshes must not remount the static input or
    // write an immutable identity. Only the explicit second-step button may
    // commit; in this migration scenario we cancel deliberately.
    await page.locator('.window-profile').click();
    const identity=page.getByTestId('static-identity-editor');
    const input=identity.getByRole('textbox',{name:'Игровой статик'});
    await input.waitFor();await input.fill('00012345');await input.press('End');
    const inputNode=await input.elementHandle();
    for(let i=0;i<5;i++)await action('profile_summary');
    await input.pressSequentially('6');await page.waitForTimeout(350);
    assert.equal(await input.inputValue(),'000123456');
    assert.equal(await inputNode.evaluate(el=>el.isConnected&&el===document.activeElement),true);
    assert.equal((await command('workspace')).staticIdentity.state,'unconfirmed');
    await input.press('Enter');
    const review=identity.getByRole('region',{name:'Перепроверьте статик'});
    await review.waitFor();assert.match(await review.textContent(),/#123456/u);
    const reviewNode=await review.elementHandle();
    for(let i=0;i<5;i++)await action('profile_summary');
    await page.waitForTimeout(350);
    assert.equal(await reviewNode.evaluate(el=>el.isConnected),true);
    assert.equal((await command('workspace')).staticIdentity.id,null);
    await review.getByRole('button',{name:'Изменить введённый ID',exact:true}).click();
    await input.waitFor();assert.equal(await input.inputValue(),'000123456');
    const after=await command('workspace');
    assert.equal(after.staticIdentity.id,null);assert.equal(after.staticIdentity.state,'unconfirmed');
    checks.legacyProfile=true;checks.legacyBalance=true;checks.legacyStaticUnconfirmed=true;
  }else if(mode==='offline'){
    await onboard('NEXORA_QA_Stable_Offline');
    await income(500);
    await wait(async()=>BigInt((await command('workspace')).capital)===500n);
    const status=await cloud('status');
    assert.ok(status.status.pending>0);
    assert.equal(await cloud('sync'),null);
    await assert.rejects(cloud('enable')); // no Google token or user profile
    checks.offlineSyncQueue=true;
    const goal=await action('goal-add',{title:'QA локальная цель',amount:1500,enabled:true});
    const trade=await action('stock-buy',{title:'QA локальный товар',unified:true,amount:50,units:1});
    await action('rental-asset',{title:'QA локальное имущество',category:'Гараж',amount:500});
    const rental=(await command('workspace')).assets[0].asset.id;
    const first=await testImage('#a361ba'),replacement=await testImage('#3074ab');
    for(const [entity,id] of Object.entries({goal,trade,rental})){
      const media=(name,bytes)=>command('photo',{name,entity,id,bytes});
      assert.match(await media('put',first),/^data:image\/webp/);
      const old=await media('thumb');await media('put',replacement);
      assert.notEqual(await media('thumb'),old);assert.match(await media('full'),/^data:image\/webp/);
      await media('remove');assert.equal(await media('thumb'),null);
    }
    assert.ok((await cloud('status')).status.pending>=status.status.pending+3);
    checks.offlineMedia=true;checks.goalStockRental=true;
  }else if(mode==='farm-rules'){
    await onboard('NEXORA_QA_Stable_Farm');
    await action('preference',{key:'game_processes',value:'nexora-qa-never-game.exe'});
    const accounts=(await command('workspace')).accounts;
    const bank=accounts.find(a=>a.name==='Банк').id;
    const cash=accounts.find(a=>a.name==='Наличные').id;
    const settings={slots:[{account:bank,region:{x:0,y:0,width:40,height:20},track:true},{account:cash,region:{x:0,y:25,width:40,height:20},track:true}],interval:3,maxDelta:1000000,delivery:true,reportRegion:null};
    await farm('save',{...settings,job:'Дальнобойщик'});
    await assert.rejects(farm('save',{...settings,slots:[settings.slots[0],settings.slots[0]],job:'Дальнобойщик'}));
    await farm('save',{...settings,slots:[settings.slots[0]],job:'Таксист',interval:7});
    const truck=await farm('status',{job:'Дальнобойщик'}),taxi=await farm('status',{job:'Таксист'});
    assert.equal(truck.config.delivery,true);assert.equal(taxi.config.delivery,false);
    assert.deepEqual(truck.config.slots.map(s=>s.account),[bank,cash]);assert.equal(taxi.config.slots.length,1);
    assert.equal(taxi.config.interval,7);assert.equal(truck.config.interval,3);
    assert.equal(truck.capability.report,'truck');assert.equal(taxi.capability.mode,'balance_only');
    const manual=await farm('status',{job:'Рыбак'});
    assert.equal(manual.capability.mode,'manual');assert.equal(manual.ready,false);
    await assert.rejects(farm('preview',{job:'Рыбак'}));
    await assert.rejects(farm('save',{...settings,job:'Рыбак'}));
    const hunter=await farm('status',{job:'Охотник'});
    assert.equal(hunter.capability.report,'hunter');assert.equal(hunter.ready,false);
    await assert.rejects(farm('save',{...settings,job:'Охотник',reportRegion:{x:0,y:0,width:300,height:300}}));
    await farm('save',{...settings,slots:[],job:'Охотник',reportRegion:{x:0,y:0,width:300,height:300}});
    const hunterReport=await farm('status',{job:'Охотник'});
    assert.equal(hunterReport.config.delivery,false);assert.equal(hunterReport.ready,true);
    checks.perJobCalibration=true;checks.manualCaptureRejected=true;checks.hunterMethodsSeparate=true;
    const catalog=await command('legal',{name:'catalog',data:{}});
    assert.ok(catalog.titles.some(item=>item.server==='Phoenix'&&item.title==='Уголовный кодекс'));
    assert.ok(catalog.titles.some(item=>item.server==='Phoenix'&&item.title==='Дорожный кодекс'));
    assert.ok(catalog.titles.some(item=>item.server===''&&item.title==='Основные правила проекта'));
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
    await assert.rejects(command('assistant',{name:'ask',data:{provider:'cloud',consent:true,question:'Что такое НРП?'}}));
    checks.offlineRules=true;checks.exactArticleAndUncertainty=true;checks.cloudAiRejected=true;
  }else if(mode==='resources-admin'){
    await onboard('NEXORA_QA_Stable_Resources');
    await action('preference',{key:'game_processes',value:'nexora-qa-never-game.exe'});
    await navigate('Фарм');
    await page.getByRole('button',{name:'Начать сессию',exact:true}).click();
    const dialog=page.getByRole('dialog').filter({hasText:'Начать фарм'});
    await dialog.getByLabel('Работа',{exact:true}).selectOption('Рыбак');
    assert.equal(await dialog.locator('#form-account').count(),0);
    await dialog.getByLabel('Отобразить виджет фарма',{exact:true}).uncheck();
    await dialog.getByRole('button',{name:'Начать сессию',exact:true}).click();
    await dialog.waitFor({state:'hidden'});
    const work=await command('workspace'),session=work.farm.find(item=>item.title==='Рыбак'&&item.state==='Running')?.id;
    assert.ok(session);
    const resources=page.locator('.farm-resource-details').first();
    await resources.getByRole('button',{name:'Прибавить 1 · Рыба',exact:true}).click();
    const count=async()=>((await farm('resources',{session})).items.find(item=>item.name==='Рыба')?.count??0);
    await wait(async()=>(await count())===1);
    checks.resourceUiCount=true;
    const update={session,name:'Рыба',delta:2,requestId:randomUUID()};
    assert.equal((await farm('resource-adjust',update)).localOnly,true);
    await farm('resource-adjust',update);
    assert.equal(await count(),3);
    await assert.rejects(farm('resource-adjust',{...update,delta:5}));
    await assert.rejects(farm('resource-adjust',{session,name:'Рыба',delta:-4,requestId:randomUUID()}));
    checks.resourceReplayAndBounds=true;
    await action('farm-state',{id:session,state:2});
    const finished=await farm('resources',{session});
    assert.equal(finished.editable,false);assert.equal(await count(),3);
    await assert.rejects(farm('resource-adjust',{session,name:'Рыба',delta:1,requestId:randomUUID()}));
    const after=await command('workspace');
    assert.equal(after.capital,work.capital);
    assert.ok(after.farm.some(item=>item.id===session&&item.state==='Finished'));
    checks.finishedReadOnly=true;checks.noFinancialMutation=true;
    const denied={authorized:false,installed:false,launched:false};
    assert.deepEqual(await cloud('admin-panel-status'),denied);
    assert.deepEqual(await cloud('admin-panel-launch'),denied);
    await assert.rejects(cloud('admin-panel-launch',{owner:true,path:'fixture-only'}));
    checks.adminUnauthorized=true;
  }else if(mode==='resources-reopen'){
    const work=await command('workspace');
    assert.equal(work.nickname,'NEXORA_QA_Stable_Resources');
    const session=work.farm.find(item=>item.title==='Рыбак'&&item.state==='Finished')?.id;
    assert.ok(session);
    const stored=await farm('resources',{session});
    assert.equal(stored.editable,false);assert.equal(stored.localOnly,true);
    assert.equal(stored.items.find(item=>item.name==='Рыба')?.count,3);
    assert.ok((await farm('resources-index')).some(item=>item.session===session&&item.hasItems));
    assert.equal(BigInt(work.capital),0n);
    checks.resourceRestartPersistence=true;checks.noFinancialMutation=true;
  }
  await offlineGuard();
  assert.deepEqual(errors,[]);
  console.log(JSON.stringify({mode,success:true,checks}));
}finally{await browser.close();}
