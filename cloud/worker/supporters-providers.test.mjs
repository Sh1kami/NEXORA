import test from 'node:test';
import assert from 'node:assert/strict';
import {DatabaseSync} from 'node:sqlite';
import {readFileSync} from 'node:fs';
import {createHmac,randomUUID} from 'node:crypto';
import {supporters} from './supporters.mjs';
import {exactMinor,verifiedPaymentLink} from './supporters-providers.mjs';

const admin='a'.repeat(64),wf='b'.repeat(32),ko='c'.repeat(32);
const now=()=>Math.floor(Date.now()/1000);
const hmac=(key,parts)=>createHmac('md5',key).update(parts.join(';')).digest('hex');
function fixture(t,migrate=true){
  const db=new DatabaseSync(':memory:');t.after(()=>db.close());
  db.exec('PRAGMA foreign_keys=ON;');
  for(const filename of ['supporters-schema.sql',...(migrate?['supporters-providers-schema.sql']:[])])
    db.exec(readFileSync(new URL(filename,import.meta.url),'utf8'));
  const prepared=(sql,args=[])=>({
    bind(...values){return prepared(sql,values);},
    async first(){return db.prepare(sql).get(...args);},
    async all(){return {results:db.prepare(sql).all(...args)};},
    async run(){return db.prepare(sql).run(...args);}
  });
  const env={SUPPORTERS_ADMIN_KEY:admin,SUPPORTERS:{
    prepare:prepared,async batch(items){db.exec('BEGIN');try{const out=[];for(const item of items)out.push(await item.run());db.exec('COMMIT');return out;}catch(error){db.exec('ROLLBACK');throw error;}}
  }};
  const enable=(testMode=false)=>Object.assign(env,{
    SUPPORTERS_PROVIDER_INTAKE:'1',SUPPORTERS_PROVIDER_LINKS:'1',SUPPORTERS_PROVIDER_TEST_MODE:testMode?'1':'0',
    SUPPORTERS_MANUAL_REVIEW:'1',SUPPORTERS_MANUAL_APPROVED:'1',
    SUPPORTERS_DONATELLO_APPROVED:'1',SUPPORTERS_DONATELLO_URL:'https://donatello.to/nexora-qa',
    SUPPORTERS_WAYFORPAY_APPROVED:'1',SUPPORTERS_WAYFORPAY_MERCHANT:'nexora_qa',SUPPORTERS_WAYFORPAY_SECRET:wf,
    SUPPORTERS_WAYFORPAY_URL:'https://secure.wayforpay.com/donate/nexora-qa',
    SUPPORTERS_KOFI_APPROVED:'1',SUPPORTERS_KOFI_TOKEN:ko,SUPPORTERS_KOFI_URL:'https://ko-fi.com/nexora-qa',
    SUPPORTERS_MONO_JAR_APPROVED:'1',SUPPORTERS_MONO_JAR_URL:'https://send.monobank.ua/jar/Example123'
  });
  const call=(path='',body,authorized=false,type='application/json')=>supporters(new Request('https://qa.example/supporters'+path,{
    method:body===undefined?'GET':'POST',
    headers:{...(authorized?{authorization:'Bearer '+admin}:{}),'content-type':type},
    body:body===undefined?undefined:typeof body==='string'?body:JSON.stringify(body)
  }),env);
  const count=(table)=>db.prepare('SELECT count(*) AS c FROM '+table).get().c;
  return {db,env,enable,call,count};
}

