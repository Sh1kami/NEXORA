import {DatabaseSync} from 'node:sqlite';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import test from 'node:test';
import {createHash, createHmac, randomUUID} from 'node:crypto';
import worker from './index.mjs';

// The real Worker fetch entrypoint; every operation is an isolated in-memory
// synthetic SQLite record. The fixture implements the D1 batch contract using
// one SQLite transaction, including rollback on a failing later statement.
function fixture(t) {
  const db = new DatabaseSync(':memory:');
  db.exec(readFileSync(new URL('./supporters-schema.sql', import.meta.url), 'utf8'));
  db.exec('PRAGMA foreign_keys=ON');
  t.after(() => db.close());
  function prepared(sql, args = []) {
    const stmt = () => db.prepare(sql);
    const read = () => ({success: true, results: stmt().all(...args), meta: {changes: 0}});
    const execute = () => {
      if (/^\s*SELECT\b/i.test(sql)) return read();
      const {changes} = stmt().run(...args);
      return {success: true, results: [], meta: {changes: Number(changes)}};
    };
    return {bind: (...values) => prepared(sql, values), all: async () => read(),
      first: async () => stmt().get(...args), run: async () => execute(), execute};
  }
  const key = 'a'.repeat(64);
  const env = {SUPPORTERS_ADMIN_KEY: key, SUPPORTERS_TEST_MODE: '0', SUPPORTERS: {
    prepare: sql => prepared(sql),
    async batch(statements) {
      db.exec('BEGIN');
      try {
        const results = statements.map(item => item.execute());
        db.exec('COMMIT');
        return results;
      } catch (e) {
        db.exec('ROLLBACK');
        throw e;
      }
    },
  }};
  const call = (path, body, options = {}) => {
    const headers = new Headers(options.headers);
    if (!headers.has('Authorization') && !options.noAuth) headers.set('Authorization', 'Bearer ' + key);
    if (body !== undefined && !headers.has('Content-Type') && !options.noType) headers.set('Content-Type', 'application/json');
    return worker.fetch(new Request('https://admin-fixture.example/supporters' + path, {
      method: options.method || (body === undefined ? 'GET' : 'POST'), headers,
      body: body === undefined ? undefined : (options.raw ? body : JSON.stringify(body)),
    }), env);
  };
  function payment(transaction, {participant = randomUUID(), fixture = false, timestamp = 1700000000,
    provider = 'synthetic', name = 'Synthetic participant', anonymous = false, hideAmount = false} = {}) {
    const id = randomUUID();
    db.prepare(`INSERT INTO support_intents(id,participant,nickname,anonymous,hide_amount,currency,amount,provider,expires,test)
      VALUES(?,?,?,?,?,'USD',200,?,?,?)`).run(id, participant, name, +anonymous, +hideAmount, provider, timestamp + 3600, +fixture);
    db.prepare(`INSERT INTO support_payments(provider,transaction_id,intent,paid_at,amount,currency,rate_num,rate_den,
      rate_source,usd_cents,fee_minor,net_minor,test) VALUES(?,?,?, ?,200,'USD',1,1,'synthetic',200,NULL,NULL,?)`)
      .run(provider, transaction, id, timestamp, +fixture);
    return {participant, provider, transaction};
  }
  function refund({provider, transaction}, id, stamp = 1700000010) {
    db.prepare('INSERT INTO support_refunds VALUES(?,?,?,?,?)').run(provider, id, transaction, 20, stamp);
  }
  const auditCount = action => db.prepare('SELECT COUNT(*) AS n FROM support_audit WHERE action=?').get(action).n;
  return {db, env, key, call, payment, refund, auditCount};
}

const validTiers = () => [100, 200, 300, 400, 500].map((cents, i) => ({name: 'Tier ' + i, cents}));

async function json(response, code) {
  assert.equal(response.status, code);
  assert.equal(response.headers.get('cache-control'), 'no-store');
  return response.json();
}

