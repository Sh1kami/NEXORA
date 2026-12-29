import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

const component=readFileSync(new URL('../src/FinanceDashboard.svelte',import.meta.url),'utf8');
const css=readFileSync(new URL('../src/rose-sunset.css',import.meta.url),'utf8');

test('Rose dashboard shows the existing canonical balance, not a sample value or new action',()=>{
  assert.match(component,/<div class="rose-hero-balance">\s*<span>\{t\("Общий баланс"\)\}<\/span>\s*<strong>\{money\(w\.available\)\}<\/strong>\s*<small>\{f\('balanceSource'\)\}<\/small>/);
  assert.equal((component.match(/<QuickActions \{w\} \{open\} \{locale\}\/>/g)||[]).length,1);
  assert.match(component,/<div class="finance-balance-metric"><dt>\{t\("Общий баланс"\)\}<\/dt><dd>\{money\(w\.available\)\}<\/dd>/);
  assert.match(component,/<Chart \{days\} \{metric\} \{locale\} interactive\/>/);
  assert.match(component,/progress\(w\.available, goal\.price\)/);
  assert.match(component,/go\('accounts'\)/);
});

test('Theme-specific presentation preserves original metrics outside Rose Sunset',()=>{
  assert.match(css,/\.rose-hero-balance\s*\{\s*display:\s*none;/);
  assert.match(css,/:root\[data-theme="rose-sunset"\] \.rose-hero-balance\s*\{\s*display:\s*grid;/);
  assert.match(css,/:root\[data-theme="rose-sunset"\] \.finance-metrics > \.finance-balance-metric\s*\{\s*display:\s*none;/);
  assert.match(css,/@container finance \(max-width: 560px\)/);
  assert.doesNotMatch(css,/@keyframes|url\(|animation:/i);
});
