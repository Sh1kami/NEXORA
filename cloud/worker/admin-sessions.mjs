// Optional private-console read-only session. No public client receives this
// token from the admin-panel status query, and nothing is enabled by default.
const encoder = new TextEncoder();
const identity = /^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/;
const digest = /^[a-f0-9]{64}$/;
const sessionPattern = /^(nexora-admin-v1\.(supporters-read)\.([0-9]{10})\.([0-9]{10})\.([a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}))\.([a-f0-9]{64})$/;
const ttl = 120;
const unhex = text => Uint8Array.from(text.match(/../g), part => Number.parseInt(part, 16));

export async function verifyAdminSession(token, env, now = Math.floor(Date.now()/1000)) {
  const owner = env.NEXORA_ADMIN_PROFILE_ID;
  const subject = env.NEXORA_ADMIN_GOOGLE_SUBJECT_HASH;
  const key = env.NEXORA_ADMIN_SESSION_KEY;
  if (env.NEXORA_ADMIN_PANEL_ENABLED !== '1' || env.NEXORA_ADMIN_SESSION_ENABLED !== '1' ||
      typeof owner !== 'string' || !identity.test(owner) ||
      typeof subject !== 'string' || !digest.test(subject) ||
      typeof key !== 'string' || !digest.test(key) ||
      key === env.NEXORA_AI_GRANT_KEY || key === env.SUPPORTERS_ADMIN_KEY ||
      typeof token !== 'string') return null;
  const fields = sessionPattern.exec(token);
  if (!fields) return null;
  const [, proof, scope, issuedText, expiresText, id, mac] = fields;
  const issued = +issuedText, expires = +expiresText;
  if (issued > now + 5 || expires <= now || expires <= issued || expires - issued > ttl) return null;
  // Both identities are private configuration, not client claims. Changing
  // any one of owner UUID, Google subject, key or enable flags revokes all
  // old sessions, regardless of whether a token was previously admitted.
  const signingKey = await crypto.subtle.importKey('raw', encoder.encode(key),
    {name: 'HMAC', hash: 'SHA-256'}, false, ['verify']);
  const valid = await crypto.subtle.verify('HMAC', signingKey, unhex(mac),
    encoder.encode([proof, owner, subject].join('.')));
  return valid ? {id, scope, issued, expires} : null;
}

export function permitsAdminSession(session, path) {
  return session.scope === 'supporters-read' &&
    ['/supporters/admin/ledger','/supporters/admin/provider-events','/supporters/admin/session/revoke'].includes(path);
}

// A single guarded statement operates against D1's primary database. The
// insert trigger records a successful first use atomically. Re-use never
// changes scope, time boundaries or revocation status. A missing migration,
// failed audit insert or D1 outage is a hard failure, never auth fallback.
export async function admitAdminSession(db, session, now = Math.floor(Date.now()/1000)) {
  if (session.expires <= now) return false;
  const row = await db.prepare(`
    INSERT INTO support_admin_sessions(id,scope,issued_at,expires_at,opened_at)
    VALUES(?1,?2,?3,?4,?5)
    ON CONFLICT(id) DO UPDATE SET id=excluded.id
    WHERE support_admin_sessions.scope=excluded.scope
      AND support_admin_sessions.issued_at=excluded.issued_at
      AND support_admin_sessions.expires_at=excluded.expires_at
      AND support_admin_sessions.revoked_at IS NULL
      AND support_admin_sessions.expires_at>?5
    RETURNING id`).bind(session.id,session.scope,session.issued,session.expires,now).first();
  return row?.id === session.id;
}

export async function revokeAdminSession(db, session, now = Math.floor(Date.now()/1000)) {
  const row = await db.prepare(`
    UPDATE support_admin_sessions SET revoked_at=max(opened_at,?2)
    WHERE id=?1 AND revoked_at IS NULL AND expires_at>?2
    RETURNING id`).bind(session.id,now).first();
  return row?.id === session.id;
}
