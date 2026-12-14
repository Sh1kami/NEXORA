import { DatabaseSync } from 'node:sqlite';
import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import test from 'node:test';
import worker from './index.mjs';

function fixture(usage) {
  const db = new DatabaseSync(':memory:');
  db.exec(readFileSync(new URL('./schema.sql', import.meta.url), 'utf8'));
  const env = {
    NEXORA_QUOTA_SALT: 'qa-only',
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
  function ask(ip, data = good) {
    return worker.fetch(new Request('https://test.example/ask', {
      method: 'POST',
      headers: { 'content-type': 'application/json', 'CF-Connecting-IP': ip },
      body: JSON.stringify(data),
    }), env);
  }
  const quota = async () => (await worker.fetch(new Request('https://test.example/quota'), env)).json();
  return { ask, quota, close: () => db.close() };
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

test('parallel requests share one daily quota and an IP cannot consume it alone',async (t) => {
  const app = fixture(); t.after(app.close);
  const same = await Promise.all(Array.from({length: 10}, () => app.ask('192.0.2.2')));
  assert.equal(same.filter(value=>value.status===200).length,8);
  const different = await Promise.all(Array.from({length: 32}, (_,i) => app.ask('198.51.100.'+(i+1))));
  assert.equal(different.filter(value=>value.status===200).length,25);
  const result = await app.quota();
  assert.equal(result.reserved,9900);
  assert.equal(result.remaining,100);
});

test('a completed request with token usage returns the unused reservation', async (t) => {
  const app = fixture({ prompt_tokens: 1000, completion_tokens: 100 });
  t.after(app.close);
  assert.equal((await app.ask('192.0.2.1')).status,200);
  assert.equal((await app.quota()).reserved,10);
});
