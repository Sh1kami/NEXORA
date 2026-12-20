import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {writeFileSync} from 'node:fs';
const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const [, ,port,phase,report]=process.argv;
const browser=await chromium.connectOverCDP('http://127.0.0.1:'+port);
try{
  const page=browser.contexts()[0].pages().find(candidate=>candidate.url().startsWith('http://tauri.localhost/'));
  assert.ok(page,'Signed NEXORA WebView2 unavailable');
  const invoke=(name,args={})=>page.evaluate(([name,args])=>window.__TAURI_INTERNALS__.invoke(name,args),[name,args]);
  const action=(name,data)=>invoke('action',{name,data});
  const drive=name=>invoke('google_drive',{name});
  const assistant=(name,data={})=>invoke('assistant',{name,data});
  const cloud=(name,data={})=>invoke('cloud',{name,data});
  const state=await drive('status');if(phase!=='purge-local')assert.ok(state.connected);
  const result={phase};
  const guardedWorkspace=async()=>{const work=await invoke('workspace');assert.equal(work.nickname,'NEXORA_QA_RC10');assert.equal(work.server,'Phoenix');return work;};
  if(phase==='source'){
    const work=await guardedWorkspace();const bank=work.accounts[0];assert.ok(bank);
    result.initial=work.capital;result.amount=123450;
    result.entry=await action('entry',{type:'income',account:bank.id,amount:result.amount,date:new Date().toISOString().slice(0,10),category:'RC10 live QA',comment:'QA Google Drive'});
    result.goal=await action('goal-add',{title:'RC10 QA Drive goal',amount:500000,enabled:true});
    let sync;for(let attempt=0;attempt<8;attempt++){sync=await cloud('sync');if(sync?.pending===0)break;await page.waitForTimeout(500);}
    assert.equal(sync?.pending,0);result.sync=sync;
    result.recovery=await drive('backup-linked');assert.equal(result.recovery.copied,true);
    result.publish=await drive('publish-finances');assert.ok(result.publish.revision>0);
    result.final=(await guardedWorkspace()).capital;
    assert.equal(BigInt(result.final),BigInt(result.initial)+BigInt(result.amount));
    writeFileSync(report,JSON.stringify(result,null,2));
  }else if(phase==='ai'){
    await guardedWorkspace();let sync;for(let attempt=0;attempt<8;attempt++){sync=await cloud('sync');if(sync?.pending===0)break;await page.waitForTimeout(500);}
    assert.equal(sync?.pending,0);result.sync=sync;
    result.quotaBefore=await assistant('quota');
    await assistant('clear_history',{provider:'cloud'});
    result.questions=[];
    for(const question of ['Что такое НРП?','Как накопить деньги на автомобиль?','Может ли госник кафать меня, если я просто рубил деревья?']){
      const answer=await assistant('ask',{provider:'cloud',consent:true,question});
      result.questions.push({question,answer});writeFileSync(report,JSON.stringify(result,null,2));
    }
    result.quotaAfter=await assistant('quota');
    assert.ok(result.quotaAfter.remaining<result.quotaBefore.remaining);
  }else if(phase==='receiver'){
    result.before=(await guardedWorkspace()).capital;
    result.pull=await drive('pull-finances');assert.ok(result.pull.applied>0);
    const work=await guardedWorkspace();result.after=work.capital;
    assert.equal(BigInt(result.after)-BigInt(result.before),123450n);
    assert.ok(work.goals.some(goal=>goal.name==='RC10 QA Drive goal'));
    result.repeat=await drive('pull-finances');assert.equal(result.repeat.applied,0);
  }else if(phase==='restore'){
    result.restore=await drive('restore');const work=await guardedWorkspace();
    result.capital=work.capital;assert.ok(work.goals.some(goal=>goal.name==='RC10 QA Drive goal'));
  }else if(phase==='required'){
    await guardedWorkspace();result.sync=await cloud('sync');assert.equal(result.sync?.pending,0);
  }else if(phase==='delete'){
    await guardedWorkspace();
    try{await invoke('storage',{name:'delete-account',data:{confirmed:true}});}catch(cause){if(!page.isClosed()&&!String(cause).includes('Target page'))throw cause;}
    result.requested=true;
  }else if(phase==='verify-deleted'){
    await assert.rejects(drive('restore'),cause=>String(cause).includes('ещё не привязан облачный профиль NEXORA'));
    result.recoveryRejected=true;
  }else if(phase==='purge-local'){
    const boot=await invoke('bootstrap');assert.ok(!boot.nickname||boot.nickname==='NEXORA_QA_RC10');
    try{await invoke('storage',{name:'purge-local',data:{confirmed:true}});}catch(cause){if(!page.isClosed()&&!String(cause).includes('Target page'))throw cause;}
    result.localResetRequested=true;
  }else throw new Error('Unknown QA phase');
  writeFileSync(report,JSON.stringify(result,null,2));
  console.log(JSON.stringify({phase,success:true}));
}finally{await browser.close().catch(()=>{});}