test('admin routes fail closed without an exact bearer; public API has no administrative data', async t => {
  const app = fixture(t);
  const entry = app.payment('secret-ledger-ref', {anonymous: true, hideAmount: true});
  const valid = {participant: entry.participant, nickname: 'Changed', hidden: true};
  for (const [authorization, noAuth] of [[null, true], [app.key, false], ['Bearer bad', false], ['Basic ' + app.key, false]]) {
    const headers = authorization === null ? {} : {authorization};
    for (const [url, body] of [['/admin/ledger', undefined], ['/admin/provider-events', undefined], ['/admin/moderate', valid], ['/admin/tiers', validTiers()]]) {
      const reply = await app.call(url, body, {headers, noAuth});
      assert.deepEqual(await json(reply, 401), {error: 'unauthorized'});
      assert.equal(reply.headers.get('access-control-allow-origin'), null);
    }
  }
  assert.deepEqual(await json(await app.call('/admin/ledger?token=' + app.key, undefined, {noAuth: true}), 401), {error: 'unauthorized'});
  assert.equal(app.auditCount('moderate'), 0);
  assert.equal(app.auditCount('tiers'), 0);
  const publicData = await (await app.call('', undefined, {noAuth: true})).json();
  assert.equal(publicData.leaders[0].name, null);
  assert.equal(publicData.leaders[0].amount, null);
  assert.ok(!JSON.stringify(publicData).includes('secret-ledger-ref'));
  assert.equal(publicData.payments, undefined);
  const response = await app.call('/admin/ledger');
  assert.equal(response.headers.get('access-control-allow-origin'), null);
  assert.equal((await json(response, 200)).payments[0].transaction_id, 'secret-ledger-ref');
  assert.equal((await app.call('/admin/ledger', {}, {})).status, 405);
  assert.equal((await app.call('/admin/whatever')).status, 404);
  app.env.SUPPORTERS = undefined;
  assert.deepEqual(await json(await app.call('/admin/ledger'), 503), {error:'unconfigured'});
  app.env.SUPPORTERS_ADMIN_KEY = undefined;
  assert.equal((await app.call('/admin/ledger')).status, 401);
});

test('legacy ledger keys, explicit fixture filters and independent stable keyset pages', async t => {
  const app = fixture(t);
  const live = app.payment('a');
  const fixturePayment = app.payment('b', {fixture: true});
  app.payment('c');
  app.payment('d', {provider: 'other'});
  app.refund(live, 'refund-live');
  app.refund(fixturePayment, 'refund-fixture');
  let result = await json(await app.call('/admin/ledger?limit=2'), 200);
  assert.equal(result.scope, 'all');
  assert.equal(result.auditScope, 'global');
  assert.equal(result.tiers.length, 5);
  assert.deepEqual(result.payments.map(p => p.transaction_id), ['c', 'b']);
  // 'synthetic' sorts before 'other' in descending order; equal-date rows are
  // disambiguated by provider and transaction, not silently skipped.
  assert.deepEqual(result.refunds.map(r => r.test).sort(), [0, 1]);
  assert.equal(result.pagination.payments.hasMore, true);
  assert.equal(result.pagination.payments.returned, 2);
  assert.equal(result.pagination.refunds.nextCursor, null);
  const cursor = result.pagination.payments.nextCursor;
  app.payment('newer', {timestamp: 1700000020});
  result = await json(await app.call('/admin/ledger?section=payments&limit=2&payments_cursor=' + encodeURIComponent(cursor)), 200);
  assert.deepEqual(result.payments.map(p => p.transaction_id), ['a', 'd']);
  assert.equal(result.pagination.payments.hasMore, false);
  assert.deepEqual(result.refunds, []);
  assert.deepEqual(result.audit, []);
  assert.equal(result.pagination.refunds, undefined);
  const real = await json(await app.call('/admin/ledger?scope=live'), 200);
  assert.ok(real.payments.every(p => p.test === 0));
  assert.ok(real.refunds.every(r => r.test === 0));
  assert.equal(real.payments.length, 4);
  const fake = await json(await app.call('/admin/ledger?scope=test'), 200);
  assert.deepEqual(fake.payments.map(p => p.transaction_id), ['b']);
  assert.deepEqual(fake.refunds.map(p => p.refund_id), ['refund-fixture']);
  assert.ok(fake.audit.some(a => a.action === 'test_payment'));
  assert.deepEqual(fake.audit, real.audit);
  assert.equal(fake.payments[0].proof, undefined);
  assert.equal(fake.payments[0].secret, undefined);
  const refundPage = await json(await app.call('/admin/ledger?section=refunds&limit=1'), 200);
  assert.equal(refundPage.refunds.length, 1);
  const second = await json(await app.call('/admin/ledger?section=refunds&limit=1&refunds_cursor=' + encodeURIComponent(refundPage.pagination.refunds.nextCursor)), 200);
  assert.equal(second.refunds.length, 1);
  assert.notEqual(second.refunds[0].refund_id, refundPage.refunds[0].refund_id);
  assert.equal(second.pagination.refunds.hasMore, false);
  const firstAudit = await json(await app.call('/admin/ledger?section=audit&limit=1'), 200);
  const lastAudit = await json(await app.call('/admin/ledger?section=audit&limit=1&audit_cursor=' + encodeURIComponent(firstAudit.pagination.audit.nextCursor)), 200);
  assert.notEqual(firstAudit.audit[0].id, lastAudit.audit[0].id);
  for (const query of ['scope=foo', 'scope=__proto__', 'limit=1001', 'limit=0', 'limit=1&limit=2', 'section=unknown', 'payments_cursor=%5B%5D', 'scope=test&payments_cursor=' + encodeURIComponent(cursor)]) {
    assert.equal((await app.call('/admin/ledger?' + query)).status, 400);
  }
});

