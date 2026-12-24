import {verifyAdminSession, permitsAdminSession, admitAdminSession, revokeAdminSession} from './admin-sessions.mjs';
import {profileLink} from './supporters-badges.mjs';
// Private server-side admin routes. No administrative credentials or data belong
// in the public desktop or website bundles. All writes leave an atomic audit row.
const MAX_BODY = 12_000;
const MAX_PAGE = 1000;
const sections = ['payments', 'refunds', 'audit'];
const scopes = {all: 2, live: 0, test: 1};
const identity = value => typeof value === 'string' && /^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(value);
const integer = (value, min, max) => Number.isSafeInteger(value) && value >= min && value <= max;
const timestamp = () => Math.floor(Date.now() / 1000);
const ref = value => typeof value === 'string' && value.length > 0 && value.length <= 200 && !/[\p{Cc}]/u.test(value);
class InvalidRequest extends Error {}

function response(data, status = 200, headers = {}) {
  return Response.json(data, {status, headers: {
    'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff', ...headers,
  }});
}

function name(value) {
  if (typeof value !== 'string') return null;
  const normalized = value.trim();
  return normalized && [...normalized].length <= 40 && !/[<>\p{Cc}\u202a-\u202e\u2066-\u2069]/u.test(normalized)
    ? normalized : null;
}

async function readBody(request) {
  if (!/^application\/json(?:\s*;|$)/i.test(request.headers.get('content-type') || '') || !request.body) {
    throw new InvalidRequest('invalid_request');
  }
  const reader = request.body.getReader();
  const bytes = new Uint8Array(MAX_BODY);
  let used = 0;
  try {
    for (;;) {
      const {done, value} = await reader.read();
      if (done) break;
      if (used + value.length > bytes.length) {
        await reader.cancel();
        throw new InvalidRequest('invalid_request');
      }
      bytes.set(value, used);
      used += value.length;
    }
    return JSON.parse(new TextDecoder('utf-8', {fatal: true}).decode(bytes.subarray(0, used)));
  } catch {
    throw new InvalidRequest('invalid_request');
  } finally {
    reader.releaseLock();
  }
}

function searchOptions(url) {
  const params = url.searchParams;
  const allowed = new Set(['scope', 'section', 'limit', ...sections.map(s => `${s}_cursor`)]);
  for (const key of params.keys()) {
    if (!allowed.has(key) || params.getAll(key).length !== 1) throw new InvalidRequest('invalid_query');
  }
  const scope = params.get('scope') ?? 'all';
  const section = params.get('section') ?? 'all';
  const rawLimit = params.get('limit') ?? String(MAX_PAGE);
  if (!Object.hasOwn(scopes, scope) || !['all', ...sections].includes(section) ||
      !/^[1-9][0-9]{0,3}$/.test(rawLimit) || +rawLimit > MAX_PAGE) throw new InvalidRequest('invalid_query');
  const cursor = {};
  for (const kind of sections) {
    const raw = params.get(`${kind}_cursor`);
    if (raw === null) continue;
    if ((section !== 'all' && section !== kind) || raw.length > 1000) throw new InvalidRequest('invalid_cursor');
    let value;
    try { value = JSON.parse(raw); } catch { throw new InvalidRequest('invalid_cursor'); }
    // Scope binding prevents accidentally continuing a test page against live data.
    const size = kind === 'audit' ? 4 : 5;
    if (!Array.isArray(value) || value.length !== size || value[0] !== kind || value[1] !== scope ||
        !integer(value[2], 0, Number.MAX_SAFE_INTEGER) || !value.slice(3).every(ref)) throw new InvalidRequest('invalid_cursor');
    cursor[kind] = value.slice(2);
  }
  return {scope, section, limit: +rawLimit, cursor};
}

