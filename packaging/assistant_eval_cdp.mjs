import {createRequire} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const [, , port,output]=process.argv;
const browser=await chromium.connectOverCDP('http://127.0.0.1:'+port);
const page=browser.contexts()[0].pages().find(candidate=>candidate.url().includes('tauri.localhost'));
if(!page)throw new Error('NEXORA WebView2 unavailable');
const ask=(name,data)=>page.evaluate(([name,data])=>window.__TAURI_INTERNALS__.invoke('assistant',{name,data}),[name,data]);
const cases=JSON.parse(readFileSync(new URL('./assistant_eval_cases.json',import.meta.url),'utf8'));
const results=[];
try{
  for(const item of cases){
    if(!item.followup)await ask('clear_history',{provider:'local'});
    const start=performance.now();
    try{const result=await ask('ask',{provider:'local',model:'qwen2.5:1.5b',question:item.question});results.push({...item,result,elapsedMs:Math.round(performance.now()-start)});}
    catch(cause){results.push({...item,error:String(cause),elapsedMs:Math.round(performance.now()-start)});}
    writeFileSync(output,JSON.stringify(results,null,2));
  }
  const model='qwen2.5:1.5b';
  await assert.rejects(ask('delete_model',{model,confirmed:false}));
  await ask('delete_model',{model,confirmed:true});
  assert.equal((await ask('setup',{})).models.find(item=>item.id===model).installed,false);
  await ask('pull',{model});
  assert.equal((await ask('setup',{})).models.find(item=>item.id===model).installed,true);
}finally{await browser.close();}
