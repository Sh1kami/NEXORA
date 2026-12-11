const API_VERSION = 1;
const MAX_BODY = 160000;
const MAX_BATCH = 100;
const PAGE_SIZE = 30;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const SECRET = /^[a-f0-9]{64}$/;
const PRIVATE_ENTITIES = new Set([
  'accounts', 'transactions', 'goals', 'trades', 'farmSessions',
  'categories', 'achievements', 'settings'
]);

// Run interactively from the Apps Script project bound to the private spreadsheet.
function initialize() {
  const sheet = SpreadsheetApp.getActiveSpreadsheet();
  if (!sheet) throw new Error('Откройте Apps Script из таблицы NEXORA.');
  const properties = PropertiesService.getScriptProperties();
  const existing = properties.getProperty('DATABASE_ID');
  if (existing && existing !== sheet.getId()) throw new Error('Уже привязана другая таблица.');
  const schema = {
    Users: ['nickname_key', 'nickname', 'server', 'owner_id', 'secret_hash'],
    SyncChanges: ['owner_id', 'batch_id', 'digest', 'changes_json'],
    SchemaVersions: ['version']
  };
  for (const [name, header] of Object.entries(schema)) {
    const tab = sheet.getSheetByName(name) || sheet.insertSheet(name);
    if (!tab.getLastRow()) tab.appendRow(header);
    const actual = tab.getRange(1, 1, 1, header.length).getValues()[0];
    if (actual.some((value, index) => value !== header[index])) {
      throw new Error('Несовместимая схема: ' + name);
    }
  }
  const versions = sheet.getSheetByName('SchemaVersions');
  if (versions.getLastRow() === 1) versions.appendRow([1]);
  properties.setProperty('DATABASE_ID', sheet.getId());
}

function doGet() {
  return response_({ ok: true, version: API_VERSION });
}

function doPost(event) {
  try {
    const raw = event && event.postData && event.postData.contents;
    if (!raw || raw.length > MAX_BODY) return response_({ ok: false, error: 'invalid_request' });
    let request;
    try {
      request = JSON.parse(raw);
    } catch (_) {
      return response_({ ok: false, error: 'invalid_request' });
    }
    if (!request || request.version !== API_VERSION) {
      return response_({ ok: false, error: 'api_version' });
    }
    const lock = LockService.getScriptLock();
    if (!lock.tryLock(5000)) return response_({ ok: false, error: 'busy' });
    try {
      const dbId = PropertiesService.getScriptProperties().getProperty('DATABASE_ID');
      if (!dbId) return response_({ ok: false, error: 'not_initialized' });
      const db = SpreadsheetApp.openById(dbId);
      return response_(dispatch_(db, request));
    } finally {
      lock.releaseLock();
    }
  } catch (_) {
    // Avoid logging request content or authentication material.
    return response_({ ok: false, error: 'temporarily_unavailable' });
  }
}

function dispatch_(db, request) {
  const nickname = typeof request.nickname === 'string' ? request.nickname.normalize('NFKC').trim() : '';
  if (!/^[\p{L}\p{N}_ -]{3,32}$/u.test(nickname) || typeof request.secret !== 'string'
      || !SECRET.test(request.secret)) {
    return { ok: false, error: 'invalid_credentials' };
  }
  const nicknameKey = "nick:" + nickname.toLowerCase();
  const users = db.getSheetByName('Users');
  const person = rows_(users, 5).find(row => row[0] === nicknameKey);
  const hash = digest_(request.secret);
  if (request.action === 'register' && !person) {
    const server = request.server;
    if (typeof server !== 'string' || !/^[\p{L}\p{N}][\p{L}\p{N}_ -]{0,63}$/u.test(server)) {
      return { ok: false, error: 'invalid_server' };
    }
    const owner = Utilities.getUuid();
    users.appendRow([nicknameKey, JSON.stringify(nickname), JSON.stringify(server), owner, "sha256:" + hash]);
    SpreadsheetApp.flush();
    return { ok: true, owner, nickname, server };
  }
  if (!person || !equalDigest_("sha256:" + hash, person[4])) {
    return { ok: false, error: request.action === 'register' ? 'nickname_unavailable' : 'unauthorized' };
  }
  const owner = person[3];
  if (request.action === 'register' || request.action === 'authenticate') {
    return { ok: true, owner, nickname: JSON.parse(person[1]), server: JSON.parse(person[2]) };
  }
  const log = db.getSheetByName('SyncChanges');
  if (request.action === 'pull') return pull_(log, owner, request.after);
  if (request.action === 'push') return push_(log, owner, request);
  return { ok: false, error: 'unknown_action' };
}