function page(rows, kind, {scope, limit}) {
  const data = rows.slice(0, limit);
  const last = data.at(-1);
  const more = rows.length > limit;
  const key = !more ? null : kind === 'payments' ? [last.paid_at, last.provider, last.transaction_id]
    : kind === 'refunds' ? [last.refunded_at, last.provider, last.refund_id] : [last.created_at, last.id];
  return {data, page: {returned: data.length, hasMore: more,
    nextCursor: key === null ? null : JSON.stringify([kind, scope, ...key])}};
}

async function ledger(db, url, tiers) {
  const options = searchOptions(url);
  const {scope, section, limit, cursor} = options;
  const selected = section === 'all' ? sections : [section];
  const filter = scopes[scope];
  const queries = {
    payments: () => db.prepare(`SELECT p.provider,p.transaction_id,p.intent,p.paid_at,p.amount,p.currency,
      p.rate_num,p.rate_den,p.rate_source,p.usd_cents,p.fee_minor,p.net_minor,p.test,
      i.participant,i.nickname,i.anonymous,i.hide_amount,m.nickname AS moderated_name,COALESCE(m.hidden,0) AS hidden
      FROM support_payments p JOIN support_intents i ON i.id=p.intent
      LEFT JOIN support_moderation m ON m.participant=i.participant
      WHERE (?=2 OR p.test=?) ${cursor.payments ? 'AND (p.paid_at,p.provider,p.transaction_id)<(?,?,?)' : ''}
      ORDER BY p.paid_at DESC,p.provider DESC,p.transaction_id DESC LIMIT ?`)
      .bind(filter, filter, ...(cursor.payments || []), limit + 1),
    refunds: () => db.prepare(`SELECT r.provider,r.refund_id,r.transaction_id,r.amount,r.refunded_at,p.test,p.currency
      FROM support_refunds r JOIN support_payments p ON p.provider=r.provider AND p.transaction_id=r.transaction_id
      WHERE (?=2 OR p.test=?) ${cursor.refunds ? 'AND (r.refunded_at,r.provider,r.refund_id)<(?,?,?)' : ''}
      ORDER BY r.refunded_at DESC,r.provider DESC,r.refund_id DESC LIMIT ?`)
      .bind(filter, filter, ...(cursor.refunds || []), limit + 1),
    // Configuration and moderation are global, so audit remains global even
    // when the payment/refund view is filtered to live or fixture records.
    audit: () => db.prepare(`SELECT id,action,subject,created_at FROM support_audit
      ${cursor.audit ? 'WHERE (created_at,id)<(?,?)' : ''} ORDER BY created_at DESC,id DESC LIMIT ?`)
      .bind(...(cursor.audit || []), limit + 1),
  };
  const data = {payments: [], refunds: [], audit: [], tiers: await tiers(db), scope, auditScope: 'global', pagination: {}};
  for (const kind of selected) {
    const result = await queries[kind]().all();
    if (result.success === false || !Array.isArray(result.results)) throw new Error('ledger unavailable');
    const paged = page(result.results, kind, options);
    data[kind] = paged.data;
    data.pagination[kind] = paged.page;
  }
  return response(data);
}

