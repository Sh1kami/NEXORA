import {DatabaseSync} from 'node:sqlite';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import test from 'node:test';
import {randomUUID} from 'node:crypto';
import {supporters,convertMinor,historicalRate} from './supporters.mjs';

function fixture(){
  const db=new DatabaseSync(':memory:');db.exec(readFileSync(new URL('./supporters-schema.sql',import.meta.url),'utf8'));
  const key='a'.repeat(64),webhook='b'.repeat(64);
  const env={SUPPORTERS_ADMIN_KEY:key,SUPPORTERS_FIXTURE_SECRET:webhook,SUPPORTERS_TEST_MODE:'1',SUPPORTERS:{prepare(sql){return {bind(...args){return {async first(){return db.prepare(sql).get(...args);},async all(){return {results:db.prepare(sql).all(...args)};},async run(){return db.prepare(sql).run(...args);}};},async first(){return db.prepare(sql).get();},async all(){return {results:db.prepare(sql).all()};}};}}};
  const call=(path,body,authorized=true,proof=webhook)=>supporters(new Request('https://test.example/supporters'+path,{method:body===undefined?'GET':'POST',headers:{...(authorized?{authorization:'Bearer '+key}:{}) ,'x-fixture-secret':proof,'content-type':'application/json'},body:body===undefined?undefined:JSON.stringify(body)}),env);
  const create=async (participant,amount=200,currency='USD',hidden=false)=> (await call('/test/intent',{participant,nickname:'QA Supporter',anonymous:false,hideAmount:hidden,amount,currency})).json();
  const pay=async (id,transaction,amount=200,currency='USD',num=1,den=1)=>call('/test/confirm',{intent:id,transaction,amount,currency,num,den,paidAt:Math.floor(Date.now()/1000)});
  return {db,env,call,create,pay};
}

test('exact FX conversion and validation',()=>{
  assert.equal(convertMinor(4200,1,42),100);
  assert.equal(convertMinor(1000,108,100),1080);
  assert.equal(convertMinor(25000,1,500),50);
  assert.throws(()=>convertMinor(1,1,0));
});

test('historical rates require the requested official date and preserve ratios',async()=>{
  const fetcher=async url=>{assert.equal(url.hostname,'bank.gov.ua');assert.equal(url.searchParams.get('date'),'20261215');const code=url.searchParams.get('valcode');return Response.json([{cc:code,rate:code==='USD'?42:48.3,exchangedate:'15.12.2026'}]);};
  const fx=await historicalRate('EUR','20261215',fetcher);assert.equal(convertMinor(1000,fx.num,fx.den),1150);assert.equal(fx.source,'NBU exchangeNew 20261215');
  await assert.rejects(historicalRate('UAH','20261216',fetcher));
});

test('test-only confirmation, duplicate protection, cumulative ranks, partial and full refunds',async t=>{
  const app=fixture();t.after(()=>app.db.close());const participant=randomUUID();
  for(let i=0;i<5;i++){
    const intent=await app.create(participant);
    assert.equal((await app.pay(intent.id,'payment-'+i)).status,200);
    assert.equal((await (await app.pay(intent.id,'payment-'+i)).json()).duplicate,true);
  }
  const hall=await (await app.call('/test/hall')).json();
  assert.equal(hall.count,1);assert.equal(hall.leaders[0].amount,1000);assert.equal(hall.leaders[0].status,'Gold Supporter');assert.equal(hall.leaders[0].founding,true);
  assert.deepEqual((await (await app.call('')).json()).leaders,[]);
  assert.equal((await app.call('/test/refund',{provider:'fixture',transaction:'payment-0',refund:'r1',amount:100})).status,200);
  assert.equal((await (await app.call('/test/refund',{provider:'fixture',transaction:'payment-0',refund:'r1',amount:100})).json()).duplicate,true);
  assert.equal((await app.call('/test/refund',{provider:'fixture',transaction:'payment-0',refund:'r2',amount:101})).status,409);
  assert.equal((await app.call('/test/refund',{provider:'fixture',transaction:'payment-0',refund:'r2',amount:100})).status,200);
  const after=await (await app.call('/test/hall')).json();assert.equal(after.leaders[0].amount,800);assert.equal(after.leaders[0].status,'Silver Supporter');
});

