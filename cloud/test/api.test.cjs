const assert = require('node:assert/strict');
const { createHash, randomUUID } = require('node:crypto');
const { readFileSync } = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

function fixture(options = {}) {
  const tabs = new Map();
  const properties = new Map();
  const files = new Map();
  const cache = new Map();
  const folder = {
    setSharing() {}, getId: () => 'test-drive-folder',
    getFilesByName(name) {
      const file = [...files.values()].find(value => value.name === name);
      return { hasNext: () => Boolean(file), next: () => file };
    },
    createFile(blob) {
      const id = randomUUID();
      const file = { name: blob.name, getId: () => id, getBlob: () => blob };
      files.set(id, file);
      return file;
    }
  };
  const spreadsheet = {
    getId: () => 'private-test-id',
    getSheetByName: name => tabs.get(name),
    insertSheet(name) {
      const rows = [];
      const tab = {
        getLastRow: () => rows.length,
        appendRow: row => rows.push(row),
        getRange(row, col, count, width) {
          return {
            setValue: value => { rows[row - 1][col - 1] = value; },
            getValues: () => rows.slice(row - 1, row - 1 + count)
              .map(cells => cells.slice(col - 1, col - 1 + width))
          };
        }
      };
      tabs.set(name, tab);
      return tab;
    }
  };
  const context = vm.createContext({
    Date: class extends Date { static now() { return options.now ?? Date.now(); } },
    SpreadsheetApp: { getActiveSpreadsheet: () => spreadsheet, openById: () => spreadsheet,
      flush() { if (options.failFlush) { options.failFlush = false; throw new Error('simulated interruption'); } } },
    CacheService: { getScriptCache: () => ({
      get: key => cache.get(key) || null, put: (key, value) => cache.set(key, value)
    }) },
    DriveApp: { createFolder: () => folder, getFolderById: () => folder,
      getFileById: id => files.get(id), Access: { PRIVATE: 'private' }, Permission: { NONE: 'none' } },
    PropertiesService: {
      getScriptProperties: () => ({
        getProperty: name => properties.get(name),
        setProperty: (name, value) => properties.set(name, value)
      })
    },
    LockService: { getScriptLock: () => ({ tryLock: () => !options.locked, waitLock() {}, releaseLock() {} }) },
    Utilities: {
      getUuid: randomUUID,
      DigestAlgorithm: { SHA_256: 'sha256' },
      Charset: { UTF_8: 'utf8' },
      computeDigest: (algorithm, input, encoding) => Array.from(createHash(algorithm)
        .update(typeof input === 'string' ? input : Buffer.from(input), encoding).digest()),
      base64Decode: input => Array.from(Buffer.from(input, 'base64')),
      base64Encode: bytes => Buffer.from(bytes).toString('base64'),
      newBlob: (bytes, type, name) => ({ name, type, getBytes: () => bytes })
    },
    ContentService: {
      MimeType: { JSON: 'application/json' },
      createTextOutput: output => ({ setMimeType: () => output })
    }
  });
  vm.runInContext(readFileSync(require('node:path').join(__dirname, '../Code.gs'), 'utf8'), context);
  context.initialize();
  context.initializeImageStorage();
  return function call(action, fields) {
    return JSON.parse(context.doPost({ postData: { contents: JSON.stringify({ action, version: 1, ...fields }) } }));
  };
}

const alice = { nickname: 'Alice', server: 'Alpha', secret: 'a'.repeat(64) };
const bob = { nickname: 'Bob', server: 'Alpha', secret: 'b'.repeat(64) };

test('an interrupted commit can be retried without posting twice', () => {
  const options = {};
  const call = fixture(options);
  call('register', alice);
  const batch = { ...alice, batch: randomUUID(), changes: [
    { entity: 'transactions', id: randomUUID(), base: 0, deleted: false, data: { amount: '500' } }
  ] };
  options.failFlush = true;
  assert.equal(call('push', batch).error, 'temporarily_unavailable');
  assert.equal(call('push', batch).revision, 1);
  assert.equal(call('pull', { ...alice, after: 0 }).batches.length, 1);
});

test('lock contention does not write, and authenticated rate limits are scoped to an owner', () => {
  const options = { locked: true, now: 1_700_000_000_000 };
  const call = fixture(options);
  assert.equal(call('register', alice).error, 'busy');
  options.locked = false;
  assert.ok(call('register', alice).ok);
  assert.ok(call('register', bob).ok);
  for (let i = 0; i < 120; i++) assert.ok(call('authenticate', alice).ok);
  assert.equal(call('authenticate', alice).error, 'quota');
  assert.ok(call('authenticate', bob).ok);
});