async function providerEvents(db, url) {
  const params = url.searchParams;
  const allowed = new Set(['provider', 'limit', 'cursor']);
  for (const key of params.keys()) {
    if (!allowed.has(key) || params.getAll(key).length !== 1) throw new InvalidRequest('invalid_query');
  }
  const provider = params.get('provider') ?? 'all';
  const rawLimit = params.get('limit') ?? '100';
  if (!['all', 'wayforpay', 'kofi'].includes(provider) ||
      !/^[1-9][0-9]{0,3}$/.test(rawLimit) || +rawLimit > MAX_PAGE) throw new InvalidRequest('invalid_query');
  let cursor = null;
  const rawCursor = params.get('cursor');
  if (rawCursor !== null) {
    if (rawCursor.length > 1000) throw new InvalidRequest('invalid_cursor');
    try { cursor = JSON.parse(rawCursor); } catch { throw new InvalidRequest('invalid_cursor'); }
    if (!Array.isArray(cursor) || cursor.length !== 4 || cursor[0] !== provider ||
        !integer(cursor[1], 0, Number.MAX_SAFE_INTEGER) || !['wayforpay','kofi'].includes(cursor[2]) ||
        (provider !== 'all' && cursor[2] !== provider) || !ref(cursor[3])) throw new InvalidRequest('invalid_cursor');
  }
  const base = {provider, providerEvents: [], requiresReconciliation: true,
    pagination: {returned: 0, hasMore: false, nextCursor: null}};
  // The admin code may be deployed before the independent provider migration.
  // Missing table is explicitly distinguished from an empty, available ledger.
  const table = await db.prepare("SELECT name FROM sqlite_schema WHERE type='table' AND name='support_provider_events'").first();
  if (!table) return response({...base, available: false});
  const limit = +rawLimit;
  const result = await db.prepare(`SELECT provider,event_id,transaction_id,kind,status,amount_minor,currency,provider_at,received_at
    FROM support_provider_events WHERE (?='all' OR provider=?)
    ${cursor ? 'AND (received_at,provider,event_id)<(?,?,?)' : ''}
    ORDER BY received_at DESC,provider DESC,event_id DESC LIMIT ?`)
    .bind(provider, provider, ...(cursor?.slice(1) || []), limit + 1).all();
  if (result.success === false || !Array.isArray(result.results)) throw new Error('provider ledger unavailable');
  const data = result.results.slice(0, limit);
  const more = result.results.length > limit;
  const last = data.at(-1);
  return response({...base, available: true, providerEvents: data, pagination: {returned: data.length, hasMore: more,
    nextCursor: more ? JSON.stringify([provider,last.received_at,last.provider,last.event_id]) : null}});
}

function verifyBatch(results, count) {
  if (!Array.isArray(results) || results.length !== count || results.some(r => r.success !== true)) {
    throw new Error('admin transaction unavailable');
  }
}

async function updateTiers(db, request) {
  const input = await readBody(request);
  if (!Array.isArray(input) || input.length !== 5) throw new InvalidRequest('invalid_tiers');
  const levels = input.map(level => ({name: name(level?.name), cents: level?.cents}));
  if (levels.some((level, i) => !level.name || !integer(level.cents, 1, 10_000_000) ||
      (i > 0 && level.cents <= levels[i - 1].cents)) ||
      new Set(levels.map(level => level.name.normalize('NFKC').toLowerCase())).size !== levels.length) {
    throw new InvalidRequest('invalid_tiers');
  }
  const value = JSON.stringify(levels);
  // Both statements succeed or roll back together. A retry with an identical
  // payload is a no-op and does not generate misleading duplicate audit rows.
  const results = await db.batch([
    db.prepare(`INSERT INTO support_audit(id,action,subject,created_at) SELECT ?, 'tiers','supporters',?
      WHERE NOT EXISTS(SELECT 1 FROM support_config WHERE key='tiers' AND value=?)`)
      .bind(crypto.randomUUID(), timestamp(), value),
    db.prepare(`INSERT INTO support_config(key,value) VALUES('tiers',?)
      ON CONFLICT(key) DO UPDATE SET value=excluded.value WHERE support_config.value IS NOT excluded.value`).bind(value),
  ]);
  verifyBatch(results, 2);
  return response({ok: true, changed: results[1].meta?.changes > 0});
}