function way(data={},key=wf){
  const d={merchantAccount:'nexora_qa',orderReference:'QA-Order-1',amount:42.50,currency:'USD',
    authCode:'654321',cardPan:'444444******1111',transactionStatus:'Approved',reasonCode:1100,
    email:'private@example.test',phone:'000000000',processingDate:12345,nickname:'private-qa',fee:1,...data};
  d.merchantSignature=hmac(key,[d.merchantAccount,d.orderReference,d.amount,d.currency,d.authCode,d.cardPan,d.transactionStatus,d.reasonCode]);
  return d;
}
function kofi(data={}){
  return {verification_token:ko,message_id:'QA-MSG-1',kofi_transaction_id:'QA-KOFI-1',timestamp:'2026-12-01T12:00:00Z',
    type:'Donation',is_subscription_payment:false,amount:'1.75',currency:'USD',is_public:true,from_name:'private-qa',
    email:'private@example.test',message:'private content',...data};
}
function payment(data={}){
  return {provider:'manual',transaction:'QA-Payment-1',amount:600,currency:'USD',paidAt:now()-60,
    participant:randomUUID(),nickname:'QA Supporter',anonymous:false,hideAmount:false,feeMinor:25,netMinor:575,
    settlementReviewed:true,identityReviewed:true,publicationConsent:true,...data};
}

test('all providers dormant, schema migration and explicit URL approval required',async t=>{
  const a=fixture(t);
  assert.deepEqual((await (await a.call()).json()).providers,[]);
  assert.equal((await a.call('/webhook/wayforpay',way())).status,503);
  a.enable();
  const p=(await (await a.call()).json()).providers;assert.deepEqual(p.map(i=>i.id),['donatello','wayforpay','kofi','mono-jar']);
  assert.deepEqual(Object.keys(p[0]).sort(),['id','label','url']);
  a.env.SUPPORTERS_TEST_MODE='1';
  assert.deepEqual((await (await a.call()).json()).providers,[]);
  assert.equal((await a.call('/webhook/wayforpay',way())).status,503);
  a.env.SUPPORTERS_TEST_MODE='0';
  delete a.env.SUPPORTERS_PROVIDER_TEST_MODE;
  assert.deepEqual((await (await a.call()).json()).providers,[]);
  assert.equal((await a.call('/webhook/wayforpay',way())).status,503);
  a.env.SUPPORTERS_PROVIDER_TEST_MODE='0';
  a.env.SUPPORTERS_DONATELLO_APPROVED='0';
  a.env.SUPPORTERS_KOFI_URL='https://ko-fi.com.evil.test/nexora-qa';
  assert.deepEqual((await (await a.call()).json()).providers.map(i=>i.id),['wayforpay','mono-jar']);
  a.env.SUPPORTERS_MANUAL_REVIEW='0';assert.deepEqual((await (await a.call()).json()).providers.map(i=>i.id),['wayforpay']);
  a.env.SUPPORTERS_PROVIDER_TEST_MODE='1';assert.deepEqual((await (await a.call()).json()).providers,[]);
  const b=fixture(t,false);b.enable();
  assert.deepEqual((await (await b.call()).json()).providers,[]);
  assert.equal((await b.call('/webhook/wayforpay',way())).status,503);
  assert.equal((await b.call('/admin/reconcile-payment',payment(),true)).status,503);
});

test('exact URL policy and two-decimal money rejects malformed inputs',()=>{
  for(const url of ['http://donatello.to/nexora','https://donatello.to@evil.test/nexora','https://donatello.to/nexora?amount=20',
    'https://donatello.to/nexora#anchor','https://donatello.to:444/nexora','https://donatello.to/RuLeS/','https://donatello.to/a/b',
    'https://donatello.to/%61','https://donatello.to.evil.test/qa'])assert.equal(verifiedPaymentLink('donatello',url),null,url);
  assert.equal(verifiedPaymentLink('donatello','https://donatello.to/nexora-qa/'),'https://donatello.to/nexora-qa/');
  assert.equal(verifiedPaymentLink('wayforpay','https://secure.wayforpay.com/payment/qa'),null);
  assert.equal(verifiedPaymentLink('mono-jar','https://send.monobank.ua/jar/abc123'),'https://send.monobank.ua/jar/abc123');
  assert.equal(exactMinor('0.01'),1);assert.equal(exactMinor('1000000.00'),100000000);assert.equal(exactMinor(4.2),420);
  for(const amount of [0,-1,'1.001','0.000','1e3','1,50','01','NaN','1000000.01',' 1'])assert.throws(()=>exactMinor(amount));
  assert.equal(exactMinor(0,true),0);
});

