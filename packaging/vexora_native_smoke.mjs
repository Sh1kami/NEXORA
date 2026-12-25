// Windows CI smoke of the packaged NEXORA WebView. No fixture credentials,
// tokens, Authorization headers or native session return values are logged.
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const { chromium } = createRequire(new URL('../ui/package.json', import.meta.url))('playwright-core');
const [, , port, mode, temporaryRoot, reportPath, fixtureId = ''] = process.argv;
const fixtureName = 'Synthetic QA item: standalone handoff';
const fixtureTarget = 7600;
const fixturePreferences = {theme:'lagoon', interface_mode:'advanced', optical:'minimal',
  onboarding_completed:true, ui_preferences_migrated:true, glass_opacity:65, glass_blur:80, glass_glow:false, visual_fx:false};
const browser = await chromium.connectOverCDP('http://127.0.0.1:' + port, { timeout: 20_000 });
const context = browser.contexts()[0];
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
let page, stage = 'find Tauri webview';
const report = {};
const handshake={responses:{},blocked:{},console:{}};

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
  const tabs=page.locator('.app-tabs');
  if(await tabs.count()){
    if(name==='VEXORA'){
      await page.getByRole('tab',{name:'VEXORA',exact:true}).click();
      await page.getByRole('main',{name:'VEXORA',exact:true}).waitFor({timeout:15000});return;
    }
    await page.getByRole('tab',{name:'NEXORA',exact:true}).click();
  }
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

async function verifyStandaloneFixture(connection) {
  if (!fixtureId) return;
  const headers = {Authorization:'Bearer ' + connection.token};
  const request = async path => {
    const response = await fetch(new URL(path, connection.url), {
      headers, redirect:'error', signal:AbortSignal.timeout(5000)
    });
    assert.equal(response.status, 200, 'Cannot read transferred fixture');
    return response.json();
  };
  const items = await request('api/catalog?server=Phoenix&q=' + encodeURIComponent(fixtureId));
  const watched = await request('api/watchlist?server=Phoenix');
  const preferences = await request('api/settings');
  assert.ok(Object.entries(fixturePreferences).every(([key,value])=>preferences[key]===value),
    'Standalone production appearance/onboarding preferences changed');
  assert.ok(items.some(row=>row.item_id===fixtureId && row.name===fixtureName && row.source==='manual'),
    'Standalone catalog entry missing or changed');
  assert.ok(watched.some(row=>row.item_id===fixtureId && row.enabled===true &&
    row.target_price===fixtureTarget && row.strategy_id==='balanced'),
    'Standalone favorite missing or changed');
  report.standaloneFixtureRead = true;
  report.standalonePreferencesRead = true;
}