test('no silent 1000-row truncation; continuation traverses the oldest records', async t => {
  const app = fixture(t);
  for (let index = 0; index < 1004; index++) app.payment(`row-${String(index).padStart(4, '0')}`);
  const first = await json(await app.call('/admin/ledger?section=payments'), 200);
  assert.equal(first.payments.length, 1000);
  assert.equal(first.pagination.payments.hasMore, true);
  const last = await json(await app.call('/admin/ledger?section=payments&payments_cursor=' + encodeURIComponent(first.pagination.payments.nextCursor)), 200);
  assert.equal(last.payments.length, 4);
  assert.equal(last.pagination.payments.hasMore, false);
  assert.equal(new Set([...first.payments, ...last.payments].map(p => p.transaction_id)).size, 1004);
});

test('moderation is known-participant-only, atomic, idempotent and can clear a nickname without changing privacy', async t => {
  const app = fixture(t);
  const entry = app.payment('donation', {anonymous: true, hideAmount: true});
  const input = {participant: entry.participant, nickname: '  Moderated  ', hidden: true};
  assert.deepEqual(await json(await app.call('/admin/moderate', {...input, participant: randomUUID()}), 404), {error:'participant_not_found'});
  assert.equal(app.auditCount('moderate'), 0);
  assert.equal(app.db.prepare('SELECT COUNT(*) AS n FROM support_moderation').get().n, 0);
  // A failure that occurs after audit insertion must roll the audit back too.
  app.db.exec("CREATE TRIGGER abort_mod BEFORE INSERT ON support_moderation BEGIN SELECT RAISE(ABORT,'private DB details'); END;");
  assert.deepEqual(await json(await app.call('/admin/moderate', input), 503), {error:'temporarily_unavailable'});
  assert.equal(app.auditCount('moderate'), 0);
  app.db.exec('DROP TRIGGER abort_mod');
  assert.deepEqual(await json(await app.call('/admin/moderate', input), 200), {ok:true,changed:true});
  assert.deepEqual(await json(await app.call('/admin/moderate', input), 200), {ok:true,changed:false});
  assert.equal(app.auditCount('moderate'), 1);
  assert.equal(app.db.prepare('SELECT nickname FROM support_moderation').get().nickname, 'Moderated');
  assert.equal((await json(await app.call('/admin/ledger'), 200)).payments[0].hidden, 1);
  assert.equal((await (await app.call('')).json()).count, 0);
  assert.equal((await app.call('/admin/moderate', {...input, nickname: 'bad\u202ealias'})).status, 400);
  assert.equal((await app.call('/admin/moderate', {...input, nickname: undefined})).status, 400);
  assert.deepEqual(await json(await app.call('/admin/moderate', {...input, nickname: null, hidden: false}), 200), {ok:true,changed:true});
  assert.equal(app.auditCount('moderate'), 2);
  const publicData = await (await app.call('')).json();
  assert.equal(publicData.count, 1);
  assert.equal(publicData.leaders[0].name, null);
  assert.equal(publicData.leaders[0].amount, null);
});