function push_(log, owner, request) {
  if (typeof request.batch !== 'string' || !UUID.test(request.batch)
      || !Array.isArray(request.changes) || !request.changes.length
      || request.changes.length > MAX_BATCH) {
    return { ok: false, error: 'invalid_batch' };
  }
  const keys = new Set();
  const changes = [];
  for (const item of request.changes) {
    if (!item || !PRIVATE_ENTITIES.has(item.entity) || typeof item.id !== 'string' || !UUID.test(item.id)
        || !Number.isSafeInteger(item.base) || item.base < 0 || typeof item.deleted !== 'boolean'
        || (!item.deleted && (!item.data || Array.isArray(item.data) || typeof item.data !== 'object'))) {
      return { ok: false, error: 'invalid_change' };
    }
    const change = {
      entity: item.entity, id: item.id.toLowerCase(), base: item.base,
      deleted: item.deleted, data: item.deleted ? null : item.data
    };
    const key = change.entity + '/' + change.id;
    if (keys.has(key)) return { ok: false, error: 'duplicate_entity' };
    changes.push(change);
    keys.add(key);
  }
  const payload = JSON.stringify(changes);
  if (payload.length > 45000) return { ok: false, error: 'batch_too_large' };
  const fingerprint = "sha256:" + digest_(payload);
  const batch = request.batch.toLowerCase();
  const latest = new Map();
  const rows = rows_(log, 4);
  for (let offset = 0; offset < rows.length; offset++) {
    const row = rows[offset];
    const revision = offset + 1;
    if (row[0] !== owner) continue;
    if (row[1] === batch) {
      return row[2] === fingerprint
        ? { ok: true, revision }
        : { ok: false, error: 'batch_id_reused' };
    }
    for (const change of JSON.parse(row[3])) {
      const key = change.entity + '/' + change.id;
      if (keys.has(key)) latest.set(key, { ...change, revision });
    }
  }
  const conflicts = [];
  for (const change of changes) {
    const existing = latest.get(change.entity + '/' + change.id);
    if (change.base !== (existing ? existing.revision : 0)) {
      conflicts.push({ proposed: change, existing: existing || null });
    }
  }
  if (conflicts.length) return { ok: false, error: 'conflict', conflicts };
  // The single authoritative row is the entire commit. There are no secondary writes to repair.
  log.appendRow([owner, batch, fingerprint, payload]);
  SpreadsheetApp.flush();
  return { ok: true, revision: rows.length + 1 };
}

function pull_(log, owner, after) {
  if (!Number.isSafeInteger(after) || after < 0) {
    return { ok: false, error: 'invalid_cursor' };
  }
  const last = Math.max(0, log.getLastRow() - 1);
  if (after > last) return { ok: false, error: 'invalid_cursor' };
  const count = Math.min(PAGE_SIZE, last - after);
  const rows = count ? log.getRange(after + 2, 1, count, 4).getValues() : [];
  const batches = [];
  rows.forEach((row, offset) => {
    if (row[0] === owner) {
      batches.push({ revision: after + offset + 1, batch: row[1], changes: JSON.parse(row[3]) });
    }
  });
  const cursor = after + count;
  return { ok: true, cursor, more: cursor < last, batches };
}

function rows_(tab, columns) {
  const count = tab.getLastRow() - 1;
  return count > 0 ? tab.getRange(2, 1, count, columns).getValues() : [];
}

function equalDigest_(a, b) {
  if (typeof b !== 'string' || a.length !== b.length) return false;
  let difference = 0;
  for (let i = 0; i < a.length; i++) difference |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return difference === 0;
}

function digest_(text) {
  return Utilities.computeDigest(Utilities.DigestAlgorithm.SHA_256, text, Utilities.Charset.UTF_8)
    .map(byte => (byte & 255).toString(16).padStart(2, '0')).join('');
}

function response_(result) {
  return ContentService.createTextOutput(JSON.stringify(result)).setMimeType(ContentService.MimeType.JSON);
}