async function verifyConnected() {
  stage = 'wait native module online';
  await page.locator('.app-tab-status[data-phase=active], .vexora-center .module-status.failed').first().waitFor({timeout:110_000});
  if (await page.locator('.vexora-center .module-status.failed').count()) throw new Error('Native sidecar reported failure');
  stage = 'wait embedded iframe visible';
  const frameElement = page.locator('iframe[title="VEXORA"]');
  await frameElement.waitFor({state:'visible',timeout:15_000});
  // Idempotent native call retrieves session from the already authenticated
  // module, never launches a second process.
  stage = 'read native session and readiness';
  const connection = await command('start_vexora');
  validateSession(connection);
  const ready = readyFor(connection.url);
  assert.ok(alive(ready.pid), 'Ready PID is not alive');
  assert.equal(await frameElement.getAttribute('src') === connection.url, true);
  assert.equal(await frameElement.getAttribute('referrerpolicy'), 'no-referrer');
  assert.equal(await frameElement.getAttribute('sandbox'), 'allow-scripts allow-same-origin allow-forms allow-downloads');
  stage = 'verify local API auth';
  const unauth = await fetch(new URL('api/status', connection.url),
    {redirect:'error', signal:AbortSignal.timeout(5000)});
  assert.ok([401,403].includes(unauth.status), 'Unauthenticated API accepted a request');
  const auth = await fetch(new URL('api/status', connection.url),
    {headers:{Authorization:'Bearer ' + connection.token}, redirect:'error', signal:AbortSignal.timeout(5000)});
  assert.equal(auth.status, 200, 'Authenticated local API failed');
  const status = await auth.json();
  assert.equal(status.sources.live, false);
  assert.notEqual(status.sources.status, 'demo');
  stage = 'verify standalone database fixture';
  await verifyStandaloneFixture(connection);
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
  stage = 'attach cross-origin embedded frame';
  const child = await frameElement.elementHandle().then(handle => handle.contentFrame());
  assert.ok(child, 'No WebView child frame');
  if (fixtureId) {
    stage = 'wait embedded preferences rendering';
    await child.locator('.app-shell[data-theme=lagoon][data-optical=minimal][data-glass-opacity="65"][data-glass-blur="80"][data-local-fx=off][data-fx=off]:not(.simple)')
      .waitFor({state:'visible',timeout:15_000});
    stage = 'wait embedded navigation';
    await child.getByRole('navigation',{name:'Разделы',exact:true}).waitFor({state:'visible',timeout:15_000});
    // Allow the initial authenticated data render and onboarding decision to settle.
    await delay(800);
    assert.equal(await child.locator('dialog[open]').count(),0, 'First-run onboarding repeated after handoff');
    report.standalonePreferencesApplied = true;
    report.noRepeatedOnboarding = true;
  }
  stage = 'verify child token not persisted';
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
  stage = 'click native module opt-in';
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
  if (mode === 'entitlement-denied-local') {
    stage='native denial for offline local-only profile';
    await page.locator('.sidebar').waitFor();
    assert.deepEqual(await command('get_vexora_access'),{authorized:false,remaining_ms:0});
    assert.equal((await command('get_vexora_status')).state,'unavailable');
    assert.equal(await page.locator('.sidebar').getByRole('button',{name:'VEXORA',exact:true}).count(),0);
    // Repeated direct IPC attempts must never return a loopback capability.
    await assert.rejects(command('start_vexora'));
    await assert.rejects(command('start_vexora'));
    assert.equal(await page.locator('iframe[title="VEXORA"]').count(),0);
    assert.equal(await page.locator('.app-tabs').count(),0);
    assert.equal(readdirSync(temporaryRoot,{withFileTypes:true}).filter(x=>x.isDirectory()&&x.name.startsWith('nexora-vexora-')).length,0);
    report.localProfileDenied=true;report.directLaunchDenied=true;report.noSidecarMaterialized=true;
    writeFileSync(reportPath, JSON.stringify(report), 'utf-8');
    console.log('VEXORA native denial gate passed (no authorized-run claim)');
    process.exit(0);
  }
  if (mode === 'lifecycle') {
    stage = 'verify the bundled offline rules are readable in the packaged app';
    const rules = await command('legal',{name:'catalog',data:{}});
    stage = 'verify offline OOC snapshot';
    assert.ok(rules.snapshots.some(x=>x.server===''&&x.articles>0), 'Offline OOC snapshot missing');
    stage = 'verify offline Phoenix snapshot';
    assert.ok(rules.snapshots.some(x=>x.server==='Phoenix'&&x.articles>0), 'Offline Phoenix snapshot missing');
    stage = 'verify offline OOC documents';
    assert.ok(rules.titles.some(x=>x.server===''&&x.title==='Основные правила проекта'), 'Offline OOC documents missing');
    report.offlineRulesLoaded=true;
  }
  function classify(url){try{const u=new URL(url);if(u.protocol!=='http:'||u.hostname!=='127.0.0.1')return null;if(u.pathname==='/')return 'document';if(u.pathname==='/__vexora_embed')return 'config';if(u.pathname==='/api/status')return 'auth-status';if(u.pathname.startsWith('/assets/')&&/\.(?:m?js)$/.test(u.pathname))return 'script';if(u.pathname.startsWith('/assets/')&&/\.css$/.test(u.pathname))return 'css';return null;}catch{return null;}}
  const inc=(object,key)=>object[key]=(object[key]||0)+1;
  context.on('response',r=>{const k=classify(r.url());if(k){const mime=(r.headers()['content-type']||'').split(';')[0];const safe=/^[a-z]+\/[a-z0-9.+-]+$/i.test(mime)?mime:'missing-or-invalid';inc(handshake.responses,k+':'+r.status()+':'+safe);}});
  context.on('requestfailed',r=>{const k=classify(r.url());if(k){const raw=r.failure()?.errorText||'';const error=raw.match(/\bERR_[A-Z_]+\b/)?.[0]||'other';inc(handshake.blocked,k+':'+error);}});
  page.on('console',m=>{const s=m.text();for(const [k,r] of Object.entries({mime:/MIME type|module script/i,csp:/Content Security Policy|frame-ancestors|frame-src/i,mixed:/Mixed Content/i,localNetwork:/Local Network Access|private network|loopback.network/i,origin:/target origin|origin mismatch|cross-origin/i}))if(r.test(s))inc(handshake.console,k);});
  await page.evaluate(()=>{const m={ready:0,authenticated:0,originMatched:0,windowMatched:0,iframeEverPresent:false};Object.defineProperty(window,'__qaVexoraEvents',{value:m});addEventListener('message',e=>{if(e.data?.protocol!==1||!['vexora:ready','vexora:authenticated'].includes(e.data?.type))return;const f=document.querySelector('iframe[title="VEXORA"]');if(e.data.type==='vexora:ready')m.ready++;else m.authenticated++;if(f&&e.source===f.contentWindow)m.windowMatched++;if(f&&e.origin===new URL(f.src).origin)m.originMatched++;});new MutationObserver(()=>{if(document.querySelector('iframe[title="VEXORA"]'))m.iframeEverPresent=true;}).observe(document.body,{childList:true,subtree:true});});
  stage = 'opt-in navigation and initial status';
  assert.equal(await page.locator('.app-tabs').count(),0);
  await navigate('VEXORA');
  assert.equal(await page.getByRole('tab',{name:'VEXORA',exact:true}).getAttribute('aria-selected'),'true');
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
  } else if (mode === 'standalone-lock') {
    stage = 'reject embedded startup while standalone owns SQLite';
    assert.ok(fixtureId);
    await page.getByRole('button',{name:'Открыть VEXORA',exact:true}).click();
    await page.locator('.vexora-center .module-status.failed')
      .filter({hasText:'Не удалось подключить VEXORA'}).waitFor({timeout:110_000});
    const failure = await command('get_vexora_status');
    assert.equal(failure.state, 'error');
    assert.ok(typeof failure.detail === 'string' && failure.detail.includes('Закройте отдельный экземпляр') && failure.detail.includes('код 4'));
    assert.equal(await page.locator('iframe[title="VEXORA"]').count(),0);
    await navigate('Сегодня');
    report.concurrentWriterRejected = true;
    report.standaloneCloseHint = true;
  } else {
    stage = 'launch, authenticated API and browser handshake';
    let first = await openFromUi();
    report.authenticatedIframe = true;
    report.unauthenticatedRejected = true;
    report.manualOnly = true;
    report.noTokenInBrowserStorage = true;
    if (mode === 'lifecycle') {
      stage = 'navigation away and back without duplicate child';
      const originalFrame=await page.locator('iframe[title="VEXORA"]').elementHandle();
      await navigate('Сегодня');
      assert.equal((await command('get_vexora_status')).state,'running');
      assert.equal(await page.locator('iframe[title="VEXORA"]').count(),1);
      assert.equal(await page.locator('iframe[title="VEXORA"]').isVisible(),false);
      await navigate('VEXORA');
      assert.equal(await originalFrame.evaluate(el=>el===document.querySelector('iframe[title="VEXORA"]')),true);
      const resumed = await verifyConnected();
      assert.equal(resumed.connection.generation === first.connection.generation,true);
      assert.equal(resumed.connection.token === first.connection.token,true);
      assert.equal(resumed.expectedPid, first.expectedPid);
      report.backgroundReuse = true;

      stage = 'explicit stop and cleanup';
      await page.getByRole('button',{name:'Закрыть вкладку VEXORA и остановить ядро',exact:true}).click();
      await until(async () => (await command('get_vexora_status')).state === 'idle',20_000,'Sidecar did not stop');
      await until(() => !alive(first.expectedPid),20_000,'Ready process still running after stop');
      await until(() => closed(first.connection.url),10_000,'API still running after stop');
      assert.equal(await page.locator('iframe[title="VEXORA"]').count(),0);
      await page.locator('.app-tabs').waitFor({state:'detached'});
      report.explicitStop = true;

      stage = 'restart after explicit stop';
      await navigate('VEXORA');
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
  try {
    const current = await Promise.race([command('get_vexora_status'),delay(2500).then(()=>null)]);
    const known = ['idle','starting','running','stopping','error','not_installed'];
    const detail = typeof current?.detail === 'string' ? current.detail : '';
    const state = known.includes(current?.state) ? current.state : 'unknown';
    const evidence = {
      state,
      hasNativeDetail: Boolean(detail),
      standaloneLock: detail.includes('Закройте отдельный экземпляр'),
      exitCode: Number(detail.match(/код (\d+)\b/u)?.[1] ?? -1),
      readinessCount: readdirSync(temporaryRoot,{withFileTypes:true}).filter(x=>x.isDirectory() && x.name.startsWith('nexora-vexora-')).length,
      onlineIndicator: await page.locator('.app-tab-status[data-phase=active]').count(),
      failedIndicator: await page.locator('.vexora-center .module-status.failed').count(),
      iframeCount: await page.locator('iframe[title="VEXORA"]').count()
    };
    console.error('Redacted native failure state: ' + JSON.stringify(evidence));
  } catch { console.error('Redacted native failure state unavailable'); }
  try {
    handshake.messages=await page.evaluate(()=>window.__qaVexoraEvents??{}).catch(()=>({}));
    console.error('Redacted handshake '+JSON.stringify(handshake));
  } catch {}
  process.exitCode = 1;
} finally {
  // Disconnect (rather than Browser.close), leaving NEXORA to own its lifecycle.
  // The CDP tooling process explicitly exits after writing its report.
  setTimeout(() => process.exit(process.exitCode ?? 0), 50).unref();
}