test('tier updates are sanitized, transactionally audited, and retry-safe; invalid requests do not mutate', async t => {
  const app = fixture(t);
  const valid = validTiers();
  const invalid = [null, {}, valid.slice(0, 4), valid.map((entry, i) => i ? entry : null),
    valid.map((entry, i) => i ? entry : {...entry, cents: 201}),
    valid.map((entry, i) => i ? entry : {...entry, name: ' tier 1 '}),
    valid.map((entry, i) => i ? entry : {...entry, name: 'x\x7f'}),
    valid.map((entry, i) => i ? entry : {...entry, cents: 1.1})];
  for (const body of invalid) assert.equal((await app.call('/admin/tiers', body)).status, 400);
  assert.equal((await app.call('/admin/tiers', '{', {raw: true})).status, 400);
  assert.equal((await app.call('/admin/tiers', ' '.repeat(12001), {raw: true})).status, 400);
  assert.equal((await app.call('/admin/tiers', valid, {headers: {'content-type':'text/plain'}})).status, 400);
  assert.equal(app.auditCount('tiers'), 0);
  assert.equal(app.db.prepare('SELECT COUNT(*) AS n FROM support_config').get().n, 0);
  app.db.exec("CREATE TRIGGER abort_tier BEFORE INSERT ON support_config BEGIN SELECT RAISE(ABORT,'fixture outage'); END;");
  assert.deepEqual(await json(await app.call('/admin/tiers', valid), 503), {error:'temporarily_unavailable'});
  assert.equal(app.auditCount('tiers'), 0);
  assert.equal(app.db.prepare('SELECT COUNT(*) AS n FROM support_config').get().n, 0);
  app.db.exec('DROP TRIGGER abort_tier');
  const extra = valid.map(({name, cents}) => ({name: ' ' + name, cents, extra: 'must not be stored'}));
  assert.deepEqual(await json(await app.call('/admin/tiers', extra), 200), {ok:true,changed:true});
  assert.deepEqual(JSON.parse(app.db.prepare('SELECT value FROM support_config').get().value), valid);
  assert.deepEqual(await json(await app.call('/admin/tiers', valid), 200), {ok:true,changed:false});
  assert.equal(app.auditCount('tiers'), 1);
  app.db.exec("CREATE TRIGGER abort_audit BEFORE INSERT ON support_audit BEGIN SELECT RAISE(ABORT,'fixture outage'); END;");
  const changed = valid.map(({name, cents}) => ({name, cents: cents + 1}));
  assert.equal((await app.call('/admin/tiers', changed)).status, 503);
  assert.deepEqual(JSON.parse(app.db.prepare('SELECT value FROM support_config').get().value), valid);
  app.db.exec('DROP TRIGGER abort_audit');
  app.env.SUPPORTERS.prepare = () => { throw new Error('private SQL error'); };
  assert.deepEqual(await json(await app.call('/admin/ledger'), 503), {error:'temporarily_unavailable'});
});


