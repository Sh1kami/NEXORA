import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {applyAppearance, palettes, windowOpacity, preferredBackdropStrength} from '../src/appearance.ts';

test('Rose Sunset is opt-in and preserves saved appearance values',()=>{
  const oldDocument=globalThis.document;
  const properties=new Map();
  const root={dataset:{},classList:{contains:()=>true},style:{setProperty:(key,value)=>properties.set(key,value)}};
  globalThis.document={documentElement:root};
  try {
    assert.equal(windowOpacity({},true),85);
    assert.equal(preferredBackdropStrength({},true),15);
    assert.equal(Object.keys(palettes).length,7);
    const prefs={ui_theme:'rose-sunset',ui_window_opacity:'50',ui_backdrop_strength:'73',ui_glass_blur:'100',ui_fx_enabled:'0',ui_neon:'1',ui_neon_animation:'1',ui_background:'solid'};
    const original={...prefs};
    applyAppearance(prefs);
    assert.equal(root.dataset.theme,'rose-sunset');
    assert.equal(root.dataset.background,'solid');
    assert.equal(properties.get('--window-alpha'),'0.5');
    assert.equal(properties.get('--liquid-blur'),'18px');
    assert.equal(root.dataset.fx,'off');
    assert.equal(root.dataset.neon,'off');
    assert.equal(root.dataset.neonAnimation,'off');
    assert.deepEqual(prefs,original);
    for (const theme of ['violet','ocean','forest','ember','oled','graphite']) {
      applyAppearance({...prefs,ui_theme:theme});
      assert.equal(root.dataset.theme,theme);
    }
    applyAppearance({...prefs,ui_theme:'unknown'});
    assert.equal(root.dataset.theme,'violet');
  } finally {
    if(oldDocument===undefined) delete globalThis.document; else globalThis.document=oldDocument;
  }
});

test('Rose Sunset is registered by the existing entry point',()=>{
  const main=readFileSync(new URL('../src/main.ts',import.meta.url),'utf8');
  const css=readFileSync(new URL('../src/rose-sunset.css',import.meta.url),'utf8');
  assert.ok(main.indexOf("import './rose-sunset.css'")>main.indexOf("import './workspace.css'"));
  assert.match(css,/data-theme="rose-sunset"/);
  assert.match(css,/not\(\[data-background="solid"\]\)/);
  assert.doesNotMatch(css,/@keyframes|url\(|animation:/i);
});
