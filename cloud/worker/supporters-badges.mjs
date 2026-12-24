// Server-only cosmetic projection. A UI badge is never an authorization role.
const encoder = new TextEncoder();
const UUID = /^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/;
const HEX = /^[a-f0-9]{64}$/;
const PROOF = /^Bearer (nexora-badges-v1\.([0-9]{10})\.([a-f0-9]{64}))\.([a-f0-9]{64})$/;
const RANKS = ['supporter', 'silver', 'gold', 'diamond', 'legendary'];
const hex = bytes => [...new Uint8Array(bytes)].map(byte => byte.toString(16).padStart(2,'0')).join('');
const unhex = value => Uint8Array.from(value.match(/../g), byte => parseInt(byte,16));
const identity = value => typeof value === 'string' && UUID.test(value);
const now = () => Math.floor(Date.now()/1000);
const response = (body,status=200) => Response.json(body,{status,headers:{'Cache-Control':'no-store','X-Content-Type-Options':'nosniff'}});
class InvalidRequest extends Error {}

async function wire(request) {
  if (!/^application\/json(?:\s*;|$)/i.test(request.headers.get('content-type') || '') || !request.body) throw new InvalidRequest();
  const limit = 6000, buffer = new Uint8Array(limit), reader = request.body.getReader();
  let offset = 0;
  try {
    for (;;) {
      const {value,done} = await reader.read();
      if (done) break;
      if (offset + value.length > limit) { await reader.cancel(); throw new InvalidRequest(); }
      buffer.set(value,offset); offset += value.length;
    }
    return buffer.subarray(0,offset);
  } catch { throw new InvalidRequest(); }
  finally { reader.releaseLock(); }
}
function decode(bytes) {
  try { return JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes)); }
  catch { throw new InvalidRequest(); }
}
async function authorized(request, bytes, key) {
  const proof = PROOF.exec(request.headers.get('authorization') || '');
  if (!proof || typeof key !== 'string' || !HEX.test(key) || +proof[2] <= now() || +proof[2] > now()+65) return false;
  if (hex(await crypto.subtle.digest('SHA-256',bytes)) !== proof[3]) return false;
  const secret = await crypto.subtle.importKey('raw',encoder.encode(key),{name:'HMAC',hash:'SHA-256'},false,['verify']);
  return crypto.subtle.verify('HMAC',secret,unhex(proof[4]),encoder.encode(proof[1]));
}

// No fixtures, provider inbox events, nickname match, anonymous participants,
// or unlinked identities make a profile eligible. A refund reduces the actual
// amount. Hide-amount privacy also hides the approximate tier threshold.
export async function profileBadges(request, env, {tiers, convertMinor}) {
  if (request.method !== 'POST') return response({error:'method_not_allowed'},405);
  if (env.SUPPORTERS_PROFILE_BADGES !== '1') return response({error:'disabled'},403);
  try {
    const bytes = await wire(request);
    if (!await authorized(request,bytes,env.NEXORA_AI_GRANT_KEY)) return response({error:'unauthorized'},401);
    const data = decode(bytes), owners = data?.owners;
    if (!Array.isArray(owners) || owners.length < 1 || owners.length > 50 || owners.some(value=>!identity(value)) ||
        new Set(owners).size !== owners.length || Object.keys(data).length !== 1) throw new InvalidRequest();
    const db = env.SUPPORTERS;
    if (!db) return response({error:'unconfigured'},503);
    const levels = await tiers(db);
    if (!Array.isArray(levels) || levels.length !== RANKS.length || levels.some((level,index)=>
      !Number.isSafeInteger(level?.cents) || level.cents <= 0 || (index && level.cents <= levels[index-1].cents))) throw Error('invalid tiers');
    const entries = await db.prepare(`SELECT l.owner_id,i.anonymous,i.hide_amount,COALESCE(m.hidden,0) AS hidden,
      p.amount,p.rate_num,p.rate_den,COALESCE((SELECT SUM(r.amount) FROM support_refunds r
        WHERE r.provider=p.provider AND r.transaction_id=p.transaction_id),0) AS refunded
      FROM support_profile_links l JOIN support_intents i ON i.participant=l.participant
      JOIN support_payments p ON p.intent=i.id LEFT JOIN support_moderation m ON m.participant=i.participant
      WHERE i.test=0 AND p.test=0 AND l.owner_id IN (${owners.map(()=>'?').join(',')}) LIMIT 10001`)
      .bind(...owners).all();
    // Never silently calculate a wrong rank from a truncated ledger.
    if (entries.success === false || !Array.isArray(entries.results) || entries.results.length > 10000) throw Error('unavailable');
    const people = new Map();
    for (const row of entries.results) {
      const person = people.get(row.owner_id) ?? {total:0,hidden:false,hideAmount:false};
      person.hidden ||= Boolean(row.anonymous || row.hidden);
      person.hideAmount ||= Boolean(row.hide_amount);
      if (!Number.isSafeInteger(row.amount) || !Number.isSafeInteger(row.refunded) || row.refunded < 0 || row.refunded > row.amount) throw Error('invalid ledger');
      person.total += convertMinor(row.amount-row.refunded,row.rate_num,row.rate_den);
      if (!Number.isSafeInteger(person.total)) throw Error('overflow');
      people.set(row.owner_id,person);
    }
    const badges=[];
    for (const owner of owners) {
      const person = people.get(owner);
      if (!person || person.hidden || person.total <= 0) continue;
      let tier = RANKS[0];
      if (!person.hideAmount) levels.forEach((level,index)=>{if (person.total >= level.cents) tier=RANKS[index];});
      badges.push({owner,tier});
    }
    return response({badges});
  } catch(error) {
    if (error instanceof InvalidRequest) return response({error:'invalid_request'},400);
    return response({error:'temporarily_unavailable'},503);
  }
}

