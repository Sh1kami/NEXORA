import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { extname, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const { chromium } = createRequire(new URL('../ui/package.json', import.meta.url))('playwright-core');
const dist = new URL('../ui/dist/', import.meta.url);
const root = fileURLToPath(dist);
const mime = { '.html': 'text/html', '.css': 'text/css', '.js': 'application/javascript', '.ttf': 'font/ttf' };
const server = createServer(async (req, res) => {
    try {
        const relative = new URL(req.url, 'http://127.0.0.1').pathname.slice(1) || 'index.html';
        const file = fileURLToPath(new URL(relative, dist));
        if (!file.startsWith(root.endsWith(sep) ? root : root + sep)) return res.writeHead(404).end();
        const bytes = await readFile(file);
        res.writeHead(200, { 'Content-Type': mime[extname(file)] ?? 'application/octet-stream' }).end(bytes);
    } catch {
        res.writeHead(404).end();
    }
});

await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
let browser;
try {
    browser = await chromium.launch({ channel: 'msedge', headless: true });
    const page = await browser.newPage();
    const version = '0.6.0-rc.2+long-build-identifier-for-layout-verification';
    await page.addInitScript(version => {
        const workspace = {
            server: 'Phoenix', nickname: 'Fixture', accounts: [], archived: [], capital: '0', available: '0',
            deposits: [], goals: [], stock: [], trades: [], trade: {}, farm: [], assets: [], days: [], achievements: [],
            game: false, advanced: false, templates: [], cloudActive: true,
        };
        window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (command, args) => {
            if (command === 'bootstrap') return { locale: new URL(location.href).searchParams.get('testLocale') ?? 'ru', server: 'Phoenix', cloudActive: true };
            if (command === 'workspace') return workspace;
            if (command === 'preferences') return {};
            if (command === 'update_command' && args.name === 'success') return { version, notes: 'QA changes' };
            if (command === 'update_command' && args.name === 'status') return { current_version: '0.6.0-rc.3' };
            if (command === 'update_command' && args.name === 'check') return { status: 'up_to_date', channel: 'stable' };
            if (command === 'cloud' && args.name === 'directory') return { players: [], more: false };
            if(command==='farm_capture'&&args.name==='status')return {session:null,activeJob:null,ready:false,config:{slots:[],interval:3,maxDelta:1000000,delivery:false,reportRegion:null}};
            return null;
        } };
    }, version);
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    await page.locator('.simple-balance.lg-host .lg-view').waitFor();
    const refraction=await page.locator('.simple-balance.lg-host .lg-view').evaluate(node=>getComputedStyle(node).backdropFilter);
    assert.match(refraction,/url\(/,'The Liquid Glass library must install its displacement filter');
    await page.evaluate(()=>{document.documentElement.dataset.neon='on';document.documentElement.dataset.neonAnimation='on';document.documentElement.dataset.glassIdle='0'});
    const contour=await page.locator('.simple-balance').evaluate(node=>getComputedStyle(node,'::after').animationName);
    assert.match(contour,/neon-contour/);
    assert.equal(await page.locator('.workspace').evaluate(node=>getComputedStyle(node).scrollbarWidth),'none');
    await page.evaluate(()=>{document.documentElement.dataset.neon='off';document.documentElement.dataset.neonAnimation='off'});
    await page.evaluate(()=>document.documentElement.dataset.liquid='off');
    await page.locator('.simple-balance.lg-host').waitFor({state:'detached'});
    await page.evaluate(()=>document.documentElement.dataset.liquid='on');
    await page.locator('.simple-balance.lg-host .lg-view').waitFor();
    const banner = page.getByRole('complementary', { name: 'Обновление установлено' });
    await banner.getByRole('heading').waitFor();
    for (const width of [360, 1280]) {
        for (const scale of [1, 1.5]) {
            await page.setViewportSize({ width, height: 800 });
            await page.evaluate(scale => document.documentElement.style.setProperty('--ui-scale', scale), scale);
            const boxes = await banner.evaluate(node => {
                const title = node.querySelector('h2');
                const button = node.querySelector('.update-dismiss');
                return [node.getBoundingClientRect().toJSON(), title.getBoundingClientRect().toJSON(), button.getBoundingClientRect().toJSON()];
            });
            assert.ok(boxes[1].right + 4 <= boxes[2].left, `Title obscures close button at ${width}px/${scale}`);
            assert.ok(boxes[0].left >= 0 && boxes[0].right <= width);
        }
    }
    await banner.getByRole('button', { name: 'Закрыть' }).click();
    await page.setViewportSize({width:1280,height:800});
    await page.evaluate(()=>document.documentElement.style.setProperty('--ui-scale','1'));
    const navigation=page.locator('.bottom-nav');
    let activeMaterial;
    for(const name of ['Сегодня','Цели','Перекуп','Фарм','Ещё','Сегодня']){
        await navigation.getByRole('button',{name,exact:true}).click();
        await navigation.locator('button.active').filter({hasText:name}).waitFor();
        await page.locator('.bottom-nav.lg-host .lg-view').waitFor();
        await page.waitForTimeout(260);
        const marker=await navigation.evaluate(nav=>{
            const style=getComputedStyle(nav,'::before');
            const button=nav.querySelector('button.active');
            const transform=new DOMMatrixReadOnly(style.transform);
            return {material:style.backgroundImage,layer:style.zIndex,buttonLayer:getComputedStyle(button).zIndex,
                offset:nav.getBoundingClientRect().left+nav.clientLeft+parseFloat(style.left)+transform.m41-button.getBoundingClientRect().left,
                size:parseFloat(style.width)-button.getBoundingClientRect().width};
        });
        activeMaterial??=marker.material;
        assert.equal(marker.material,activeMaterial,`${name} uses a different active-tab material`);
        assert.equal(marker.layer,'0');assert.equal(marker.buttonLayer,'1');
        assert.ok(Math.abs(marker.offset)<2&&Math.abs(marker.size)<2,`${name} active marker is misaligned`);
    }
    await navigation.getByRole('button',{name:'Фарм',exact:true}).click();
    const job=page.getByLabel('Работа для автоучёта');
    await job.selectOption('Таксист');
    await page.getByText('Распознавание отчётов этой работы в разработке',{exact:true}).waitFor();
    await page.getByText('Распознавание отчётов этой работы в разработке',{exact:true}).click();
    await page.getByRole('button',{name:'Помочь на GitHub'}).waitFor();
    assert.equal(await page.getByText('Отчёт дальнобойщика',{exact:true}).count(),0);
    await job.selectOption('Дальнобойщик');
    assert.equal(await page.getByText('Отчёт дальнобойщика',{exact:true}).count(),1);
    await page.getByRole('button', { name: 'Ещё', exact: true }).click();
    await page.getByRole('button', { name: 'Игроки', exact: true }).click();
    const selector = page.getByRole('combobox', { name: 'Игровой сервер' });
    await page.keyboard.press('Tab');
    await selector.focus();
    assert.deepEqual(await selector.evaluate(node => {
        const style = getComputedStyle(node);
        return [node.matches(':focus-visible'), style.outlineWidth, style.outlineOffset];
    }), [true, '2px', '-2px']);
    for (const [locale, more, settings, close, check, current, income, incomeTitle, amount, save] of [
        ['uk', 'Ще', 'Налаштування', 'Закрити', 'Перевірити оновлення', 'Встановлено актуальну версію стабільного каналу.', 'Дохід','Новий дохід','Сума, $','Записати'],
        ['en', 'More', 'Settings', 'Close', 'Check for updates', 'The latest stable release is installed.', 'Income','New income','Amount, $','Record'],
        ['kk', 'Қосымша', 'Баптаулар', 'Жабу', 'Жаңартуларды тексеру', 'Тұрақты арнаның соңғы нұсқасы орнатылған.', 'Кіріс','Жаңа кіріс','Сома, $','Жазу'],
    ]) {
        await page.goto(`http://127.0.0.1:${server.address().port}?testLocale=${locale}`);
        await page.locator('.update-banner').getByRole('button', { name: close, exact: true }).click();
        await page.getByRole('button',{name:income,exact:true}).click();
        const form=page.getByRole('dialog');
        await form.getByRole('heading',{name:incomeTitle,exact:true}).waitFor();
        await form.getByLabel(amount,{exact:true}).waitFor();
        await form.getByRole('button',{name:save,exact:true}).waitFor();
        await form.getByRole('button',{name:close,exact:true}).click();
        await page.getByRole('button', { name: more, exact: true }).click();
        await page.getByRole('button', { name: settings, exact: true }).click();
        await page.getByRole('button', { name: check, exact: true }).click();
        await page.getByRole('status').filter({ hasText: current }).waitFor();
    }
    console.log('PASS notification spacing, server selector focus, localized finance forms and stable update results');
} finally {
    await browser?.close();
    server.close();
}
