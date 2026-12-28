// Hosted-runner disposable UI only. Never call delete-account or Google login.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
const { chromium }=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const [, , port, stage]=process.argv;
assert.match(port,/^[0-9]{4,5}$/);
assert.ok(Number(port)<=65535);
assert.ok(['preflight','confirm','fresh'].includes(stage));
const browser=await chromium.connectOverCDP('http://127.0.0.1:'+port,{timeout:20_000});
const context=browser.contexts()[0];
assert.ok(context,'Disposable browser context unavailable');
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
let page;
for(let attempt=0;attempt<100&&!page;attempt++){
  for(const candidate of context.pages()){
    if(candidate.isClosed()||!/^https?:\/\/tauri\.localhost\//.test(candidate.url()))continue;
    if(stage==='fresh'&&!(await candidate.locator('#startup-language').count().catch(()=>0)))continue;
    page=candidate;break;
  }
  if(!page)await delay(200);
}
assert.ok(page,'Expected disposable NEXORA WebView missing');
if(stage==='fresh'){
  await page.locator('#startup-language').waitFor({state:'visible',timeout:20_000});
  assert.equal(await page.locator('.shell').count(),0);
  assert.equal(await page.locator('.recovery-screen').count(),0);
}else{
  await page.locator('.sidebar').waitFor({state:'visible',timeout:20_000});
  const nav=page.getByRole('navigation',{name:'Разделы NEXORA'});
  await nav.getByRole('button',{name:'Настройки',exact:true}).click();
  const action=page.getByRole('button',{name:'Очистить данные на этом ПК',exact:true});
  await action.waitFor({state:'visible',timeout:20_000});
  if(stage==='preflight'){
    let rejected=false;
    try {
      await page.evaluate(()=>window.__TAURI_INTERNALS__.invoke('storage',{name:'purge-local',data:{confirmed:false}}));
    } catch(cause) {
      assert.match(String(cause),/Подтвердите удаление данных/);
      rejected=true;
    }
    assert.ok(rejected,'Native storage allowed unconfirmed purge');
  }
  await action.click();
  const dialog=page.locator('dialog[open]').filter({has:page.locator('#deletion-confirmation')});
  const entry=dialog.locator('#deletion-confirmation');
  const submit=dialog.getByRole('button',{name:'Удалить данные',exact:true});
  await dialog.waitFor({state:'visible'});
  assert.equal(await submit.isEnabled(),false);
  if(stage==='preflight'){
    await entry.fill('delete');
    assert.equal(await submit.isEnabled(),false);
    await dialog.getByRole('button',{name:'Отмена',exact:true}).click();
    await dialog.waitFor({state:'hidden'});
  }else{
    await entry.fill('DELETE');
    assert.equal(await submit.isEnabled(),true);
    try{
      await submit.click({timeout:10_000});
    }catch(cause){
      // Native host may disappear before Playwright acknowledges the click.
      // Python must still prove graceful old-process exit + automatic new PID + data assertions.
      if(!/Target page, context or browser has been closed/i.test(String(cause)))throw cause;
    }
  }
}
// Disconnect CDP client only; do not close the app's browser or launch replacement.
process.exit(0);
