const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const { parse, tokTypes } = require('acorn');

const cloud = path.join(__dirname, '..');

test('manifest explicitly selects Apps Script V8', () => {
  const manifest = JSON.parse(fs.readFileSync(path.join(cloud, 'appsscript.json'), 'utf8'));
  assert.equal(manifest.runtimeVersion, 'V8');
});

test('entire Apps Script uses the ES2018 syntax baseline and avoids unsupported globals', () => {
  const source = fs.readFileSync(path.join(cloud, 'Code.gs'), 'utf8');
  const tokens = [];
  parse(source, { ecmaVersion: 2018, sourceType: 'script', onToken: tokens, locations: true });

  const unsupported = new Set([
    'BigInt', 'BigInt64Array', 'BigUint64Array', 'require', 'module', 'process',
    'Buffer', 'window', 'document', 'navigator', 'fetch', 'URL', 'URLSearchParams',
    'TextEncoder', 'TextDecoder', 'setTimeout', 'setInterval', 'clearTimeout', 'clearInterval'
  ]);
  for (const [index,token] of tokens.entries()) {
    if (token.type === tokTypes.name) {
      // UrlFetchApp.fetch is a native Apps Script service, unlike the browser global.
      if(token.value==='fetch'&&tokens[index-1]?.type===tokTypes.dot&&tokens[index-2]?.value==='UrlFetchApp')continue;
      assert.ok(!unsupported.has(token.value), `Unsupported identifier ${token.value} at line ${token.loc.start.line}`);
    }
  }
});
