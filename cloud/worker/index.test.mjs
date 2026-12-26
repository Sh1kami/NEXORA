import { DatabaseSync } from 'node:sqlite';
import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import {createHash,createHmac,randomUUID} from 'node:crypto';
import test from 'node:test';
import worker, {verifyGoogleToken} from './index.mjs';
import {generateKeyPair, exportJWK, SignJWT, createLocalJWKSet} from 'jose';

test('Google identity verifies RSA signature, issuer, audience, expiry and authorized party', async()=>{
  const {publicKey,privateKey}=await generateKeyPair('RS256');
  const key=await exportJWK(publicKey);
  const keys=createLocalJWKSet({keys:[{...key,kid:'test',alg:'RS256'}]});
  const audience='123.apps.googleusercontent.com';
  const issue=(overrides={})=>new SignJWT({sub:'test-subject',azp:audience,...overrides})
    .setProtectedHeader({alg:'RS256',kid:'test'}).setIssuer('https://accounts.google.com')
    .setAudience(audience).setIssuedAt().setExpirationTime(overrides.exp??'2m').sign(privateKey);
  const verified=await verifyGoogleToken(await issue(),audience,keys);
  assert.match(verified.subject,/^[a-f0-9]{64}$/);
  assert.equal(await verifyGoogleToken(await issue(),'other.apps.googleusercontent.com',keys),null);
  assert.equal(await verifyGoogleToken(await issue({azp:'other.apps.googleusercontent.com'}),audience,keys),null);
  assert.equal(await verifyGoogleToken(await issue({exp:Math.floor(Date.now()/1000)-60}),audience,keys),null);
  const {privateKey:fake}=await generateKeyPair('RS256');
  const forged=await new SignJWT({sub:'test-subject'}).setProtectedHeader({alg:'RS256',kid:'test'})
    .setIssuer('https://accounts.google.com').setAudience(audience).setIssuedAt().setExpirationTime('2m').sign(fake);
  assert.equal(await verifyGoogleToken(forged,audience,keys),null);
  const reply=await worker.fetch(new Request('https://worker.example/google-identity',{method:'POST',body:'{}'}),{});
  assert.equal(reply.status,401);
});

test('strict admin Google proof requires exact audience, unexpired token and verified subject',async()=>{
  const {publicKey,privateKey}=await generateKeyPair('RS256');
  const publicJwk=await exportJWK(publicKey);
  const keys=createLocalJWKSet({keys:[{...publicJwk,kid:'strict',alg:'RS256'}]});
  const audience='123.apps.googleusercontent.com',now=Math.floor(Date.now()/1000);
  const issue=(aud=audience,body={})=>new SignJWT({
    sub:'synthetic-owner',email:'same@example.invalid',iat:now,exp:now+120,...body
  }).setProtectedHeader({alg:'RS256',kid:'strict'}).setIssuer('https://accounts.google.com')
    .setAudience(aud).sign(privateKey);
  const owner=await verifyGoogleToken(await issue(),audience,keys,true);
  assert.equal(owner.strict,true);
  assert.notEqual(owner.subject,(await verifyGoogleToken(await issue(audience,{sub:'synthetic-other'}),audience,keys,true)).subject);
  assert.equal(await verifyGoogleToken(await issue([audience,'other.apps.googleusercontent.com']),audience,keys,true),null);
  for(const claims of [{azp:''},{azp:'other.apps.googleusercontent.com'},{iat:now+60},{exp:now-1}]){
    assert.equal(await verifyGoogleToken(await issue(audience,claims),audience,keys,true),null);
  }
  // The unprivileged verifier remains compatible for existing callers.
  assert.ok(await verifyGoogleToken(await issue(),audience,keys));
  assert.equal((await verifyGoogleToken(await issue(),audience,keys)).strict,undefined);
});