test('provider report journal is private, read-only, paginated and distinguishes absent migration from no records', async t => {
  const app = fixture(t);
  const absent = await json(await app.call('/admin/provider-events'), 200);
  assert.equal(absent.available, false);
  assert.deepEqual(absent.providerEvents, []);
  assert.equal(absent.requiresReconciliation, true);
  // Same column contract as the independent append-only provider migration.
  app.db.exec(`CREATE TABLE support_provider_events (
    provider TEXT, event_id TEXT, transaction_id TEXT, kind TEXT, status TEXT,
    amount_minor INTEGER, currency TEXT, provider_at INTEGER, received_at INTEGER,
    PRIMARY KEY(provider,event_id))`);
  assert.equal((await json(await app.call('/admin/provider-events'), 200)).available, true);
  const add = app.db.prepare("INSERT INTO support_provider_events VALUES(?,?,?,'payment_reported','approved',100,'UAH',NULL,1700000040)");
  add.run('wayforpay','event-2','fixture-event-2');
  add.run('wayforpay','event-1','fixture-event-1');
  add.run('kofi','event-1','fixture-other');
  const first = await json(await app.call('/admin/provider-events?limit=1'), 200);
  assert.equal(first.providerEvents[0].transaction_id, 'fixture-event-2');
  assert.equal(first.providerEvents[0].provider_at, null);
  assert.equal(first.pagination.hasMore, true);
  assert.equal(first.requiresReconciliation, true);
  const last = await json(await app.call('/admin/provider-events?limit=2&cursor=' + encodeURIComponent(first.pagination.nextCursor)), 200);
  assert.deepEqual(last.providerEvents.map(event => event.transaction_id), ['fixture-event-1','fixture-other']);
  assert.equal(last.pagination.hasMore, false);
  assert.deepEqual((await json(await app.call('/admin/provider-events?provider=kofi'), 200)).providerEvents.map(x=>x.transaction_id),['fixture-other']);
  assert.equal((await app.call('/admin/provider-events?provider=kofi&cursor=' + encodeURIComponent(first.pagination.nextCursor))).status,400);
  assert.equal((await app.call('/admin/provider-events', {provider:'wayforpay'})).status,405);
  assert.equal((await app.call('/admin/provider-events',undefined,{noAuth:true})).status,401);
  assert.equal((await (await app.call('',undefined,{noAuth:true})).json()).count,0);
  assert.equal(app.db.prepare('SELECT COUNT(*) AS n FROM support_payments').get().n,0);
  assert.equal(app.db.prepare('SELECT COUNT(*) AS n FROM support_provider_events').get().n,3);
});


test('cosmetic profile links require explicit verified consent, real nonanonymous support and exact private admin auth', async t => {
  const app = fixture(t);
  const owner = randomUUID();
  const participant = randomUUID();
  const request = {action:'link',owner,participant,confirm:true,consent:true,profileVerified:true};
  assert.equal((await app.call('/admin/profile-link',request)).status,403);
  app.env.SUPPORTERS_PROFILE_BADGES='1';
  app.db.exec(readFileSync(new URL('./supporters-badges-schema.sql',import.meta.url),'utf8'));
  app.payment('fixture-only',{participant,fixture:true});
  assert.equal((await app.call('/admin/profile-link',request)).status,409);
  assert.equal((await app.call('/admin/profile-link',request,{noAuth:true})).status,401);
  assert.equal((await app.call('/admin/profile-link',request,{headers:{authorization:'Bearer ' + 'f'.repeat(64)}})).status,401);
  app.payment('real-confirmed',{participant});
  for (const field of ['confirm','consent','profileVerified']) assert.equal((await app.call('/admin/profile-link',{...request,[field]:false})).status,400);
  const anonymous=randomUUID(); app.payment('anonymous',{participant:anonymous,anonymous:true});
  assert.equal((await app.call('/admin/profile-link',{...request,participant:anonymous})).status,409);
  app.db.exec("CREATE TRIGGER abort_link BEFORE INSERT ON support_profile_links BEGIN SELECT RAISE(ABORT,'fixture outage'); END;");
  assert.equal((await app.call('/admin/profile-link',request)).status,503);
  assert.equal(app.auditCount('profile_link'),0);
  app.db.exec('DROP TRIGGER abort_link');
  assert.deepEqual(await json(await app.call('/admin/profile-link',request),200),{ok:true,changed:true});
  assert.deepEqual(await json(await app.call('/admin/profile-link',request),200),{ok:true,changed:false});
  assert.equal(app.auditCount('profile_link'),1);
  assert.equal((await app.call('/admin/profile-link',{...request,owner:randomUUID()})).status,409);
  const secondParticipant=randomUUID(); app.payment('second',{participant:secondParticipant});
  assert.equal((await app.call('/admin/profile-link',{...request,participant:secondParticipant})).status,409);
  assert.deepEqual(await json(await app.call('/admin/profile-link',{action:'unlink',owner,participant,confirm:true}),200),{ok:true,changed:true});
  assert.deepEqual(await json(await app.call('/admin/profile-link',{action:'unlink',owner,participant,confirm:true}),200),{ok:true,changed:false});
  assert.equal(app.auditCount('profile_unlink'),1);
  assert.equal(app.db.prepare('SELECT COUNT(*) AS n FROM support_profile_links').get().n,0);
  assert.equal(app.db.prepare('SELECT COUNT(*) AS n FROM support_payments').get().n,4);
});

