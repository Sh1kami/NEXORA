import {DatabaseSync} from 'node:sqlite';
import {readFileSync} from 'node:fs';
import {createHmac, randomUUID} from 'node:crypto';
import assert from 'node:assert/strict';
import test from 'node:test';
import worker from './index.mjs';

function fixture(t,{migration=true}={}) {
  const db=new DatabaseSync(':memory:');
  db.exec(readFileSync(new URL('./supporters-schema.sql',import.meta.url),'utf8'));
  const migrate=()=>db.exec(readFileSync(new URL('./admin-sessions-schema.sql',import.meta.url),'utf8'));
  if(migration)migrate();
  t.after(()=>db.close());
  const env={
    NEXORA_ADMIN_PROFILE_ID:randomUUID(),
    NEXORA_ADMIN_GOOGLE_SUBJECT_HASH:'1'.repeat(64),
    NEXORA_ADMIN_SESSION_KEY:'a'.repeat(64),
    NEXORA_ADMIN_PANEL_ENABLED:'1',
    NEXORA_ADMIN_SESSION_ENABLED:'1',
    NEXORA_AI_GRANT_KEY:'b'.repeat(64),
    SUPPORTERS_ADMIN_KEY:'c'.repeat(64),
    SUPPORTERS:{
      prepare(sql){
        const statement=(args=[])=>({
          bind:(...values)=>statement(values),
          first:async()=>db.prepare(sql).get(...args),
          all:async()=>({success:true,results:db.prepare(sql).all(...args)}),
          run:async()=>({success:true,meta:db.prepare(sql).run(...args)})
        });
        return statement();
      }
    }
  };
  // The actual worker entry point, with only synthetic SQLite rows.
  const call=(path,token,method='GET',body)=>worker.fetch(new Request('https://admin-fixture.example'+path,{
    method,headers:{...(token?{Authorization:'Bearer '+token}:{}),...(body===undefined?{}:{'Content-Type':'application/json'})},
    ...(body===undefined?{}:{body:JSON.stringify(body)})
  }),env);
  function sign(overrides={}) {
    const now=Math.floor(Date.now()/1000);
    const {id,scope,iat,exp,owner,subject,key}={
      id:randomUUID(),scope:'supporters-read',iat:now,exp:now+120,
      owner:env.NEXORA_ADMIN_PROFILE_ID,subject:env.NEXORA_ADMIN_GOOGLE_SUBJECT_HASH,
      key:env.NEXORA_ADMIN_SESSION_KEY,...overrides
    };
    const proof=['nexora-admin-v1',scope,iat,exp,id].join('.');
    const mac=createHmac('sha256',key).update([proof,owner,subject].join('.')).digest('hex');
    return proof+'.'+mac;
  }
  const count=action=>db.prepare('SELECT count(*) AS n FROM support_audit WHERE action=?').get(action).n;
  return {db,env,call,sign,count,migrate};
}
const ledger='/supporters/admin/ledger';
const revoke='/supporters/admin/session/revoke';

test('google console session defaults off, legacy admin remains compatible, missing audit schema fails closed',async t=>{
  const app=fixture(t,{migration:false});
  const token=app.sign();
  delete app.env.NEXORA_ADMIN_SESSION_ENABLED;
  assert.equal((await app.call(ledger,token)).status,401);
  assert.equal((await app.call(ledger,app.env.SUPPORTERS_ADMIN_KEY)).status,200);
  app.env.NEXORA_ADMIN_SESSION_ENABLED='1';
  assert.equal((await app.call(ledger,token)).status,503); // no unaudited access
  app.migrate();
  const response=await app.call(ledger,token);
  assert.equal(response.status,200);
  assert.equal(response.headers.get('cache-control'),'no-store');
  assert.equal(response.headers.get('access-control-allow-origin'),null);
  assert.equal(app.count('google_admin_session_open'),1);
  assert.equal((await app.call(ledger,token)).status,200);
  assert.equal(app.count('google_admin_session_open'),1);
  const content=await response.json();
  for(const value of [token,app.env.NEXORA_ADMIN_PROFILE_ID,app.env.NEXORA_ADMIN_GOOGLE_SUBJECT_HASH,app.env.NEXORA_ADMIN_SESSION_KEY]){
    assert.ok(!JSON.stringify(content).includes(value));
  }
});

