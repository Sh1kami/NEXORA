const API_VERSION = 1;
const MAX_BODY = 160000;
const MAX_IMAGE_BODY = 1500000;
const MAX_IMAGE_BYTES = 1048576;
const MAX_BATCH = 100;
const PAGE_SIZE = 30;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const SECRET = /^[a-f0-9]{64}$/;
const PRIVATE_ENTITIES = new Set([
  'accounts', 'transactions', 'goals', 'trades', 'farmSessions',
  'categories', 'achievements', 'settings', 'images'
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
    SyncChanges: ['owner_id', 'batch_id', 'digest', 'changes_json', 'committed_at'],
    SchemaVersions: ['version'], PublicProfiles: ['owner_id', 'options_json'],
    Images: ['owner_id', 'media_id', 'file_id', 'sha256']
  };
  for (const [name, header] of Object.entries(schema)) {
    const tab = sheet.getSheetByName(name) || sheet.insertSheet(name);
    if (!tab.getLastRow()) tab.appendRow(header);
    const actual = tab.getRange(1, 1, 1, header.length).getValues()[0];
    if (name === 'SyncChanges' && !actual[4] && header.slice(0, 4).every((value, i) => value === actual[i])) {
      tab.getRange(1, 5, 1, 1).setValue(header[4]);
      actual[4] = header[4];
    }
    if (!header.every((value, index) => value === actual[index])) {
      throw new Error('Несовместимая схема: ' + name);
    }
  }
  const versions = sheet.getSheetByName('SchemaVersions');
  if (versions.getLastRow() === 1) versions.appendRow([1]);
  if (versions.getLastRow() === 2) versions.appendRow([2]);
  properties.setProperty('DATABASE_ID', sheet.getId());
}

function doGet() {
  return response_({ ok: true, version: API_VERSION });
}