test('WayForPay signed observations and authentic ACK, no public award or PII storage',async t=>{
  const a=fixture(t);a.enable();
  let r=await a.call('/webhook/wayforpay',way({},'wrong-secret'));
  assert.equal(r.status,401);
  r=await a.call('/webhook/wayforpay',way({merchantAccount:'wrong'}));assert.equal(r.status,400);
  r=await a.call('/webhook/wayforpay',way({cardPan:'4444440000001111'}));assert.equal(r.status,400);
  const d=way();
  r=await a.call('/webhook/wayforpay',d);assert.equal(r.status,200);
  const ack=await r.json();
  assert.equal(ack.signature,hmac(wf,[ack.orderReference,ack.status,ack.time]));
  d.processingDate=999999999;d.nickname='other-name';d.fee=99999;d.email='different@example.test';
  assert.equal((await a.call('/webhook/wayforpay',d)).status,200);
  assert.equal(a.count('support_provider_events'),1);
  const saved=a.db.prepare('SELECT * FROM support_provider_events').get();
  assert.equal(saved.kind,'payment_reported');assert.equal(saved.amount_minor,4250);assert.equal(saved.provider_at,null);
  for(const string of ['private','@','444444','654321','other-name','999999999'])assert.ok(!JSON.stringify(saved).includes(string),string);
  assert.equal((await a.call('/webhook/wayforpay',way({transactionStatus:'Refunded'}))).status,200);
  assert.equal(a.db.prepare("SELECT kind FROM support_provider_events WHERE status='Refunded'").get().kind,'refund_reported');
  assert.equal(a.count('support_payments'),0);
  assert.equal(a.count('support_refunds'),0);
  assert.deepEqual((await (await a.call()).json()).leaders,[]);
  assert.equal((await a.call('/webhook/donatello',way())).status,404);
});

test('Ko-fi bearer verification, one-time payment, semantic replay conflict and no donor leakage',async t=>{
  const a=fixture(t);a.enable(true);
  const d=kofi();
  assert.equal((await a.call('/webhook/kofi',kofi({verification_token:'wrong'}))).status,401);
  assert.equal((await a.call('/webhook/kofi',kofi({type:'Subscription',is_subscription_payment:true}))).status,200);
  assert.equal(a.count('support_provider_events'),0);
  const encoded=new URLSearchParams({data:JSON.stringify(d)}).toString();
  assert.equal((await a.call('/webhook/kofi',encoded,false,'application/x-www-form-urlencoded')).status,200);
  assert.equal((await a.call('/webhook/kofi',kofi({message_id:'QA-MSG-2'}))).status,200);
  assert.equal((await a.call('/webhook/kofi',kofi({amount:'3.00'}))).status,409);
  assert.equal(a.count('support_provider_events'),1);
  let saved=a.db.prepare('SELECT * FROM support_provider_events').get();
  assert.equal(saved.test,1);assert.equal(saved.amount_minor,175);assert.equal(saved.kind,'payment_reported');
  for(const string of ['private','@',ko])assert.ok(!JSON.stringify(saved).includes(string));
  a.env.SUPPORTERS_PROVIDER_TEST_MODE='0';
  assert.equal((await a.call('/webhook/kofi',d)).status,200);
  assert.equal(a.count('support_provider_events'),2);
  assert.equal(a.count('support_payments'),0);
  assert.equal((await (await a.call()).json()).count,0);
  const big='a'.repeat(33000);assert.equal((await a.call('/webhook/kofi',big)).status,400);
  assert.equal((await a.call('/webhook/kofi',encoded+'&data=foo',false,'application/x-www-form-urlencoded')).status,400);
});

