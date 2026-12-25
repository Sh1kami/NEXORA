// Real packaged WebView2 preferences on the isolated hosted fresh QA fixture.
// Called by native_main_visual.py; no fake IPC, personal data or network.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const [,,port,profile]=process.argv;
assert.match(port,/^[1-9]\d{0,4}$/);assert.ok(Number(port)<=65535);
const profiles={
  opaque:{opacity:'100',blur:'0',strength:'45',background:'solid'},
  clear:{opacity:'70',blur:'0',strength:'45',background:'solid'},
  blurred:{opacity:'70',blur:'1',strength:'45',background:'solid'},
  'perimeter-clear':{opacity:'85',blur:'0',strength:'15',background:'gradient'},
  'perimeter-blurred':{opacity:'85',blur:'1',strength:'15',background:'gradient'},
  restore:{opacity:'65',blur:'0',strength:'63',background:'gradient'},
};
assert.ok(Object.hasOwn(profiles,profile));
const values=profiles[profile];
const browser=await chromium.connectOverCDP('http://127.0.0.1:'+port,{timeout:15000});
try{
  const page=browser.contexts()[0].pages().find(p=>!p.isClosed()&&p.url().startsWith('http://tauri.localhost/'));
  assert.ok(page,'Expected real packaged WebView2');
  const shell=page.locator('.shell');
  await shell.waitFor({state:'attached'});
  // Previous perimeter probe deliberately left its QA-only hide style active.
  // Clear it before asserting the real application shell is visible again.
  await page.evaluate(()=>document.getElementById('nexora-hosted-perimeter-qa')?.remove());
  await shell.waitFor({state:'visible'});
  const command=(name,args={})=>page.evaluate(([name,args])=>window.__TAURI_INTERNALS__.invoke(name,args),[name,args]);
  for(const [key,value] of Object.entries({ui_window_opacity:values.opacity,ui_glass_system_blur:values.blur,
    ui_backdrop_strength:values.strength,ui_background:values.background})){
    await command('action',{name:'preference',data:{key,value}});
  }
  await page.waitForFunction(({opacity,background})=>
    document.documentElement.style.getPropertyValue('--window-alpha')===String(Number(opacity)/100)&&
    document.documentElement.dataset.background===background,values);
  assert.equal(await page.locator('.main-glass-frame .lg-view,.main-glass-frame.lg-host').count(),0);
  // Chrome must not add a second tint or fade on top of the shared canvas.
  assert.deepEqual(await page.locator('.titlebar').evaluate(node=>{
    const style=getComputedStyle(node),after=getComputedStyle(node,'::after');
    return [style.backgroundColor,style.backgroundImage,style.borderBottomWidth,after.content];
  }),['rgba(0, 0, 0, 0)','none','0px','none']);
  assert.equal(await page.evaluate(()=>document.documentElement.dataset.fx),'off');
  // Additional isolated raster proof of the real root/client/native chrome.
  // Do not replace or modify the root's background/clip or native compositor.
  // Only hide inner UI contents (not their geometry) for uniform edge sampling.
  // The regular native desktop captures above still contain the full real UI.
  await page.evaluate(perimeter=>{
    document.getElementById('nexora-hosted-perimeter-qa')?.remove();
    if(perimeter){
      const style=document.createElement('style');style.id='nexora-hosted-perimeter-qa';
      style.textContent='.nexora-workspace>.shell,.titlebar>*,.notification-stack{visibility:hidden!important}';
      document.head.append(style);
    }
  },profile.startsWith('perimeter-'));
  let nativeBlur='not-requested';
  const result=await command('native',{name:'backdrop-radius',data:{strength:values.blur==='1'?Number(values.strength):0}});
  assert.ok(result&&typeof result==='object','Missing actual native backdrop outcome');
  if(values.blur==='1'){
    if(result.state==='active')nativeBlur='active';
    else{
      assert.equal(result.state,'fallback');
      assert.ok(['server-policy','remote-session','compositor-disabled','policy-disabled','effects-unsupported','effects-slow'].includes(result.reason),'Unknown runtime error is not a supported fallback');
      nativeBlur=result.reason;
    }
  }else assert.equal(result.state,'clear');
  console.log(JSON.stringify({profile,nativeBlur}));
}finally{await browser.close();}
