// Windows CI smoke of the packaged NEXORA WebView. No fixture credentials,
// tokens, Authorization headers or native session return values are logged.
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const { chromium } = createRequire(new URL('../ui/package.json', import.meta.url))('playwright-core');
const [, , port, mode, temporaryRoot, reportPath] = process.argv;
const browser = await chromium.connectOverCDP('http://127.0.0.1:' + port, { timeout: 20_000 });
const context = browser.contexts()[0];
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
let page, stage = 'find Tauri webview';
const report = {};

async function until(predicate, ms, message) {
  const deadline = Date.now() + ms;
  while (Date.now() < deadline) {
    if (await predicate()) return;
    await delay(150);
  }
  throw new Error(message);
}

function readyFor(url) {
  for (const entry of readdirSync(temporaryRoot, { withFileTypes: true })) {
    if (!entry.isDirectory() || !entry.name.startsWith('nexora-vexora-')) continue;
    try {
      const path = join(temporaryRoot, entry.name, 'ready.json');
      const text = readFileSync(path, 'utf-8');
      const ready = JSON.parse(text);
      if (ready.url !== url) continue;
      assert.deepEqual(Object.keys(ready).sort(), ['pid', 'protocol', 'url']);
      assert.equal(ready.protocol, 1);
      assert.ok(Number.isSafeInteger(ready.pid) && ready.pid > 0);
      return ready;
    } catch (e) {
      if (e.code !== 'ENOENT') throw e;
    }
  }
  throw new Error('No readiness record in isolated temporary directory');
}

function alive(pid) {
  try { process.kill(pid, 0); return true; }
  catch (e) { if (e.code === 'ESRCH') return false; throw e; }
}

async function closed(url) {
  try {
    await fetch(new URL('api/status', url), { redirect: 'error', signal: AbortSignal.timeout(750) });
    return false;
  } catch { return true; }
}

async function navigate(name) {
  const nav = page.getByRole('navigation', {name:'Разделы NEXORA'});
  const direct = nav.getByRole('button', {name, exact:true});
  if (await direct.count()) await direct.click();
  else {
    await nav.getByRole('button', {name:'Ещё', exact:true}).click();
    await page.getByRole('main').getByRole('button', {name, exact:true}).click();
  }
  await page.getByRole('main', {name, exact:true}).waitFor({timeout:15_000});
}

const command = (name, args={}) => page.evaluate(([name,args]) =>
  window.__TAURI_INTERNALS__.invoke(name,args), [name,args]);

function validateSession(connection) {
  assert.ok(typeof connection.url === 'string' && /^http:\/\/127\.0\.0\.1:[1-9][0-9]{3,4}\/$/.test(connection.url));
  const url = new URL(connection.url);
  assert.ok(Number(url.port) > 1023 && Number(url.port) <= 65535);
  assert.ok(typeof connection.token === 'string' && /^[a-f0-9]{64}$/.test(connection.token), 'Ephemeral bearer malformed');
  assert.ok(typeof connection.generation === 'string' && connection.generation.length > 0);
}

async function verifyConnected() {
  await page.locator('.vexora-center .module-status.online').waitFor({timeout:110_000});
  const frameElement = page.locator('iframe[title="VEXORA"]');
  await frameElement.waitFor({state:'visible',timeout:15_000});
  // Idempotent native call retrieves session from the already authenticated
  // module, never launches a second process.
  const connection = await command('start_vexora');
  validateSession(connection);
  const ready = readyFor(connection.url);
  assert.ok(alive(ready.pid), 'Ready PID is not alive');
  assert.equal(await frameElement.getAttribute('src') === connection.url, true);
  assert.equal(await frameElement.getAttribute('referrerpolicy'), 'no-referrer');
  assert.equal(await frameElement.getAttribute('sandbox'), 'allow-scripts allow-same-origin allow-forms allow-downloads');
  const unauth = await fetch(new URL('api/status', connection.url),
    {redirect:'error', signal:AbortSignal.timeout(5000)});
  assert.ok([401,403].includes(unauth.status), 'Unauthenticated API accepted a request');
  const auth = await fetch(new URL('api/status', connection.url),
    {headers:{Authorization:'Bearer ' + connection.token}, redirect:'error', signal:AbortSignal.timeout(5000)});
  assert.equal(auth.status, 200, 'Authenticated local API failed');
  const status = await auth.json();
  assert.equal(status.sources.live, false);
  assert.notEqual(status.sources.status, 'demo');
  // Avoid printing the session or its response if a check fails. Only
  // equality booleans are used for secret assertions.
  const nativeStatus = await command('get_vexora_status');
  assert.equal(nativeStatus.state, 'running');
  assert.equal('token' in nativeStatus, false);
  const leakedParent = await page.evaluate(token => {
    let storage = [];
    for (const read of [()=>localStorage,()=>sessionStorage]) {
      try { storage.push(...Object.values(read())); }
      catch (e) { if (e?.name !== 'SecurityError') throw e; }
    }
    return document.documentElement.outerHTML.includes(token) ||
      location.href.includes(token) || storage.some(s => typeof s === 'string' && s.includes(token));
  }, connection.token);
  assert.equal(leakedParent, false, 'Bearer leaked into parent DOM or storage');
  // Chromium CDP may model the cross-origin frame as a separate target.
  // frameElement.contentFrame() still exposes its own page context.
  const child = await frameElement.elementHandle().then(handle => handle.contentFrame());
  assert.ok(child, 'No WebView child frame');
  const leakedChild = await child.evaluate(token => {
    let storage = [];
    for (const read of [()=>localStorage,()=>sessionStorage]) {
      try { storage.push(...Object.values(read())); }
      catch (e) { if (e?.name !== 'SecurityError') throw e; }
    }
    return document.documentElement.outerHTML.includes(token) ||
      location.href.includes(token) || storage.some(s => typeof s === 'string' && s.includes(token));
  }, connection.token);
  assert.equal(leakedChild, false, 'Bearer leaked into child DOM or storage');
  return { connection, expectedPid:ready.pid };
}