test('public goals reveal only selected data and require consent for the specific photo', () => {
  const call = fixture();
  const owner = call('register', alice).owner;
  call('register', bob);
  const goal = randomUUID();
  const media = randomUUID();
  const replacement = randomUUID();
  const jpeg = Buffer.from([255, 216, 255, 217]).toString('base64');
  for (const id of [media, replacement]) assert.ok(call('image_put', { ...alice, id, data: jpeg }).ok);
  const change = (entity, id, data, base = 0) => ({ entity, id, base, deleted: false, data: { server: 'Alpha', ...data } });
  const privateGoal = change('goals', goal, {
    name: 'Закрытая цель', price: '100', is_public: false,
    public_photo: true, public_media: media, description: 'приватный комментарий'
  });
  const photo = change('images', goal, { entity: 'goal', media_id: media });
  const push = changes => call('push', { ...alice, batch: randomUUID(), changes });
  const directory = () => call('players', bob).players.find(player => player.nickname === alice.nickname);
  const view = () => call('public_goal_image', { ...bob, player: 'Alice', goal, owner });
  const first = push([privateGoal, photo]).revision;
  assert.deepEqual(directory().goals, []);
  assert.equal(view().error, 'missing_image');
  const publicGoal = { ...privateGoal, base: first, data: { ...privateGoal.data, is_public: true } };
  const second = push([publicGoal]).revision;
  const summary = directory().goals[0];
  assert.deepEqual(summary, { id: goal, title: 'Закрытая цель', main: false, photo: true });
  assert.equal(view().data, jpeg);
  assert.equal(call('image_get', { ...bob, id: media }).error, 'missing_image');
  assert.ok(push([{ ...photo, base: first, data: { ...photo.data, media_id: replacement } }]).ok);
  assert.equal(view().error, 'missing_image');
  assert.ok(push([{ ...publicGoal, base: second, data: { ...publicGoal.data, is_public: false } }]).ok);
  assert.deepEqual(directory().goals, []);
});

test('case-insensitive nickname and retry with the same key', () => {
  const call = fixture();
  const result = call('register', alice);
  assert.equal(result.ok, true);
  assert.equal(call('register', alice).owner, result.owner);
  assert.equal(call('register', { ...bob, nickname: 'aLiCe' }).error, 'nickname_unavailable');
  assert.equal(call('authenticate', { ...alice, secret: bob.secret }).error, 'unauthorized');
});

test('private rows remain scoped to the authenticated account', () => {
  const call = fixture();
  const first = call('register', alice);
  call('register', bob);
  const change = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false, data: { amount: '500' } };
  assert.equal(call('push', { ...alice, batch: randomUUID(), changes: [change] }).ok, true);
  assert.equal(call('pull', { ...bob, owner: first.owner, after: 0 }).batches.length, 0);
  assert.equal(call('pull', { ...alice, after: 0 }).batches[0].changes[0].data.amount, '500');
});

test('retry keeps the revision and conflicting versions are returned', () => {
  const call = fixture();
  call('register', alice);
  const change = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false, data: { amount: '500' } };
  const push = { ...alice, batch: randomUUID(), changes: [change] };
  const first = call('push', push);
  assert.equal(first.revision, 1);
  assert.deepEqual(call('push', push), first);
  assert.equal(call('pull', { ...alice, after: 0 }).batches.length, 1);
  const conflict = call('push', { ...push, batch: randomUUID() });
  assert.equal(conflict.error, 'conflict');
  assert.equal(conflict.conflicts[0].existing.revision, 1);
});

