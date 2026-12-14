import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const { chromium } = createRequire(new URL('../ui/package.json', import.meta.url))('playwright-core');
const [, , port, phase, version, output] = process.argv;
const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`, { timeout: 15000 });
const context = browser.contexts()[0];
const fixturePath = join(output, 'photo-fixture.json');
async function createPhotoFixture(page) {
    const photo = await page.evaluate(async () => {
        const invoke = window.__TAURI_INTERNALS__.invoke;
        const goal = await invoke('action', {name:'goal-add',data:{title:'QA photo for release transition',amount:1200}});
        const canvas = document.createElement('canvas');
        canvas.width = 48;
        canvas.height = 32;
        const context = canvas.getContext('2d');
        context.fillStyle = '#805bd6';
        context.fillRect(0, 0, 48, 32);
        const bytes = canvas.toDataURL('image/png').split(',')[1];
        await invoke('photo',{name:'put',entity:'goal',id:goal,bytes});
        return {goal,preview:await invoke('photo',{name:'thumb',entity:'goal',id:goal})};
    });
    assert.ok(photo.preview.startsWith('data:image/webp;base64,'));
    writeFileSync(fixturePath, JSON.stringify(photo));
}

async function verifyPhotoFixture(page) {
    const fixture = JSON.parse(readFileSync(fixturePath, 'utf8'));
    const photo = await page.evaluate(goal => window.__TAURI_INTERNALS__.invoke('photo', {name:'thumb',entity:'goal',id:goal}), fixture.goal);
    assert.equal(photo, fixture.preview);
}

async function dismissCloudPrompt(page) {
    const prompt = page.getByRole('dialog').filter({ hasText: 'Подключить облако NEXORA?' });
    if (await prompt.isVisible()) {
        await prompt.getByRole('button', { name: 'Позже', exact: true }).click();
        await prompt.waitFor({ state: 'hidden' });
    }
}

try {
    const deadline = Date.now() + 20000;
    let main;
    while (!main && Date.now() < deadline) {
        main = context.pages().find(page => /^http:\/\/tauri\.localhost\/(?:index\.html)?$/.test(page.url()));
        if (!main) await new Promise(resolve => setTimeout(resolve, 150));
    }
    assert.ok(main, 'The application WebView2 window was not found');
    if (phase === 'stable-cloud') {
        const endpoint=process.env.NEXORA_QA_ENDPOINT;
        const nickname=process.env.NEXORA_QA_NICK;
        assert.ok(endpoint&&nickname?.startsWith('NEXORA_QA_'));
        await main.getByRole('heading',{name:'Добро пожаловать'}).waitFor();
        await main.getByLabel('Игровой сервер').selectOption('Phoenix');
        await main.getByLabel('Игровой никнейм').fill(nickname);
        await main.getByRole('button',{name:'Продолжить без облака'}).click();
        await main.getByRole('heading',{name:'Привет, '+nickname+'!'}).waitFor();
        const result=await main.evaluate(async({endpoint,nickname})=>{
            const invoke=window.__TAURI_INTERNALS__.invoke;
            const cloud=(name,data={})=>invoke('cloud',{name,data});
            await cloud('endpoint',{endpoint});
            await cloud('enable');
            const workspace=await invoke('workspace');
            const account=workspace.accounts[0].id;
            await invoke('action',{name:'entry',data:{type:'income',account,amount:417000,
              date:new Date().toISOString().slice(0,10),category:'NEXORA QA',comment:'Published 0.5.3'}});
            const synced=await cloud('sync');
            const status=await cloud('status');
            const updated=await invoke('workspace');
            return {nickname,account,pending:synced.pending,balance:updated.accounts.find(row=>row.id===account).balance,connected:status.connected};
        },{endpoint,nickname});
        assert.equal(result.balance,417000);
        assert.equal(result.pending,0);
        assert.equal(result.connected,true);
        writeFileSync(join(output,'stable-cloud.json'),JSON.stringify(result,null,2));
        await main.screenshot({path:join(output,'stable-cloud.png')});
    } else if (phase === 'legacy-301' || phase === 'stable-current') {
        await main.getByRole('button', { name: 'Настройки', exact: true }).click();
        const button = main.getByRole('button', { name: 'Проверить обновления', exact: true });
        await button.click();
        await main.getByRole('status').filter({ hasText: phase==='legacy-301'?'HTTP 301':'Установлена последняя версия.' }).waitFor();
        await main.screenshot({path:join(output,phase+'.png')});
        if (phase === 'stable-current') await createPhotoFixture(main);
    } else if (phase === 'candidate-success') {
        await main.getByText('NEXORA обновлена до '+version,{exact:true}).waitFor();
        const language=main.locator('#startup-language');
        await language.waitFor();
        await main.screenshot({path:join(output,'candidate-language.png')});
        await language.selectOption('ru');
        await main.getByRole('button',{name:'Продолжить',exact:true}).click();
        await main.getByText('Upgrade profile',{exact:false}).first().waitFor();
        await verifyPhotoFixture(main);
        await dismissCloudPrompt(main);
        await main.screenshot({path:join(output,'candidate-upgraded.png')});
    } else if (phase === 'repair-files') {
        await main.getByRole('button', { name: 'Настройки', exact: true }).click();
        const repair = main.getByRole('button', { name: 'Восстановить файлы', exact: true });
        await repair.waitFor();
        await main.screenshot({path:join(output,'repair-button.png')});
        await repair.click();
    } else if (phase === 'install') {
        const banner = main.locator('aside.update-banner[aria-label="Доступно обновление"]');
        await banner.filter({ hasText: version }).waitFor({ timeout: 55000 });
        await createPhotoFixture(main);
        await main.screenshot({ path: join(output, 'offer.png') });
        await banner.getByRole('button', { name: 'Обновить сейчас' }).click();
    } else {
        const banner = main.locator('aside.update-banner[aria-label="Обновление установлено"]');
        await banner.filter({ hasText: version }).waitFor({ timeout: 25000 });
        const language = main.locator('#startup-language');
        if (await language.isVisible()) {
            await main.screenshot({ path: join(output, 'upgrade-language.png') });
            await language.selectOption('ru');
            await main.getByRole('button', { name: 'Продолжить', exact: true }).click();
        }
        await main.getByText('Upgrade profile', { exact: false }).first().waitFor();
        await verifyPhotoFixture(main);
        await dismissCloudPrompt(main);
        await main.screenshot({ path: join(output, 'updated.png') });
    }
    console.log(JSON.stringify({ phase, version, notification: true }));
} finally {
    await browser.close();
}