const eligible = `EXISTS(SELECT 1 FROM support_intents i JOIN support_payments p ON p.intent=i.id
  WHERE i.participant=? AND i.test=0 AND p.test=0 AND i.anonymous=0 AND p.amount>COALESCE((SELECT SUM(r.amount)
    FROM support_refunds r WHERE r.provider=p.provider AND r.transaction_id=p.transaction_id),0))
  AND NOT EXISTS(SELECT 1 FROM support_intents i JOIN support_payments p ON p.intent=i.id
    WHERE i.participant=? AND i.test=0 AND p.test=0 AND i.anonymous=1)
  AND NOT EXISTS(SELECT 1 FROM support_moderation WHERE participant=? AND hidden=1)`;

// Invoked only after the existing private admin Bearer authorization. Linkage
// is a separately confirmed administrative action with explicit visibility
// consent. It cannot create/modify payments or authorize a user.
export async function profileLink(request, env) {
  if (request.method !== 'POST') return response({error:'method_not_allowed'},405);
  if (env.SUPPORTERS_PROFILE_BADGES !== '1') return response({error:'disabled'},403);
  try {
    const data = decode(await wire(request));
    if (!data || !identity(data.participant) || !identity(data.owner) || data.confirm !== true ||
        !['link','unlink'].includes(data.action) || (data.action==='link' && (data.profileVerified!==true || data.consent!==true))) throw new InvalidRequest();
    const {participant, owner} = data;
    const db=env.SUPPORTERS, subject=JSON.stringify({participant,owner});
    if (!db) return response({error:'unconfigured'},503);
    let results;
    if (data.action==='unlink') {
      results=await db.batch([
        db.prepare(`INSERT INTO support_audit(id,action,subject,created_at) SELECT ?,'profile_unlink',?,?
          WHERE EXISTS(SELECT 1 FROM support_profile_links WHERE participant=? AND owner_id=?)`)
          .bind(crypto.randomUUID(),subject,now(),participant,owner),
        db.prepare('DELETE FROM support_profile_links WHERE participant=? AND owner_id=?').bind(participant,owner),
      ]);
    } else {
      const args=[participant,participant,participant];
      const empty='NOT EXISTS(SELECT 1 FROM support_profile_links WHERE participant=? OR owner_id=?)';
      results=await db.batch([
        db.prepare(`SELECT (${eligible}) AS eligible,
          EXISTS(SELECT 1 FROM support_profile_links WHERE participant=? AND owner_id=?) AS exact,
          NOT (${empty}) AS occupied`).bind(...args,participant,owner,participant,owner),
        db.prepare(`INSERT INTO support_audit(id,action,subject,created_at) SELECT ?,'profile_link',?,?
          WHERE (${eligible}) AND ${empty}`).bind(crypto.randomUUID(),subject,now(),...args,participant,owner),
        db.prepare(`INSERT INTO support_profile_links(participant,owner_id,linked_at) SELECT ?,?,?
          WHERE (${eligible}) AND ${empty}`).bind(participant,owner,now(),...args,participant,owner),
      ]);
    }
    if (!Array.isArray(results) || results.length !== (data.action==='link'?3:2) || results.some(r=>r.success!==true)) throw Error('transaction unavailable');
    if (data.action==='link') {
      const state=results[0].results?.[0];
      if (!state || state.eligible!==1) return response({error:'not_eligible'},409);
      if (state.occupied===1 && state.exact!==1) return response({error:'profile_link_conflict'},409);
    }
    return response({ok:true,changed:results.at(-1).meta?.changes>0});
  } catch(error) {
    if (error instanceof InvalidRequest) return response({error:'invalid_request'},400);
    return response({error:'temporarily_unavailable'},503);
  }
}