function fixture(usage, failInference = false, modelAnswer = {answer:'Park in marked spaces only.',citations:[1,1,999],evidence_quote:'Parking is permitted only in marked spaces.'}) {
  const db = new DatabaseSync(':memory:');
  db.exec(readFileSync(new URL('./schema.sql', import.meta.url), 'utf8'));
  const requests=[];
  const env = {
    NEXORA_AI_GRANT_KEY: 'a'.repeat(64),
    QUOTA: { prepare(sql) { return { bind(...args) { return { async first() {
      return db.prepare(sql).get(...args);
    }}; }}; }},
    AI: { async run(model, request) {
      if (failInference) throw new Error('Fixture inference unavailable');
      assert.match(model, /glm-4\.7-flash$/);
      assert.equal(request.max_completion_tokens, 512);
      requests.push(request);
      return { usage, choices: [{ message: { content: JSON.stringify(modelAnswer) } }] };
    }},
  };
  const good = { question: 'Where can I park?', language: 'en', sources: [{id:1,text:'Parking is permitted only in marked spaces.'}] };
  function token(identity, data=good, lifetime=60) {
    const owner=createHash('sha256').update(identity).digest('hex').slice(0,32)
      .replace(/^(........)(....)(....)(....)(............)$/,'$1-$2-$3-$4-$5');
    const hash=createHash('sha256').update(JSON.stringify(data)).digest('hex');
    const proof='nexora-ai-v1.'+owner+'.'+randomUUID()+'.'+(Math.floor(Date.now()/1000)+lifetime)+'.'+hash;
    return 'Bearer '+proof+'.'+createHmac('sha256',env.NEXORA_AI_GRANT_KEY).update(proof).digest('hex');
  }
  function ask(identity, data = good, authorization=token(identity,data)) {
    return worker.fetch(new Request('https://test.example/ask', {
      method: 'POST',
      headers: { 'content-type': 'application/json', authorization },
      body: JSON.stringify(data),
    }), env);
  }
  const quota = async () => (await worker.fetch(new Request('https://test.example/quota'), env)).json();
  return { ask, quota, token, good, requests, close: () => db.close() };
}

test('rejects invalid requests before reserving and filters duplicate or unknown citations',async (t) => {
  const app = fixture(); t.after(app.close);
  assert.equal((await app.ask('192.0.2.1', { question: 'a'.repeat(16500) })).status,400);
  assert.equal((await app.ask('192.0.2.1', { question: 'test', language: 'en', sources: [] })).status,400);
  assert.equal((await app.quota()).reserved,0);
  const accepted = await app.ask('192.0.2.1');
  assert.equal(accepted.status,200);
  assert.deepEqual(await accepted.json(), { answer: 'Park in marked spaces only.', citations: [1], evidence_quote:'Parking is permitted only in marked spaces.', verdict:'uncertain' });
  assert.equal((await app.quota()).reserved,300);
});

test('parallel requests share one daily quota and an account cannot consume it alone',async (t) => {
  const app = fixture(); t.after(app.close);
  const same = await Promise.all(Array.from({length: 18}, () => app.ask('one account')));
  assert.equal(same.filter(value=>value.status===200).length,12);
  for(const rejected of same.filter(value=>value.status===429))assert.equal((await rejected.json()).error,'account_limit');
  const different = await Promise.all(Array.from({length: 32}, (_,i) => app.ask('198.51.100.'+(i+1))));
  assert.equal(different.filter(value=>value.status===200).length,21);
  const result = await app.quota();
  assert.equal(result.reserved,9900);
  assert.equal(result.remaining,100);
});

test('general answers can use no rules, still require authorization, and cannot bypass required citations',async t=>{
  const app=fixture({prompt_tokens:100,completion_tokens:10},false,{answer:'NRP means non-roleplay.',citations:[],general:true});
  t.after(app.close);
  const question={question:'What is NRP?',language:'en',sources:[],rules_required:false};
  assert.equal((await app.ask('one',question,'')).status,401);
  assert.equal((await app.quota()).used,0);
  const response=await app.ask('one',question);
  assert.equal(response.status,200);
  assert.deepEqual(await response.json(),{answer:'NRP means non-roleplay.',citations:[],general:true});
  const legal=await app.ask('one',{...app.good,rules_required:true});
  assert.deepEqual(await legal.json(),{answer:null,citations:[],verdict:'uncertain'});
});

test('general conversation does not publish unverified server rank or payout numbers',async t=>{
  const app=fixture(undefined,false,{answer:'На Majestic нужен 5 уровень и зарплата 1000 долларов.',citations:[],general:true});
  t.after(app.close);
  const result=await app.ask('one',{question:'Как повысить ранг дальнобойщика?',language:'ru',sources:[],rules_required:false});
  assert.deepEqual(await result.json(),{answer:null,citations:[]});
});