test('manual review requires authorization, eligible provider, actual settlement and informed consent',async t=>{
  const a=fixture(t);a.enable();
  const d=payment();
  assert.equal((await a.call('/admin/reconcile-payment',d)).status,401);
  a.env.SUPPORTERS_MANUAL_REVIEW='0';
  assert.equal((await a.call('/admin/reconcile-payment',d,true)).status,503);
  a.env.SUPPORTERS_MANUAL_REVIEW='1';
  a.env.SUPPORTERS_PROVIDER_TEST_MODE='1';
  assert.equal((await a.call('/admin/reconcile-payment',d,true)).status,503);
  a.env.SUPPORTERS_PROVIDER_TEST_MODE='0';
  a.env.SUPPORTERS_TEST_MODE='1';
  assert.equal((await a.call('/admin/reconcile-payment',d,true)).status,503);
  a.env.SUPPORTERS_TEST_MODE='0';
  assert.equal((await a.call('/admin/reconcile-payment',{...d,provider:'fixture'},true)).status,403);
  assert.equal((await a.call('/admin/reconcile-payment',{...d,provider:'crypto'},true)).status,403);
  a.env.SUPPORTERS_DONATELLO_APPROVED='0';
  assert.equal((await a.call('/admin/reconcile-payment',{...d,provider:'donatello'},true)).status,403);
  for(const input of [{...d,publicationConsent:false},{...d,settlementReviewed:false},{...d,identityReviewed:false},
    {...d,email:'private@example.test'},{...d,nickname:'<script>'},{...d,netMinor:9999}])
    assert.equal((await a.call('/admin/reconcile-payment',input,true)).status,400);
  assert.equal(a.count('support_payments'),0);
});

test('reconciled settlement is transactional, idempotent and supports bounded actual refunds',async t=>{
  const a=fixture(t);a.enable();
  const d=payment({provider:'donatello',anonymous:true,hideAmount:true});
  const first=await a.call('/admin/reconcile-payment',d,true);assert.equal(first.status,200,await first.clone().text());
  assert.equal((await first.json()).usdCents,600);
  assert.equal((await (await a.call('/admin/reconcile-payment',d,true)).json()).duplicate,true);
  assert.equal((await a.call('/admin/reconcile-payment',{...d,participant:randomUUID()},true)).status,409);
  assert.equal(a.count('support_intents'),1);assert.equal(a.count('support_payments'),1);
  assert.equal(a.db.prepare('SELECT nickname FROM support_intents').get().nickname,'Anonymous');
  const hall=await (await a.call()).json();
  assert.equal(hall.count,1);assert.equal(hall.leaders[0].name,null);assert.equal(hall.leaders[0].amount,null);
  const r={provider:d.provider,transaction:d.transaction,refund:'QA-Refund-1',amount:350,refundedAt:now(),settlementReviewed:true};
  assert.equal((await a.call('/admin/reconcile-refund',r)).status,401);
  assert.equal((await a.call('/admin/reconcile-refund',{...r,settlementReviewed:false},true)).status,400);
  assert.equal((await a.call('/admin/reconcile-refund',{...r,refundedAt:d.paidAt-1},true)).status,409);
  assert.equal((await a.call('/admin/reconcile-refund',r,true)).status,200);
  assert.equal((await (await a.call('/admin/reconcile-refund',r,true)).json()).duplicate,true);
  assert.equal((await a.call('/admin/reconcile-refund',{...r,refund:'QA-Refund-2',amount:251},true)).status,409);
  assert.equal((await a.call('/admin/reconcile-refund',{...r,refund:'QA-Refund-2',amount:250},true)).status,200);
  assert.equal(a.count('support_refunds'),2);assert.equal(a.count('support_audit'),3);
  assert.equal((await (await a.call()).json()).count,0);
});

test('a verified provider report cannot silently override checked settlement and never grants support by itself',async t=>{
  const a=fixture(t);a.enable();
  assert.equal((await a.call('/webhook/wayforpay',way())).status,200);
  const d=payment({provider:'wayforpay',transaction:'QA-Order-1',amount:4200,feeMinor:null,netMinor:null});
  assert.equal((await a.call('/admin/reconcile-payment',d,true)).status,409);
  assert.equal(a.count('support_payments'),0);
  assert.equal((await a.call('/admin/reconcile-payment',{...d,amount:4250},true)).status,200);
  assert.equal((await (await a.call()).json()).leaders[0].amount,4250);
});