test('cannot fabricate payment or attach another transaction; hidden values and test rows stay private',async t=>{
  const app=fixture();t.after(()=>app.db.close());const intent=await app.create(randomUUID(),4200,'UAH',true);
  const payload={intent:intent.id,transaction:'confirmed',amount:4200,currency:'UAH',num:1,den:42,paidAt:Math.floor(Date.now()/1000)};
  assert.equal((await app.call('/test/confirm',payload,false)).status,401);
  assert.equal((await app.call('/test/confirm',payload,true,'wrong')).status,404);
  assert.equal((await app.pay(intent.id,'confirmed',4199,'UAH',1,42)).status,409);
  assert.equal((await app.call('/test/confirm',payload)).status,200);
  assert.equal((await app.pay(intent.id,'different',4200,'UAH',1,42)).status,409);
  const hall=await (await app.call('/test/hall')).json();assert.equal(hall.leaders[0].amount,null);assert.equal(hall.recent[0].amount,null);
  app.env.SUPPORTERS_TEST_MODE='0';assert.equal((await app.call('/test/confirm',payload)).status,403);
  assert.equal((await app.call('/admin/ledger',undefined,false)).status,401);
});

test('the one-time guest claim requires a confirmed payment and cannot be replayed',async t=>{
  const app=fixture();t.after(()=>app.db.close());
  const guest=randomUUID(),owner=randomUUID(),other=randomUUID();
  const intent=await (await app.call('/test/intent',{participant:guest,nickname:'Guest QA',anonymous:false,hideAmount:false,amount:200,currency:'USD',claimable:true})).json();
  assert.match(intent.claimCode,/^[a-f0-9]{64}$/);
  const claim={participant:owner,code:intent.claimCode};
  assert.equal((await app.call('/test/claim',claim)).status,409);
  assert.equal((await app.pay(intent.id,'guest-payment')).status,200);
  assert.equal((await app.call('/test/claim',claim,false)).status,401);
  assert.equal((await app.call('/test/claim',claim,true,'wrong')).status,404);
  assert.equal((await app.call('/test/claim',{...claim,code:'f'.repeat(64)})).status,409);
  assert.equal((await app.call('/test/claim',claim)).status,200);
  assert.equal((await app.call('/test/claim',{...claim,participant:other})).status,409);
  const row=app.db.prepare('SELECT participant FROM support_intents WHERE id=?').get(intent.id);
  assert.equal(row.participant,owner);
  assert.notEqual(app.db.prepare('SELECT proof FROM support_claims WHERE intent=?').get(intent.id).proof,intent.claimCode);
  assert.equal(app.db.prepare("SELECT COUNT(*) AS total FROM support_audit WHERE action='test_claim'").get().total,1);
  assert.equal(app.db.prepare("SELECT COUNT(*) AS total FROM support_audit WHERE action='test_payment'").get().total,1);
  const expired=await (await app.call('/test/intent',{participant:guest,nickname:'Guest QA',anonymous:true,hideAmount:true,amount:200,currency:'USD',claimable:true})).json();
  assert.equal((await app.pay(expired.id,'expired-payment')).status,200);
  app.db.prepare('UPDATE support_claims SET expires=0 WHERE intent=?').run(expired.id);
  assert.equal((await app.call('/test/claim',{participant:owner,code:expired.claimCode})).status,409);
  const refunded=await (await app.call('/test/intent',{participant:guest,nickname:'Guest QA',anonymous:true,hideAmount:true,amount:200,currency:'USD',claimable:true})).json();
  assert.equal((await app.pay(refunded.id,'refunded-payment')).status,200);
  assert.equal((await app.call('/test/refund',{provider:'fixture',transaction:'refunded-payment',refund:'guest-refund',amount:200})).status,200);
  assert.equal((await app.call('/test/claim',{participant:owner,code:refunded.claimCode})).status,409);
  assert.equal((await (await app.call('')).json()).count,0);
});