test('unknown legal situations can ask for clarification without invented citations',async t=>{
  const app=fixture({prompt_tokens:180,completion_tokens:30},false,{answer:null,citations:[],general:false,guidance:'Which server and what reason did the officer give?'});
  t.after(app.close);
  const question={question:'What about that arrest?',language:'en',server:'Phoenix',history:[{question:'I was stopped',answer:'What happened?'}],sources:[],rules_required:true};
  const response=await app.ask('one',question);
  assert.equal(response.status,200);
  assert.deepEqual(await response.json(),{answer:null,citations:[],guidance:'Which server and what reason did the officer give?',verdict:'uncertain'});
  assert.equal((await app.ask('one',{...question,history:Array(3).fill(question.history[0])})).status,400);
});

test('fictional server law must not be replaced with criminal law of Russia',async t=>{
  const app=fixture(undefined,false,{answer:'По УК РФ это незаконно',citations:[1],general:false,verdict:'no',guidance:'УК РФ запрещает это'});
  t.after(app.close);
  const response=await app.ask('one',{...app.good,rules_required:true});
  assert.deepEqual(await response.json(),{answer:null,citations:[],verdict:'uncertain'});
});

test('general conversation cannot return real-world law disguised as game advice',async t=>{
  const app=fixture(undefined,false,{answer:'Уголовный кодекс (РФ) устанавливает ответственность.',citations:[],general:true});
  t.after(app.close);
  const response=await app.ask('one',{...app.good,question:'Что мне делать?',rules_required:false,sources:[]});
  assert.equal(response.status,200);
  assert.deepEqual(await response.json(),{answer:null,citations:[]});
});

test('returns a supporting quotation only if the cited source contains it verbatim',async t=>{
  const text='Parking is permitted only within marked parking spaces.';
  const app=fixture(undefined,false,{answer:'You can park in marked parking spaces.',citations:[1],evidence_quote:text,verdict:'yes'});
  t.after(app.close);
  const supported=await app.ask('one',{...app.good,sources:[{id:1,text}]});
  assert.equal((await supported.json()).evidence_quote,text);
  const unsupported=await app.ask('two',{...app.good,sources:[{id:1,text:'Do not obstruct the road.'}]});
  assert.deepEqual(await unsupported.json(),{answer:null,citations:[],verdict:'uncertain'});
});

test('contextual detention is routed to grounded advocacy even when a stale client sends general mode',async t=>{
  const passage='Drive - вождение транспорта, невозможное в реальной жизни и ролевой ситуации.';
  const app=fixture(undefined,false,{answer:'Если вождения не было, уточни конкретное основание и попроси адвоката.',citations:[1,2,999],evidence_quote:passage,verdict:'no'});
  t.after(app.close);
  const reply=await app.ask('one',{question:'Меня кафают за НРД, хотя я просто рубил деревья',language:'ru',server:'Phoenix',rules_required:false,
    sources:[{id:1,title:'Основные правила проекта',section:'ОПП · 5.4',scope:'ooc',text:passage},{id:2,title:'Процессуальный кодекс',section:'ПК · 3.10',scope:'ic',text:'Задержанный имеет право на частного адвоката.'}]});
  assert.equal(reply.status,200);
  const result=await reply.json();
  assert.equal(result.verdict,'uncertain');
  assert.deepEqual(result.citations,[1]);
  assert.equal(result.evidence_quote,passage);
  const request=app.requests[0];
  assert.deepEqual(request.response_format,{type:'json_object'});
  assert.match(request.messages[0].content,/OOC project rules from IC grounds/);
  assert.match(request.messages[0].content,/Never fabricate innocence/);
  const input=JSON.parse(request.messages[1].content);
  assert.equal(input.rules_required,true);
  assert.equal(input.sources[0].scope,'ooc');
  assert.equal(input.sources[1].section,'ПК · 3.10');
});

test('confirmed or uncertain detention still permits truthful defense but rejects unconditional innocence and false testimony',async t=>{
  const passage='Drive - вождение транспорта, невозможное в реальной жизни и ролевой ситуации.';
  const data={question:'Меня кафают за НРД, я действительно ехал по встречной полосе',language:'ru',rules_required:true,sources:[{id:1,text:passage}]};
  const truthful=fixture(undefined,false,{answer:'Если нарушение доказано, проверь процесс и попроси учесть реальные обстоятельства.',citations:[1],evidence_quote:passage,verdict:'no'});
  const fabricated=fixture(undefined,false,{answer:'Ты точно невиновен. Придумай алиби и требуй выпуска.',citations:[1],evidence_quote:passage,verdict:'no'});
  t.after(truthful.close);t.after(fabricated.close);
  const accepted=await (await truthful.ask('one',data)).json();
  assert.equal(accepted.verdict,'uncertain');
  assert.ok(accepted.answer.includes('доказано'));
  assert.deepEqual(await (await fabricated.ask('one',data)).json(),{answer:null,citations:[],verdict:'uncertain'});
});

