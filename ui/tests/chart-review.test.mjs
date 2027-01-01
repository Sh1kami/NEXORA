import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import ts from 'typescript';

const chartSource = readFileSync(new URL('../src/chart.ts', import.meta.url), 'utf8');
const dashboard = readFileSync(new URL('../src/FinanceDashboard.svelte', import.meta.url), 'utf8');
const chartComponent = readFileSync(new URL('../src/Chart.svelte', import.meta.url), 'utf8');
const { outputText, diagnostics } = ts.transpileModule(chartSource, {
  compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS },
  reportDiagnostics: true
});
assert.equal(diagnostics.length, 0);
const chartModule = { exports: {} };
// This pure chart module only imports localeTag at runtime.
const localeTag = { ru: 'ru-RU', uk: 'uk-UA', en: 'en-US', kk: 'kk-KZ' };
new Function('require', 'module', 'exports', outputText)((name) => {
  assert.equal(name, './i18n');
  return { localeTag };
}, chartModule, chartModule.exports);
const { chartBounds, chartTicks, chartAxisLabels } = chartModule.exports;

const cases = [
  { label: 'empty', values: [], metric: 'capital' },
  { label: 'single', values: [80000n], metric: 'capital' },
  { label: 'flat series', values: [80000n, 80000n], metric: 'capital' },
  { label: 'close capital', values: [79990n, 80010n], metric: 'capital' },
  { label: 'unit expense', values: [0n, 1n], metric: 'expense' },
  { label: 'negative profit', values: [-3n, -2n, -1n], metric: 'profit' },
  { label: 'cross-zero', values: [-5n, 5n], metric: 'profit' },
  { label: 'large exact integer', values: [12345678901234567890n, 12345678901234567891n], metric: 'capital' },
];

for (const { label, values, metric } of cases) {
  for (const locale of Object.keys(localeTag)) {
    test(`${label} / ${locale}: four exact descending distinct axes`, () => {
      const bounds = chartBounds(values, metric);
      const ticks = chartTicks(bounds);
      assert.ok(bounds.max - bounds.min >= 3n);
      assert.equal((bounds.max - bounds.min) % 3n, 0n);
      assert.equal(new Set(ticks).size, 4);
      assert.ok(ticks.every((value, index) => index === 0 || value < ticks[index - 1]));
      assert.ok(values.every(value => value >= bounds.min && value <= bounds.max));
      const labels = chartAxisLabels(ticks, locale);
      assert.equal(new Set(labels).size, 4);
    });
  }
}
test('single and empty chart states remain explicit', () => {
  assert.ok(chartComponent.includes('interactive&&values.length===1'));
  assert.ok(chartComponent.includes('Для динамики нужна ещё одна запись.'));
  assert.ok(chartComponent.includes('За этот период ещё нет данных.'));
});
test('one shared period selector precedes totals and chart without changing data derivations', () => {
  assert.ok(dashboard.indexOf('Период показателей и графика') < dashboard.indexOf('<dl class="glass finance-metrics"'));
  assert.equal((dashboard.match(/aria-pressed=\{period === option\.id\}/g) ?? []).length, 1);
  assert.ok(dashboard.includes('let totals = $derived(sumDays(days));'));
  assert.ok(dashboard.includes('<Chart {days} {metric} {locale} interactive/>'));
  assert.ok(dashboard.includes('{money(w.available)}'));
  assert.ok(dashboard.includes("periodPending?'—':money(totals.income)"));
});