test('directory and rankings apply opt-in privacy and exclude opening balances from earnings', () => {
  const call = fixture();
  call('register', alice);
  call('register', bob);
  const account = randomUUID();
  const accountChange = { entity: 'accounts', id: account, base: 0, deleted: false,
    data: { server: 'Alpha', available: true, name: 'private-account' } };
  const income = (kind, amount) => ({ entity: 'transactions', id: randomUUID(), base: 0, deleted: false,
    data: { server: 'Alpha', kind, amount, credit: account, date: 1, comment: 'private-detail' } });
  assert.equal(call('push', { ...alice, batch: randomUUID(), changes: [accountChange, income(1, '700'), income(2, '300')] }).ok, true);
  const before = call('players', bob).players.find(player => player.nickname === 'Alice');
  assert.deepEqual(before.stats, {});
  assert.equal(call('privacy_set', { ...alice, options: { capital: true, earnings: true } }).ok, true);
  const ranked = call('rankings', { ...bob, metric: 'earnings' }).players;
  assert.equal(ranked.length, 1);
  assert.deepEqual(ranked[0].stats, { capital: '1000', earnings: '300' });
  assert.doesNotMatch(JSON.stringify(ranked), /private-account|private-detail/);
  assert.equal(call('privacy_set', { ...alice, options: { capital: false } }).ok, true);
  assert.deepEqual(call('rankings', { ...bob, metric: 'capital' }).players, []);
});

test('private image upload is idempotent and cannot be read by another account', () => {
  const call = fixture();
  call('register', alice);
  call('register', bob);
  const id = randomUUID();
  const data = Buffer.from([255,216,1,255,217]).toString('base64');
  assert.equal(call('image_put', { ...alice, id, data }).ok, true);
  assert.equal(call('image_put', { ...alice, id, data }).ok, true);
  const different = Buffer.from([255,216,2,255,217]).toString('base64');
  assert.equal(call('image_put', { ...alice, id, data: different }).error, 'image_id_reused');
  assert.deepEqual(call('image_get', { ...alice, id }), { ok: true, data });
  assert.equal(call('image_get', { ...bob, id }).error, 'missing_image');
  assert.equal(call('image_put', { ...bob, id, data: 'dGVzdA==' }).error, 'invalid_image');
});

test('changing the key revokes the old credential and preserves ownership', () => {
  const call = fixture();
  const registration = call('register', alice);
  call('register', bob);
  const next = 'c'.repeat(64);
  assert.equal(call('rotate_key', { ...alice, secret: bob.secret, next_secret: next }).error, 'unauthorized');
  assert.equal(call('rotate_key', { ...alice, next_secret: next }).owner, registration.owner);
  assert.equal(call('authenticate', alice).error, 'unauthorized');
  const auth = call('authenticate', { ...alice, secret: next });
  assert.equal(auth.owner, registration.owner);
  const moved = call('profile_server', { ...alice, secret: next, server: 'Beta' });
  assert.equal(moved.server, 'Beta');
  assert.equal(call('authenticate', { ...alice, secret: next }).server, 'Beta');
});

test('stock accepts FIFO partial sales and rejects a competing sale atomically', () => {
  const call = fixture();
  call('register', alice);
  call('register', bob);
  const product = randomUUID();
  const purchase = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false,
    data: { category: 'Товарная партия', server: 'Alpha', kind: 4, date: 100, amount: '100',
      comment: JSON.stringify({ product, units: '3', name: 'Тест' }) } };
  const sale = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false,
    data: { category: 'Продажа из партии', server: 'Alpha', kind: 5, date: 101, amount: '97',
      comment: JSON.stringify({ product, units: '2', price: '50', commission_bps: 300, cost: '66' }) } };
  const send = (owner, changes) => call('push', { ...owner, batch: randomUUID(), changes });
  assert.ok(send(alice, [purchase, sale]).ok);
  const unrelated = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false,
    data: { amount: '1' } };
  const competing = { ...sale, id: randomUUID(), data: { ...sale.data, date: 102 } };
  assert.equal(send(alice, [unrelated, competing]).error, 'invalid_stock');
  assert.equal(send(bob, [sale]).error, 'invalid_stock');
  const finalSale = { ...competing, id: randomUUID(), data: { ...competing.data, amount: '49',
    comment: JSON.stringify({ product, units: '1', price: '50', commission_bps: 300, cost: '34' }) } };
  const retry = { ...alice, batch: randomUUID(), changes: [unrelated] };
  const independent = call('push', retry);
  assert.ok(independent.ok);
  assert.equal(call('push', retry).revision, independent.revision);
  assert.ok(send(alice, [finalSale]).ok);
  const pull = call('pull', { ...alice, after: 0 });
  const changes = pull.batches.flatMap(batch => batch.changes);
  assert.equal(pull.batches.length, 3);
  assert.equal(changes.length, 4);
  assert.equal(changes.filter(change => change.id === unrelated.id).length, 1);
  assert.ok(changes.every(change => change.id !== competing.id));
});