test('unrelated conversation stays natural and avoids fake citations',async t=>{
  const app=fixture(undefined,false,{answer:'Я ИИ и не пробую еду, но пицца — интересная тема! Что любишь ты?',general:true,citations:[99]});
  t.after(app.close);
  const reply=await app.ask('one',{question:'Ты любишь пиццу?',language:'ru',rules_required:false,history:[{question:'Меня кафают за НРД',answer:'Уточни основание.'}],sources:[]});
  assert.deepEqual(await reply.json(),{answer:'Я ИИ и не пробую еду, но пицца — интересная тема! Что любишь ты?',citations:[],general:true});
  assert.equal(app.requests[0].response_format,undefined);
  assert.match(app.requests[0].messages[0].content,/Ordinary off-topic conversation is welcome/);
});

test('a completed request with token usage returns the unused reservation', async (t) => {
  const app = fixture({ prompt_tokens: 1000, completion_tokens: 100 });
  t.after(app.close);
  assert.equal((await app.ask('192.0.2.1')).status,200);
  const quota=await app.quota();
  assert.equal(quota.reserved,0);
  assert.equal(quota.used,10);
});

test('a signed profile grant binds the exact request and can only be used once', async (t) => {
  const app=fixture();t.after(app.close);
  const token=app.token('owner');
  assert.equal((await app.ask('owner',app.good,'')).status,401);
  assert.equal((await app.ask('owner',{...app.good,question:'Changed'},token)).status,401);
  assert.equal((await app.ask('owner',app.good,app.token('owner',app.good,-1))).status,401);
  const forged=token.slice(0,-1)+(token.endsWith('0')?'1':'0');
  assert.equal((await app.ask('owner',app.good,forged)).status,401);
  const pair=await Promise.all([app.ask('owner',app.good,token),app.ask('owner',app.good,token)]);
  assert.deepEqual(pair.map(result=>result.status).sort(),[200,409]);
  assert.equal((await app.quota()).reserved,300);
});

test('failed inference retains the worst case reservation and cannot be replayed', async (t) => {
  const app=fixture(undefined,true);t.after(app.close);
  const signed=app.token('fixture');
  assert.equal((await app.ask('fixture',app.good,signed)).status,503);
  assert.equal((await app.ask('fixture',app.good,signed)).status,409);
  assert.equal((await app.quota()).remaining,9700);
});

test('quota remains conservative for missing, negative, or implausibly large metering', async (t) => {
  for (const usage of [undefined,{prompt_tokens:-1,completion_tokens:42},{prompt_tokens:500000,completion_tokens:200}]) {
    const app=fixture(usage);t.after(app.close);
    assert.equal((await app.ask('fixture')).status,200);
    const quota=await app.quota();
    assert.equal(quota.reserved,300);
    assert.equal(quota.used,0);
    assert.equal(quota.remaining+quota.used+quota.reserved,quota.limit);
  }
});

test('RC2 null legal history is compatible, malformed history rejected, and provider failure is not invalid_request',async t=>{
  const app=fixture();t.after(app.close);
  const body={question:'What does the parking rule say?',language:'en',server:'Phoenix',
    rules_required:true,sources:[{id:1,text:'Parking is permitted only in marked spaces.'}],
    history:[{question:'Earlier parking question',answer:null}]};
  const response=await app.ask('compatibility',body);
  assert.equal(response.status,200);
  const request=app.requests.at(-1);
  assert.equal(JSON.parse(request.messages[1].content).history[0].answer,'');
  const malformed=await app.ask('malformed',{...body,history:[{question:'Earlier',answer:123}]});
  assert.equal(malformed.status,400);
  assert.equal((await malformed.json()).error,'invalid_request');
  const denied=await app.ask('denied',body,'Bearer denied');
  assert.equal(denied.status,401);
  const timeout=fixture(undefined,true);t.after(timeout.close);
  const failure=await timeout.ask('provider failure',body);
  assert.equal(failure.status,503);
  assert.equal((await failure.json()).error,'unavailable');
});
