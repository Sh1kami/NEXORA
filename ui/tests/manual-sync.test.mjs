import test from 'node:test';
import assert from 'node:assert/strict';
import {runManualSync,confirmedJournal,scopeOf} from '../src/manual-sync.ts';
const owner='12345678-1234-4234-8234-123456789abc';
const another='87654321-1234-4234-8234-123456789abc';
const clean={pending:0,conflicts:0,blocked:0};
const completePull={...clean,pull_pending:false,pull_cursor:17};
function fixture(options={}){
  const calls=[],phases=[];
  const endpoint='https://script.google.com/macros/s/production/exec';
  const healthy={owner,endpoint,profileEndpoint:endpoint,connected:true,enabled:true,staged:true,status:completePull};
  let statusReads=0, googleReads=0, stamp=1000;
  const run=()=>runManualSync({
    cloudStatus:async()=>{calls.push('status');return options.status?.(++statusReads,healthy)??healthy;},
    googleStatus:async()=>{calls.push('google');return options.google?.(++googleReads)??{available:true,connected:true};},
    sync:async()=>{calls.push('sync');return options.sync?await options.sync():completePull;},
    backup:async()=>{calls.push('backup-linked');return options.backup?await options.backup():{copied:true};},
    journal:async()=>{calls.push('publish-finances');return options.journal?await options.journal():{verified:true,revision:17,finance_revision:17};},
    phase:p=>phases.push(p),now:()=>++stamp,
  });
  return {run,calls,phases,healthy};
}
const mutations=f=>f.calls.filter(c=>['sync','backup-linked','publish-finances'].includes(c));
test('strict order, verified access copy and private journal, distinct phase confirmations',async()=>{
  const f=fixture();const r=await f.run();
  assert.equal(r.outcome,'complete');assert.deepEqual(mutations(f),['sync','backup-linked','publish-finances']);
  assert.deepEqual(f.phases,['cloud','profile','journal']);
  assert.equal(r.scope,scopeOf(f.healthy));assert.ok(r.cloudAt<r.profileAt&&r.profileAt<r.journalAt);
});
test('does not back up failed/null/malformed cloud sync or offline connection',async()=>{
  for(const options of [{sync:()=>null},{sync:()=>({refreshed:true})},{sync:()=>clean},{sync:()=>{throw Error('offline');}},{google:()=>({available:true,connected:false})}]){
    const f=fixture(options);const r=await f.run();
    assert.ok(['failed','unavailable'].includes(r.outcome));assert.equal(r.profileAt,null);
    assert.ok(!f.calls.includes('backup-linked'));assert.ok(!f.calls.includes('publish-finances'));
  }
});
test('pending, conflict, or blocked queue prevents Drive mutations',async()=>{
  for(const dirty of [{...clean,pending:3},{...clean,conflicts:1},{...clean,blocked:1}]){
    const f=fixture({sync:()=>({...completePull,...dirty})});const r=await f.run();assert.equal(r.outcome,'pending');
    assert.deepEqual(r.counts,dirty);assert.deepEqual(mutations(f),['sync']);
  }
  const f=fixture({status:(i,ok)=>i>=2?{...ok,status:{...completePull,pending:1}}:ok});
  assert.equal((await f.run()).outcome,'pending');assert.ok(!f.calls.includes('backup-linked'));
});
test('partial failure, copy acknowledgement must be true and journal explicitly verified',async()=>{
  for(const backup of [()=>({copied:false}),()=>null,()=>({success:true}),()=>{throw Error('Google недоступен');}]){
    const f=fixture({backup});const r=await f.run();assert.equal(r.outcome,'partial');assert.equal(r.failedAt,'profile');
    assert.ok(r.cloudAt);assert.equal(r.profileAt,null);assert.ok(!f.calls.includes('publish-finances'));
  }
  for(const journal of [()=>({revision:7}),()=>({verified:false,revision:7,finance_revision:7}),()=>({verified:true,revision:-1,finance_revision:0}),()=>({verified:true,revision:17}),()=>({verified:true,revision:17,finance_revision:18}),()=>({verified:true,revision:17,finance_revision:-1}),()=>{throw Error('upload failed');}]){
    const f=fixture({journal});const r=await f.run();assert.equal(r.outcome,'partial');assert.equal(r.failedAt,'journal');
    assert.ok(r.profileAt);assert.equal(r.journalAt,null);
  }
  const verified=fixture({journal:()=>({verified:true,revision:'17',finance_revision:'17',unchanged:true})});
  assert.equal((await verified.run()).outcome,'complete');
  assert.equal(confirmedJournal({revision:0,finance_revision:0,verified:true}),true);
  assert.equal(confirmedJournal({revision:0,verified:true}),false);
});
test('identity or endpoint changes stop before next backup phase; never restores',async()=>{
  for(const transform of [ok=>({...ok,owner:another}),ok=>({...ok,endpoint:'https://script.google.com/macros/s/qa/exec',profileEndpoint:'https://script.google.com/macros/s/qa/exec'}),ok=>({...ok,profileEndpoint:'https://script.google.com/macros/s/qa/exec'}),ok=>({...ok,connected:false,owner:null})]){
    const f=fixture({status:(i,ok)=>i>=3?transform(ok):ok});const r=await f.run();
    assert.equal(r.outcome,'partial');assert.equal(r.reason,'identity');assert.deepEqual(mutations(f),['sync']);
  }
  const f=fixture({status:(i,ok)=>i>=4?{...ok,owner:another}:ok});
  const r=await f.run();assert.equal(r.outcome,'partial');assert.equal(r.failedAt,'journal');assert.deepEqual(mutations(f),['sync','backup-linked']);
});
test('new local changes between or after backup remain pending, not full success',async()=>{
  const between=fixture({status:(i,ok)=>i>=4?{...ok,status:{...completePull,pending:1}}:ok});
  const r=await between.run();assert.equal(r.outcome,'pending');assert.ok(r.profileAt);assert.equal(r.journalAt,null);
  const after=fixture({status:(i,ok)=>i>=5?{...ok,status:{...completePull,pending:1}}:ok});
  const r2=await after.run();assert.equal(r2.outcome,'pending');assert.ok(r2.journalAt);assert.equal(r2.counts.pending,1);
});
test('staged cloud can establish owner before backup, but no silent profile switch',async()=>{
  const f=fixture({status:(i,ok)=>i===1?{...ok,owner:null,connected:false}:ok});
  assert.equal((await f.run()).outcome,'complete');
  const g=fixture({status:(i,ok)=>i>=2?{...ok,owner:another}:ok});
  assert.equal((await g.run()).outcome,'failed');assert.deepEqual(mutations(g),['sync']);
});