async function openFromUi() {
  await page.getByRole('button',{name:'Открыть VEXORA',exact:true}).click();
  return verifyConnected();
}

try {
  await until(() => {
    page = context.pages().find(p => !p.isClosed() && /^https?:\/\/tauri\.localhost\//.test(p.url()));
    return Boolean(page);
  }, 20_000, 'Main WebView2 did not start');
  page.setDefaultTimeout(20_000);
  await page.locator('.shell').waitFor();
  stage = 'opt-in navigation and initial status';
  await navigate('VEXORA');
  const expected = mode === 'unbundled' ? 'not_installed' : 'idle';
  await until(async () => (await command('get_vexora_status')).state === expected,
    15_000, 'Unexpected native idle/absent status');
  assert.equal(await page.locator('iframe[title="VEXORA"]').count(), 0, 'Module launched before user choice');
  report.optIn = true;

  if (mode === 'unbundled') {
    await page.getByRole('status').filter({hasText:'Компонент не установлен'}).waitFor();
    await assert.rejects(command('start_vexora'));
    assert.equal(await page.locator('iframe[title="VEXORA"]').count(),0);
    await navigate('Сегодня');
    report.missingArtifact = true;
  } else {
    stage = 'launch, authenticated API and browser handshake';
    let first = await openFromUi();
    report.authenticatedIframe = true;
    report.unauthenticatedRejected = true;
    report.manualOnly = true;
    report.noTokenInBrowserStorage = true;
    if (mode === 'lifecycle') {
      stage = 'navigation away and back without duplicate child';
      await navigate('Сегодня');
      assert.equal((await command('get_vexora_status')).state,'running');
      await navigate('VEXORA');
      const resumed = await verifyConnected();
      assert.equal(resumed.connection.generation === first.connection.generation,true);
      assert.equal(resumed.connection.token === first.connection.token,true);
      assert.equal(resumed.expectedPid, first.expectedPid);
      report.backgroundReuse = true;

      stage = 'explicit stop and cleanup';
      await page.getByRole('button',{name:'Остановить VEXORA',exact:true}).click();
      await until(async () => (await command('get_vexora_status')).state === 'idle',20_000,'Sidecar did not stop');
      await until(() => !alive(first.expectedPid),20_000,'Ready process still running after stop');
      await until(() => closed(first.connection.url),10_000,'API still running after stop');
      assert.equal(await page.locator('iframe[title="VEXORA"]').count(),0);
      report.explicitStop = true;

      stage = 'restart after explicit stop';
      const second = await openFromUi();
      assert.equal(second.connection.generation !== first.connection.generation,true);
      assert.equal(second.connection.token !== first.connection.token,true);
      report.reopened = true;
      first = second;
    }
    // Leave only this session running; the Python harness closes/terminates
    // the NEXORA parent and checks that this process and listener both die.
    report.parentExitProbe = {pid:first.expectedPid, url:first.connection.url};
  }
  writeFileSync(reportPath, JSON.stringify(report), 'utf-8');
  console.log('VEXORA native webview: ' + mode + ' checks passed');
} catch (error) {
  // Never print raw CDP responses or assertions that might contain tokens.
  console.error('VEXORA native webview: failed at ' + stage + ' (' + (error?.name ?? 'Error') + ')');
  process.exitCode = 1;
} finally {
  // Disconnect (rather than Browser.close), leaving NEXORA to own its lifecycle.
  // The CDP tooling process explicitly exits after writing its report.
  setTimeout(() => process.exit(process.exitCode ?? 0), 50).unref();
}