function doPost(event) {
  try {
    const raw = event && event.postData && event.postData.contents;
    if (!raw || raw.length > MAX_IMAGE_BODY) return response_({ ok: false, error: 'invalid_request' });
    let request;
    try {
      request = JSON.parse(raw);
    } catch (_) {
      return response_({ ok: false, error: 'invalid_request' });
    }
    if (!request || request.version !== API_VERSION) {
      return response_({ ok: false, error: 'api_version' });
    }
    if (raw.length > MAX_BODY && request.action !== 'image_put') {
      return response_({ ok: false, error: 'invalid_request' });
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
  const allUsers = rows_(users, 5);
  const personOffset = allUsers.findIndex(row => row[0] === nicknameKey);
  const person = allUsers[personOffset];
  const hash = digest_(request.secret);
  if (request.action === 'register' && !person) {
    if (!permit_('registration', 24)) return { ok: false, error: 'quota' };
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
  if (!permit_('account:' + owner, 120)) return { ok: false, error: 'quota' };
  if (request.action === 'register' || request.action === 'authenticate') {
    return { ok: true, owner, nickname: JSON.parse(person[1]), server: JSON.parse(person[2]) };
  }
  if (request.action === 'rotate_key') {
    if (typeof request.next_secret !== 'string' || !SECRET.test(request.next_secret)
        || equalDigest_('sha256:' + digest_(request.next_secret), person[4])) {
      return { ok: false, error: 'invalid_credentials' };
    }
    users.getRange(personOffset + 2, 5, 1, 1).setValue('sha256:' + digest_(request.next_secret));
    SpreadsheetApp.flush();
    return { ok: true, owner };
  }
  if (request.action === 'profile_server') {
    if (typeof request.server !== 'string' || !/^[\p{L}\p{N}][\p{L}\p{N}_ -]{0,63}$/u.test(request.server)) {
      return { ok: false, error: 'invalid_server' };
    }
    users.getRange(personOffset + 2, 3, 1, 1).setValue(JSON.stringify(request.server));
    SpreadsheetApp.flush();
    return { ok: true, owner, server: request.server };
  }
  const log = db.getSheetByName('SyncChanges');
  if (request.action === 'image_put' || request.action === 'image_get') {
    return imageRequest_(db, owner, request);
  }
  if (request.action === 'public_goal_image') return publicGoalImage_(db, allUsers, log, request);
  if (request.action === 'privacy_get') return { ok: true, options: privacy_(db, owner) };
  if (request.action === 'privacy_set') return savePrivacy_(db, owner, request.options);
  if (request.action === 'players' || request.action === 'rankings') {
    return publicDirectory_(db, users, log, owner, request);
  }
  if (request.action === 'pull') return pull_(log, owner, request.after);
  if (request.action === 'push') return push_(log, owner, request);
  return { ok: false, error: 'unknown_action' };
}

// Calls run under the script lock. Cache eviction can reset the counters.
function permit_(scope, limit) {
  const cache = CacheService.getScriptCache();
  const minute = Math.floor(Date.now() / 60000);
  const key = 'request:' + minute + ':' + scope;
  const count = Number(cache.get(key) || 0);
  if (count >= limit) return false;
  cache.put(key, String(count + 1), 120);
  return true;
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
  const stock = new Map();
  const stockBatch = changes.some(isStockEntry_);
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
      if (stockBatch && isStockEntry_(change)) stock.set(change.id, change);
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
  for (const change of changes) {
    if (isStockEntry_(latest.get(change.entity + '/' + change.id))) {
      return { ok: false, error: 'invalid_stock' };
    }
    if (isStockEntry_(change)) stock.set(change.id, change);
  }
  if (stockBatch && !stockBalancesValid_(stock)) return { ok: false, error: 'invalid_stock' };
  // The single authoritative row is the entire commit. There are no secondary writes to repair.
  log.appendRow([owner, batch, fingerprint, payload, Math.floor(Date.now() / 1000)]);
  SpreadsheetApp.flush();
  return { ok: true, revision: rows.length + 1 };
}

function isStockEntry_(entry) {
  return entry?.entity === 'transactions'
    && ((entry.data?.kind === 4 && entry.data.category === 'Товарная партия')
      || (entry.data?.kind === 5 && entry.data.category === 'Продажа из партии'));
}

function stockBalancesValid_(stock) {
  const lots = new Map();
  const entries = [...stock.values()].sort((a, b) => a.data.date - b.data.date
    || (a.id < b.id ? -1 : a.id === b.id ? 0 : 1));
  for (const { data } of entries) {
    if (typeof data.server !== 'string' || !Number.isSafeInteger(data.date)
        || typeof data.comment !== 'string' || data.voided === true) return false;
    let item;
    try { item = JSON.parse(data.comment); } catch (_) { return false; }
    if (!item || typeof item.product !== 'string' || !UUID.test(item.product)) return false;
    const key = JSON.stringify([data.server, item.product]);
    const units = integer_(item.units);
    const amount = integer_(data.amount);
    if (units <= 0n || amount <= 0n) return false;
    if (data.category === 'Товарная партия' && data.kind === 4) {
      if (!lots.has(key)) lots.set(key, []);
      lots.get(key).push({ units, amount, sold: 0n });
    } else if (data.category === 'Продажа из партии' && data.kind === 5) {
      const rate = item.commission_bps;
      const gross = units * integer_(item.price);
      if (!lots.has(key) || !Number.isInteger(rate) || rate < 0 || rate >= 10000
          || gross <= 0n || amount !== gross - gross * BigInt(rate) / 10000n) return false;
      let remaining = units, cost = 0n;
      for (const lot of lots.get(key)) {
        const inStock = lot.units - lot.sold;
        const count = remaining < inStock ? remaining : inStock;
        cost += lot.amount * (lot.sold + count) / lot.units - lot.amount * lot.sold / lot.units;
        lot.sold += count;
        remaining -= count;
        if (remaining === 0n) break;
      }
      if (remaining !== 0n || cost !== integer_(item.cost)) return false;
    } else {
      return false;
    }
  }
  return true;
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

const PUBLIC_METRICS = [
  'capital', 'available', 'earnings', 'expense', 'farm', 'hourly',
  'trade', 'goals', 'achievements', 'farmSeconds'
];
const PRIVACY_KEYS = [...PUBLIC_METRICS, 'lastWork', 'lastSync', 'goalProgress'];

function privacy_(db, owner) {
  const tab = db.getSheetByName('PublicProfiles');
  if (!tab) return {};
  const row = rows_(tab, 2).find(item => item[0] === owner);
  return row ? JSON.parse(row[1]) : {};
}

function savePrivacy_(db, owner, options) {
  if (!options || typeof options !== 'object' || Array.isArray(options)
      || Object.keys(options).some(key => !PRIVACY_KEYS.includes(key) || typeof options[key] !== 'boolean')) {
    return { ok: false, error: 'invalid_options' };
  }
  const tab = db.getSheetByName('PublicProfiles');
  if (!tab) return { ok: false, error: 'not_initialized' };
  const row = rows_(tab, 2).findIndex(item => item[0] === owner);
  const payload = JSON.stringify(options);
  if (row < 0) tab.appendRow([owner, payload]);
  else tab.getRange(row + 2, 2, 1, 1).setValue(payload);
  SpreadsheetApp.flush();
  return { ok: true, options };
}

function collectPublicState_(log, lookup) {
  for (const row of rows_(log, 5)) {
    const player = lookup.get(row[0]);
    if (!player) continue;
    if (Number.isSafeInteger(row[4])) player.lastSync = row[4];
    for (const item of JSON.parse(row[3])) {
      const key = item.entity + '/' + item.id;
      if (item.deleted) player.entities.delete(key);
      else if (item.data && item.data.server === player.server) player.entities.set(key, item);
    }
  }
}

function publicGoals_(entities, progressBalance) {
  const result = [];
  for (const item of entities.values()) {
    const data = item.data;
    if (item.entity !== 'goals' || data.is_public !== true || data.archived === true
        || typeof data.name !== 'string') continue;
    const photo = entities.get('images/' + item.id)?.data;
    const price = integer_(data.price);
    let percent;
    if (progressBalance !== null && price > 0n) {
      const current = progressBalance > 0n ? progressBalance : 0n;
      percent = data.purchase || current >= price ? 100 : Number(current * 100n / price);
    }
    result.push({
      id: item.id, title: data.name.slice(0, 160), main: data.main === true, percent,
      photo: data.public_photo === true && photo?.entity === 'goal'
        && typeof photo.media_id === 'string' && data.public_media === photo.media_id,
    });
  }
  return result.sort((a, b) => Number(b.main) - Number(a.main)).slice(0, 20);
}

function publicGoalImage_(db, users, log, request) {
  const goal = typeof request.goal !== 'string' ? '' : request.goal.toLowerCase();
  const name = typeof request.player !== 'string' ? '' : request.player.normalize('NFKC').trim().toLowerCase();
  if (!UUID.test(goal) || !name || name.length > 64) return { ok: false, error: 'missing_image' };
  const person = users.find(row => row[0] === 'nick:' + name);
  if (!person) return { ok: false, error: 'missing_image' };
  const player = { server: JSON.parse(person[2]), entities: new Map() };
  collectPublicState_(log, new Map([[person[3], player]]));
  const card = player.entities.get('goals/' + goal)?.data;
  const photo = player.entities.get('images/' + goal)?.data;
  if (!card || card.is_public !== true || card.archived === true || card.public_photo !== true
      || photo?.entity !== 'goal' || typeof photo.media_id !== 'string' || card.public_media !== photo.media_id) {
    return { ok: false, error: 'missing_image' };
  }
  return imageRequest_(db, person[3], { action: 'image_get', id: photo.media_id });
}

function publicDirectory_(db, users, log, owner, request) {
  const days = { day: 1, week: 7, month: 30, all: null };
  const period = request.period || 'all';
  if (!Object.prototype.hasOwnProperty.call(days, period)) return { ok: false, error: 'invalid_period' };
  const serverFilter = typeof request.server === 'string' ? request.server.trim().toLowerCase() : '';
  const metric = request.metric;
  const ranking = request.action === 'rankings';
  if (ranking && !PUBLIC_METRICS.includes(metric)) return { ok: false, error: 'invalid_metric' };
  const offset = request.offset === undefined ? 0 : request.offset;
  if (!Number.isSafeInteger(offset) || offset < 0) return { ok: false, error: 'invalid_cursor' };
  const directory = rows_(users, 5).map(row => ({
    nickname: JSON.parse(row[1]), server: JSON.parse(row[2]), owner: row[3], entities: new Map(),
  })).filter(player => !serverFilter || player.server.toLowerCase() === serverFilter);
  const profileSheet = db.getSheetByName('PublicProfiles');
  const settings = new Map(profileSheet ? rows_(profileSheet, 2).map(row => [row[0], JSON.parse(row[1])]) : []);
  const lookup = new Map(directory
    .filter(player => !ranking || settings.get(player.owner)?.[metric] === true)
    .map(player => [player.owner, player]));
  collectPublicState_(log, lookup);
  const now = Math.floor(Date.now() / 1000);
  const since = days[period] === null ? 0 : (Math.floor(now / 86400) - days[period] + 1) * 86400;
  const players = [];
  for (const player of directory) {
    const options = settings.get(player.owner) || {};
    if (ranking && options[metric] !== true) continue;
    const totals = publicTotals_(player.entities, since);
    const stats = {};
    for (const key of PUBLIC_METRICS) {
      if (options[key] === true) stats[key] = totals[key].toString();
    }
    const summary = { nickname: player.nickname, server: player.server, self: owner === player.owner, stats };
    if (!ranking) {
      summary.goals = publicGoals_(player.entities, options.goalProgress === true ? totals.available : null);
      if (options.lastSync === true && player.lastSync) summary.last_sync = player.lastSync;
      if (options.lastWork === true) {
        let lastWork;
        for (const item of player.entities.values()) {
          if (item.entity === 'farmSessions' && item.data.state !== 3
              && Number.isSafeInteger(item.data.started) && typeof item.data.title === 'string'
              && (!lastWork || item.data.started > lastWork.started)) lastWork = item.data;
        }
        if (lastWork) summary.last_work = lastWork.title.slice(0, 128);
      }
    }
    players.push(summary);
  }
  players.sort((a,b) => {
    if (ranking) {
      const left = BigInt(a.stats[metric]), right = BigInt(b.stats[metric]);
      if (left !== right) return left > right ? -1 : 1;
    }
    return a.nickname.localeCompare(b.nickname);
  });
  return { ok: true, players: players.slice(offset, offset + 50), more: offset + 50 < players.length };
}

function integer_(value) {
  if (typeof value === 'number' && Number.isSafeInteger(value)) return BigInt(value);
  if (typeof value === 'string' && /^-?[0-9]{1,19}$/.test(value)) return BigInt(value);
  return 0n;
}

function publicTotals_(changes, since) {
  const result = Object.fromEntries(PUBLIC_METRICS.map(key => [key, 0n]));
  const accounts = new Map(), transactions = new Map(), costs = new Set(), farmCosts = new Set();
  for (const item of changes.values()) {
    if (item.entity === 'accounts') accounts.set(item.id, item.data);
    if (item.entity === 'transactions' && item.data.voided !== true) transactions.set(item.id, item.data);
    if (item.entity === 'trades' && item.data.removed !== true && Array.isArray(item.data.costs)) {
      for (const id of item.data.costs) costs.add(id);
    }
  }
  const net = entry => entry.kind === 2 ? integer_(entry.amount) :
    entry.kind === 3 ? -integer_(entry.amount) : 0n;
  const date = entry => Number.isSafeInteger(entry.date) && entry.date >= since;
  let deals = 0n, positiveDeals = 0n, expensiveGoals = 0n, sessions = 0n;
  for (const item of changes.values()) {
    const data = item.data;
    if (item.entity === 'trades' && data.removed !== true && transactions.has(data.purchase) && transactions.has(data.sale)) {
      const sale = transactions.get(data.sale);
      if (!date(sale)) continue;
      let profit = integer_(sale.amount) - integer_(transactions.get(data.purchase).amount);
      for (const id of new Set(Array.isArray(data.costs) ? data.costs : [])) {
        if (transactions.has(id)) profit -= integer_(transactions.get(id).amount);
      }
      deals += 1n;
      if (profit > 0n) positiveDeals += 1n;
      result.trade += profit;
    } else if (item.entity === 'goals' && transactions.has(data.purchase) && date(transactions.get(data.purchase))) {
      result.goals += 1n;
      if (integer_(data.price) > 10000000n) expensiveGoals += 1n;
    } else if (item.entity === 'farmSessions' && data.state === 2 && Number.isSafeInteger(data.ended) && data.ended >= since) {
      sessions += 1n;
      result.farmSeconds += integer_(data.active_seconds);
      for (const id of Array.isArray(data.entries) ? data.entries : []) {
        if (transactions.has(id) && !farmCosts.has(id)) {
          result.farm += net(transactions.get(id));
          farmCosts.add(id);
        }
      }
    }
  }
  for (const [id, entry] of transactions) {
    const amount = integer_(entry.amount);
    if (amount <= 0n) continue;
    for (const [account, direction] of [[entry.debit, -1n], [entry.credit, 1n]]) {
      if (!accounts.has(account)) continue;
      result.capital += amount * direction;
      if (accounts.get(account).available === true && accounts.get(account).archived !== true) result.available += amount * direction;
    }
    if (!date(entry)) continue;
    if (entry.kind === 2 || entry.kind === 9) result.earnings += amount;
    if (entry.kind === 5 && entry.category === 'Продажа из партии') {
      let cost;
      try { cost = JSON.parse(entry.comment)?.cost; } catch (_) { continue; }
      const profit = amount - integer_(cost);
      deals += 1n;
      if (profit > 0n) positiveDeals += 1n;
      result.trade += profit;
    }
    if ((entry.kind === 3 && !costs.has(id)) || entry.kind === 11) {
      result.expense += amount;
      result.earnings -= amount;
    }
  }
  result.earnings += result.trade;
  if (result.farmSeconds > 0n) result.hourly = result.farm * 3600n / result.farmSeconds;
  const reached = (value, thresholds) => BigInt(thresholds.filter(target => value >= target).length);
  result.achievements =
    reached(result.capital, [1n,5n,10n,25n,50n,100n].map(x => x * 1000000n)) +
    reached(sessions, [1n]) + reached(result.farmSeconds, [10n,50n,100n,500n].map(x => x * 3600n)) +
    reached(result.farm, [1000000n]) + reached(positiveDeals, [1n]) + reached(deals, [10n,50n,100n]) +
    reached(result.trade, [1000000n,10000000n]) + reached(result.goals, [1n,5n,10n]) + reached(expensiveGoals, [1n]);
  return result;
}

// Run separately when configuring private image storage for this deployment.
function initializeImageStorage() {
  const lock = LockService.getScriptLock();
  lock.waitLock(10000);
  try {
    const properties = PropertiesService.getScriptProperties();
    if (!properties.getProperty('DATABASE_ID')) throw new Error('Сначала запустите initialize.');
    if (properties.getProperty('IMAGE_FOLDER_ID')) return;
    const folder = DriveApp.createFolder('NEXORA private images');
    folder.setSharing(DriveApp.Access.PRIVATE, DriveApp.Permission.NONE);
    properties.setProperty('IMAGE_FOLDER_ID', folder.getId());
  } finally {
    lock.releaseLock();
  }
}

function imageRequest_(db, owner, request) {
  if (typeof request.id !== 'string' || !UUID.test(request.id)) {
    return { ok: false, error: 'invalid_image' };
  }
  const id = request.id.toLowerCase();
  const folderId = PropertiesService.getScriptProperties().getProperty('IMAGE_FOLDER_ID');
  const images = db.getSheetByName('Images');
  if (!folderId || !images) return { ok: false, error: 'not_initialized' };
  const record = rows_(images, 4).find(row => row[0] === owner && row[1] === id);
  if (request.action === 'image_get') {
    if (!record) return { ok: false, error: 'missing_image' };
    const bytes = DriveApp.getFileById(record[2]).getBlob().getBytes();
    if (bytes.length > MAX_IMAGE_BYTES || binaryHash_(bytes) !== record[3]) {
      return { ok: false, error: 'invalid_image' };
    }
    return { ok: true, data: Utilities.base64Encode(bytes) };
  }
  if (typeof request.data !== 'string' || !/^[A-Za-z0-9+/]+={0,2}$/.test(request.data)) {
    return { ok: false, error: 'invalid_image' };
  }
  const bytes = Utilities.base64Decode(request.data);
  if (bytes.length < 4 || bytes.length > MAX_IMAGE_BYTES
      || (bytes[0] & 255) !== 255 || (bytes[1] & 255) !== 216
      || (bytes[bytes.length - 2] & 255) !== 255 || (bytes[bytes.length - 1] & 255) !== 217) {
    return { ok: false, error: 'invalid_image' };
  }
  const hash = binaryHash_(bytes);
  if (record) return hash === record[3] ? { ok: true } : { ok: false, error: 'image_id_reused' };
  const folder = DriveApp.getFolderById(folderId);
  const name = owner + '-' + id + '.jpg';
  const existing = folder.getFilesByName(name);
  let file;
  if (existing.hasNext()) {
    file = existing.next();
    const existingBytes = file.getBlob().getBytes();
    if (existingBytes.length > MAX_IMAGE_BYTES || binaryHash_(existingBytes) !== hash) {
      return { ok: false, error: 'image_id_reused' };
    }
  } else {
    file = folder.createFile(Utilities.newBlob(bytes, 'image/jpeg', name));
  }
  images.appendRow([owner, id, file.getId(), hash]);
  SpreadsheetApp.flush();
  return { ok: true };
}

function binaryHash_(bytes) {
  return 'sha256:' + Utilities.computeDigest(Utilities.DigestAlgorithm.SHA_256, bytes)
    .map(byte => (byte & 255).toString(16).padStart(2, '0')).join('');
}