test('badge bridge accepts only bounded signed directory requests and derives privacy-conscious live ranks with revocation and refunds', async t => {
  const app=fixture(t);
  app.env.SUPPORTERS_PROFILE_BADGES='1'; app.env.NEXORA_AI_GRANT_KEY='c'.repeat(64);
  app.db.exec(readFileSync(new URL('./supporters-badges-schema.sql',import.meta.url),'utf8'));
  const owners=Array.from({length:6},()=>randomUUID());
  const participants=Array.from({length:5},()=>randomUUID());
  const make=(transaction,index,options={})=>app.payment(transaction,{participant:participants[index],...options});
  const primary=[];
  for (let i=0;i<5;i++) primary.push(make(`gold-${i}`,0));
  for (let i=0;i<5;i++) make(`private-${i}`,1,{hideAmount:true});
  make('anon-initial',2); make('mod-initial',3); make('refund-initial',4);
  // This known profile UUID is itself used as an unlinked participant in a
  // real payment. A UUID or matching display name alone is NOT a verified link.
  app.payment('same-uuid-not-linked',{participant:owners[5]});
  for(let i=0;i<participants.length;i++) {
    const reply=await app.call('/admin/profile-link',{action:'link',owner:owners[i],participant:participants[i],confirm:true,consent:true,profileVerified:true});
    assert.equal(reply.status,200);
  }
  make('anonymous-later',2,{anonymous:true});
  assert.equal((await app.call('/admin/moderate',{participant:participants[3],nickname:null,hidden:true})).status,200);
  app.db.prepare('INSERT INTO support_refunds VALUES(?,?,?,?,?)').run('synthetic','full-refund','refund-initial',200,1700000030);
  function signed(values,{expiry=Math.floor(Date.now()/1000)+60,domain='nexora-badges-v1',wire,signatureKey=app.env.NEXORA_AI_GRANT_KEY}={}) {
    const body=JSON.stringify({owners:values});
    const proof=`${domain}.${expiry}.${createHash('sha256').update(body).digest('hex')}`;
    const mac=createHmac('sha256',signatureKey).update(proof).digest('hex');
    return app.call('/profile-badges',wire??body,{raw:true,headers:{authorization:'Bearer '+proof+'.'+mac,'content-type':'application/json'}});
  }
  const expected=[{owner:owners[0],tier:'gold'},{owner:owners[1],tier:'supporter'}];
  assert.deepEqual(await json(await signed(owners),200),{badges:expected});
  assert.equal((await app.call('/profile-badges',{owners})).status,401);
  assert.equal((await signed(owners,{domain:'nexora-google-v1'})).status,401);
  assert.equal((await signed(owners,{expiry:Math.floor(Date.now()/1000)-1})).status,401);
  assert.equal((await signed(owners,{signatureKey:'d'.repeat(64)})).status,401);
  assert.equal((await signed(owners,{wire:JSON.stringify({owners:[owners[5]]})})).status,401);
  assert.equal((await signed([owners[0],owners[0]])).status,400);
  assert.equal((await signed(Array.from({length:51},()=>randomUUID()))).status,400);
  assert.equal((await signed(['not-a-uuid'])).status,400);
  assert.deepEqual(await json(await signed([owners[5]]),200),{badges:[]});
  app.refund(primary[0],'partial-refund');
  assert.deepEqual(await json(await signed([owners[0]]),200),{badges:[{owner:owners[0],tier:'silver'}]});
  assert.equal((await app.call('/admin/profile-link',{action:'unlink',participant:participants[0],owner:owners[0],confirm:true})).status,200);
  assert.deepEqual(await json(await signed([owners[0]]),200),{badges:[]});
  const publicData=await (await app.call('',undefined,{noAuth:true})).json();
  assert.ok(!owners.some(id=>JSON.stringify(publicData).includes(id)));
  app.env.SUPPORTERS_PROFILE_BADGES='0';
  assert.equal((await signed(owners)).status,403);
});
