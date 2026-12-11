const assert = require('node:assert/strict');
const { createHash, randomUUID } = require('node:crypto');
const { readFileSync } = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

function fixture() {
  const tabs = new Map();
  const properties = new Map();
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
    SpreadsheetApp: { getActiveSpreadsheet: () => spreadsheet, openById: () => spreadsheet, flush() {} },
    PropertiesService: {
      getScriptProperties: () => ({
        getProperty: name => properties.get(name),
        setProperty: (name, value) => properties.set(name, value)
      })
    },
    LockService: { getScriptLock: () => ({ tryLock: () => true, releaseLock() {} }) },
    Utilities: {
      getUuid: randomUUID,
      DigestAlgorithm: { SHA_256: 'sha256' },
      Charset: { UTF_8: 'utf8' },
      computeDigest: (algorithm, input, encoding) => Array.from(createHash(algorithm).update(input, encoding).digest())
    },
    ContentService: {
      MimeType: { JSON: 'application/json' },
      createTextOutput: output => ({ setMimeType: () => output })
    }
  });
  vm.runInContext(readFileSync(require('node:path').join(__dirname, '../Code.gs'), 'utf8'), context);
  context.initialize();
  return function call(action, fields) {
    return JSON.parse(context.doPost({ postData: { contents: JSON.stringify({ action, version: 1, ...fields }) } }));
  };
}

const alice = { nickname: 'Alice', server: 'Alpha', secret: 'a'.repeat(64) };
const bob = { nickname: 'Bob', server: 'Alpha', secret: 'b'.repeat(64) };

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