test('configured endpoint and actual QA profile mismatch never begins sync or Drive mutation',async()=>{
  const f=fixture({status:(_i,ok)=>({...ok,profileEndpoint:'https://script.google.com/macros/s/qa/exec'})});
  const result=await f.run();assert.equal(result.outcome,'failed');assert.equal(result.reason,'identity');assert.deepEqual(mutations(f),[]);
});

test('clean local queue with unfinished global pull cannot claim completion or begin backup',async()=>{
  const f=fixture({sync:()=>({...clean,pull_pending:true,pull_cursor:120})});
  const r=await f.run();assert.equal(r.outcome,'pending');assert.equal(r.reason,'catchup');
  assert.equal(r.cloudAt,null);assert.deepEqual(mutations(f),['sync']);
  const g=fixture({status:(i,ok)=>i===2?{...ok,status:{...completePull,pull_pending:true}}:ok});
  assert.equal((await g.run()).reason,'catchup');assert.deepEqual(mutations(g),['sync']);
  const missing=fixture({status:(i,ok)=>i===2?{...ok,status:clean}:ok});
  assert.equal((await missing.run()).outcome,'failed');assert.deepEqual(mutations(missing),['sync']);
});

test('unrelated global log advances do not force catch-up; newer own finance batch does',async()=>{
  const unrelated=fixture({journal:()=>({verified:true,revision:150,finance_revision:17})});
  assert.equal((await unrelated.run()).outcome,'complete');
  const later=fixture({journal:()=>({verified:true,revision:150,finance_revision:18})});
  const r=await later.run();assert.equal(r.outcome,'pending');assert.equal(r.reason,'catchup');
  assert.ok(r.cloudAt&&r.profileAt&&r.journalAt,'already verified upload remains confirmed');
  assert.deepEqual(mutations(later),['sync','backup-linked','publish-finances']);
  const caughtUp=fixture({journal:()=>({verified:true,revision:150,finance_revision:18}),
    status:(i,ok)=>i===5?{...ok,status:{...completePull,pull_cursor:18}}:ok});
  assert.equal((await caughtUp.run()).outcome,'complete');
});

test('incomplete or missing pull receipt after verified copy remains pending/partial, never positive',async()=>{
  const between=fixture({status:(i,ok)=>i===4?{...ok,status:{...completePull,pull_pending:true}}:ok});
  const r=await between.run();assert.equal(r.outcome,'pending');assert.equal(r.reason,'catchup');
  assert.ok(r.profileAt);assert.equal(r.journalAt,null);
  const missing=fixture({status:(i,ok)=>i===5?{...ok,status:clean}:ok});
  const partial=await missing.run();assert.equal(partial.outcome,'partial');assert.equal(partial.reason,'status');
  assert.ok(partial.journalAt);
  const reset=fixture({status:(i,ok)=>i===5?{...ok,status:{...completePull,pull_cursor:3}}:ok});
  const pending=await reset.run();assert.equal(pending.outcome,'pending');assert.equal(pending.reason,'catchup');
});
