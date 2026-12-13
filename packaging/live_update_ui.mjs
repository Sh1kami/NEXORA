import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { join } from 'node:path';

const { chromium } = createRequire(new URL('../ui/package.json', import.meta.url))('playwright-core');
const [, , port, phase, version, output] = process.argv;
const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`, { timeout: 15000 });
const context = browser.contexts()[0];
try {
    const deadline = Date.now() + 20000;
    let main;
    while (!main && Date.now() < deadline) {
        main = context.pages().find(page => /^http:\/\/tauri\.localhost\/(?:index\.html)?$/.test(page.url()));
        if (!main) await new Promise(resolve => setTimeout(resolve, 150));
    }
    assert.ok(main, 'The application WebView2 window was not found');
    if (phase === 'install') {
        const banner = main.locator('aside.update-banner[aria-label="Доступно обновление"]');
        await banner.filter({ hasText: version }).waitFor({ timeout: 55000 });
        await main.screenshot({ path: join(output, 'offer.png') });
        await banner.getByRole('button', { name: 'Обновить сейчас' }).click();
    } else {
        const banner = main.locator('aside.update-banner[aria-label="Обновление установлено"]');
        await banner.filter({ hasText: version }).waitFor({ timeout: 25000 });
        await main.getByText('Upgrade profile', { exact: false }).first().waitFor();
        await main.screenshot({ path: join(output, 'updated.png') });
    }
    console.log(JSON.stringify({ phase, version, notification: true }));
} finally {
    await browser.close();
}
