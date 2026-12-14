import { DatabaseSync } from 'node:sqlite';
import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import {createHash,createHmac,randomUUID} from 'node:crypto';
import test from 'node:test';
import worker from './index.mjs';

function fixture(usage) {
  const db = new DatabaseSync(':memory:');
  db.exec(readFileSync(new URL('./schema.sql', import.meta.url), 'utf8'));
  const env = {
    NEXORA_AI_GRANT_KEY: 'a'.repeat(64),
    QUOTA: { prepare(sql) { return { bind(...args) { return { async first() {
      return db.prepare(sql).get(...args);
    }}; }}; }},
    AI: { async run(model, request) {
      assert.match(model, /glm-4\.7-flash$/);
      assert.equal(request.max_completion_tokens, 512);
      return { usage, choices: [{ message: { content: '{"answer":"Sample","citations":[1,1,999]}' } }] };
    }},
  };
  const good = { question: 'Where can I park?', language: 'en', sources: [{id:1,text:'Fixture rules'}] };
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
  return { ask, quota, token, good, close: () => db.close() };
}

test('rejects invalid requests before reserving and filters duplicate or unknown citations',async (t) => {
  const app = fixture(); t.after(app.close);
  assert.equal((await app.ask('192.0.2.1', { question: 'a'.repeat(16500) })).status,400);
  assert.equal((await app.ask('192.0.2.1', { question: 'test', language: 'en', sources: [] })).status,400);
  assert.equal((await app.quota()).reserved,0);
  const accepted = await app.ask('192.0.2.1');
  assert.equal(accepted.status,200);
  assert.deepEqual(await accepted.json(), { answer: 'Sample', citations: [1] });
  assert.equal((await app.quota()).reserved,300);
});

test('parallel requests share one daily quota and an account cannot consume it alone',async (t) => {
  const app = fixture(); t.after(app.close);
  const same = await Promise.all(Array.from({length: 18}, () => app.ask('one account')));
  assert.equal(same.filter(value=>value.status===200).length,12);
  const different = await Promise.all(Array.from({length: 32}, (_,i) => app.ask('198.51.100.'+(i+1))));
  assert.equal(different.filter(value=>value.status===200).length,21);
  const result = await app.quota();
  assert.equal(result.reserved,9900);
  assert.equal(result.remaining,100);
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