test('wrong subject, profile, key, scope, time and malformed credentials never read ledger',async t=>{
  const app=fixture(t);
  const now=Math.floor(Date.now()/1000);
  const tokens=[
    app.sign({owner:randomUUID()}),
    app.sign({subject:'9'.repeat(64)}),
    app.sign({key:'9'.repeat(64)}),
    app.sign({scope:'supporters-write'}),
    app.sign({iat:now-120,exp:now-1}),
    app.sign({iat:now+60,exp:now+120}),
    app.sign({iat:now,exp:now+121}),
    app.sign({iat:now,exp:now}),
    app.sign({id:'not-a-uuid'}),
    app.sign()+'.tampered',
    'ordinary-google-token','nexora-ai-v1.fake','nexora-badges-v1.fake'
  ];
  for(const token of tokens)assert.equal((await app.call(ledger,token)).status,401);
  assert.equal((await app.call(ledger+'?token='+encodeURIComponent(app.sign()),null)).status,401);
  assert.equal(app.count('google_admin_session_open'),0);
  const token=app.sign();
  assert.equal((await app.call(ledger,token)).status,200);
  const subject=app.env.NEXORA_ADMIN_GOOGLE_SUBJECT_HASH;
  app.env.NEXORA_ADMIN_GOOGLE_SUBJECT_HASH='2'.repeat(64);
  assert.equal((await app.call(ledger,token)).status,401);
  app.env.NEXORA_ADMIN_GOOGLE_SUBJECT_HASH=subject;
  app.env.NEXORA_ADMIN_PROFILE_ID=randomUUID();
  assert.equal((await app.call(ledger,token)).status,401);
  const newToken=app.sign();
  app.env.NEXORA_ADMIN_PANEL_ENABLED='0';
  assert.equal((await app.call(ledger,newToken)).status,401);
  app.env.NEXORA_ADMIN_PANEL_ENABLED='1';
  app.env.NEXORA_ADMIN_SESSION_KEY=app.env.NEXORA_AI_GRANT_KEY;
  assert.equal((await app.call(ledger,app.sign())).status,401);
  app.env.NEXORA_ADMIN_SESSION_KEY=app.env.SUPPORTERS_ADMIN_KEY;
  assert.equal((await app.call(ledger,app.sign())).status,401);
  // Only the separate old private key still grants its legacy capability.
  assert.equal((await app.call(ledger,app.env.SUPPORTERS_ADMIN_KEY)).status,200);
});

test('google session cannot mutate payments/moderation/config/profile links or use other service routes',async t=>{
  const app=fixture(t),token=app.sign();
  for(const path of ['tiers','moderate','profile-link','whatever']){
    assert.equal((await app.call('/supporters/admin/'+path,token,'POST',{})).status,403);
  }
  for(const path of ['/supporters/admin/reconcile-payment','/supporters/admin/reconcile-refund','/supporters/test/intent','/ask']){
    assert.ok((await app.call(path,token,'POST',{})).status>=400);
  }
  assert.equal((await app.call(ledger,token,'POST',{})).status,405);
  assert.equal(app.count('google_admin_session_open'),0);
  assert.equal(app.db.prepare('SELECT count(*) AS n FROM support_config').get().n,0);
  assert.equal(app.db.prepare('SELECT count(*) AS n FROM support_moderation').get().n,0);
  assert.equal((await app.call(ledger,token)).status,200);
  assert.equal((await app.call('/supporters/admin/provider-events',token)).status,200);
});

test('explicit self-revocation blocks replay; audit is atomic and contains only session identifier',async t=>{
  const app=fixture(t),token=app.sign(),other=app.sign();
  assert.equal((await app.call(ledger,token)).status,200);
  assert.equal((await app.call(revoke+'?id='+randomUUID(),token,'POST')).status,400);
  assert.equal((await app.call(revoke,token,'POST',{token:other})).status,400);
  assert.equal((await app.call(revoke,token,'POST')).status,200);
  assert.equal((await app.call(revoke,token,'POST')).status,401);
  assert.equal((await app.call(ledger,token)).status,401);
  assert.equal((await app.call('/supporters/admin/provider-events',token)).status,401);
  assert.equal(app.count('google_admin_session_open'),1);
  assert.equal(app.count('google_admin_session_revoke'),1);
  assert.equal((await app.call(ledger,other)).status,200);
  assert.equal((await app.call(revoke,app.env.SUPPORTERS_ADMIN_KEY,'POST')).status,404);
  const audit=app.db.prepare('SELECT action,subject FROM support_audit').all();
  assert.ok(audit.every(row=>/^session:[a-f0-9-]+$/.test(row.subject)));
  for(const value of [token,other,app.env.NEXORA_ADMIN_PROFILE_ID,app.env.NEXORA_ADMIN_GOOGLE_SUBJECT_HASH,app.env.NEXORA_ADMIN_SESSION_KEY]){
    assert.ok(!JSON.stringify(audit).includes(value));
  }
});

test('audit write failure prevents opening (and no audit failure silently revokes)',async t=>{
  const app=fixture(t),token=app.sign();
  app.db.exec("CREATE TRIGGER simulate_failure BEFORE INSERT ON support_audit WHEN NEW.action='google_admin_session_open' BEGIN SELECT RAISE(ABORT,'test failure'); END;");
  assert.equal((await app.call(ledger,token)).status,503);
  assert.equal(app.db.prepare('SELECT count(*) AS n FROM support_admin_sessions').get().n,0);
  app.db.exec('DROP TRIGGER simulate_failure');
  assert.equal((await app.call(ledger,token)).status,200);
  app.db.exec("CREATE TRIGGER simulate_failure BEFORE INSERT ON support_audit WHEN NEW.action='google_admin_session_revoke' BEGIN SELECT RAISE(ABORT,'test failure'); END;");
  assert.equal((await app.call(revoke,token,'POST')).status,503);
  assert.equal(app.db.prepare('SELECT revoked_at FROM support_admin_sessions').get().revoked_at,null);
  app.db.exec('DROP TRIGGER simulate_failure');
  assert.equal((await app.call(revoke,token,'POST')).status,200);
  assert.equal((await app.call(ledger,token)).status,401);
});