async function moderate(db, request) {
  const input = await readBody(request);
  if (!input || !identity(input.participant) || typeof input.hidden !== 'boolean' ||
      (input.nickname !== null && !name(input.nickname))) throw new InvalidRequest('invalid_request');
  const participant = input.participant;
  const nickname = input.nickname === null ? null : name(input.nickname);
  const hidden = +input.hidden;
  const results = await db.batch([
    db.prepare('SELECT EXISTS(SELECT 1 FROM support_intents WHERE participant=?) AS known').bind(participant),
    db.prepare(`INSERT INTO support_audit(id,action,subject,created_at) SELECT ?, 'moderate', ?, ?
      WHERE EXISTS(SELECT 1 FROM support_intents WHERE participant=?)
        AND NOT EXISTS(SELECT 1 FROM support_moderation WHERE participant=? AND nickname IS ? AND hidden=?)`)
      .bind(crypto.randomUUID(), participant, timestamp(), participant, participant, nickname, hidden),
    db.prepare(`INSERT INTO support_moderation(participant,nickname,hidden) SELECT ?,?,?
      WHERE EXISTS(SELECT 1 FROM support_intents WHERE participant=?)
      ON CONFLICT(participant) DO UPDATE SET nickname=excluded.nickname,hidden=excluded.hidden
      WHERE support_moderation.nickname IS NOT excluded.nickname OR support_moderation.hidden IS NOT excluded.hidden`)
      .bind(participant, nickname, hidden, participant),
  ]);
  verifyBatch(results, 3);
  if (results[0].results?.[0]?.known !== 1) return response({error: 'participant_not_found'}, 404);
  return response({ok: true, changed: results[2].meta?.changes > 0});
}

export async function supportersAdmin(request, env, {matchesSecret, tiers}) {
  // Two disjoint credential types: the old private operator key (unchanged)
  // and an explicitly enabled, short-lived Google/profile-backed read scope.
  // Neither public-user tokens, cosmetics nor query/body secrets authorize.
  const token = /^Bearer ([^\s,]{1,256})$/i.exec(request.headers.get('authorization') || '')?.[1];
  const url = new URL(request.url);
  const paths = {'/supporters/admin/ledger': 'GET', '/supporters/admin/provider-events': 'GET',
    '/supporters/admin/tiers': 'POST', '/supporters/admin/moderate': 'POST', '/supporters/admin/profile-link': 'POST',
    '/supporters/admin/session/revoke': 'POST'};
  const unauthorized = () => response({error:'unauthorized'},401,{'WWW-Authenticate':'Bearer'});
  try {
    const legacy = Boolean(token && !token.startsWith('nexora-admin-v1.') &&
      await matchesSecret(token,env.SUPPORTERS_ADMIN_KEY));
    const session = !legacy && token ? await verifyAdminSession(token,env) : null;
    if (!legacy && !session) return unauthorized();
    if (session && !permitsAdminSession(session,url.pathname)) return response({error:'insufficient_scope'},403);
    if (legacy && url.pathname==='/supporters/admin/session/revoke') return response({error:'not_found'},404);
    const db = env.SUPPORTERS;
    if (!db) return response({error:'unconfigured'},503);
    if (!Object.hasOwn(paths,url.pathname)) return response({error:'not_found'},404);
    if (request.method!==paths[url.pathname]) return response({error:'method_not_allowed'},405,{Allow:paths[url.pathname]});
    if (session) {
      const revoking=url.pathname==='/supporters/admin/session/revoke';
      if (revoking&&(url.search||request.body)) return response({error:'invalid_request'},400);
      if (!await admitAdminSession(db,session)) return unauthorized();
      if (revoking) return await revokeAdminSession(db,session)?response({ok:true,revoked:true}):unauthorized();
    }
    if (url.pathname === '/supporters/admin/ledger') return await ledger(db, url, tiers);
    if (url.pathname === '/supporters/admin/provider-events') return await providerEvents(db, url);
    if (url.pathname === '/supporters/admin/profile-link') return await profileLink(request, env);
    if (url.pathname === '/supporters/admin/tiers') return await updateTiers(db, request);
    return await moderate(db, request);
  } catch (error) {
    if (error instanceof InvalidRequest) return response({error: error.message}, 400);
    // Never emit a database exception, SQL, record data, or key to the client.
    return response({error: 'temporarily_unavailable'}, 503);
  }
}
