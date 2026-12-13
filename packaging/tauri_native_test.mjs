import {createRequire} from 'node:module';
const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
import assert from 'node:assert/strict';
import {mkdirSync} from 'node:fs';
import {resolve} from 'node:path';
const [, , port,mode,output]=process.argv;
const browser=await chromium.connectOverCDP('http://127.0.0.1:'+port,{timeout:15000});
const context=browser.contexts()[0];
const page=context.pages()[0]??await context.waitForEvent('page');
page.setDefaultTimeout(10000);
const errors=[];
page.on('pageerror',error=>errors.push(error.message));
mkdirSync(output,{recursive:true});
const screenshot=name=>page.screenshot({path:resolve(output,name+'.png'),animations:'disabled'});
async function navigate(name){
  await page.getByRole('navigation').getByRole('button',{name,exact:true}).click();
  await page.getByRole('main',{name,exact:true}).waitFor();
}
async function form(title,submit,fields){
  const dialog=page.getByRole('dialog').filter({hasText:title});
  await dialog.waitFor();
  for(const [label,value] of Object.entries(fields)) await dialog.getByLabel(label,{exact:true}).fill(value);
  await dialog.getByRole('button',{name:submit,exact:true}).click();
  await dialog.waitFor({state:'hidden'});
}
try{
  if(mode==='primary'){
    await page.getByRole('heading',{name:'Добро пожаловать',exact:true}).waitFor();
    await page.getByLabel('Игровой сервер').selectOption('Detroit');
    await page.getByLabel('Игровой никнейм').fill('Primary QA');
    await page.getByRole('button',{name:'Начать пользоваться',exact:true}).click();
    await page.getByRole('heading',{name:'Добро пожаловать, Primary QA',exact:true}).waitFor();
  }else if(mode==='fresh'){
    await page.getByRole('heading',{name:'Добро пожаловать',exact:true}).waitFor();
    assert.equal(await page.getByLabel('Игровой сервер').locator('option').count(),19);
    assert.equal(await page.locator('input[type=url]').count(),0);
    assert.equal(await page.getByText(/очередь|SQLite|конфликт/i).count(),0);
    await page.getByRole('button',{name:'Уже есть профиль? Восстановить'}).click();
    await page.getByLabel('Код восстановления').waitFor();
    await screenshot('02-recover-profile');
    await page.getByRole('button',{name:'К первому запуску'}).click();
    await page.getByLabel('Игровой сервер').selectOption('Phoenix');
    await page.getByLabel('Игровой никнейм').fill('Shikami QA');
    await screenshot('01-onboarding');
    await page.getByRole('button',{name:'Продолжить без облака'}).click();
    await page.getByRole('heading',{name:'Добро пожаловать, Shikami QA',exact:true}).waitFor();
    await page.getByRole('button',{ name:'Доход',exact:true}).first().click();
    await form('Новый доход','Записать',{'Сумма, $':'250000'});
    await page.getByText('$250 000',{exact:true}).first().waitFor();
    await page.getByRole('button',{ name:'Расход',exact:true}).first().click();
    await form('Быстрый расход','Записать',{'Сумма, $':'6500','Категория':'Заправка'});
    await page.getByText('$243 500',{exact:true}).waitFor();
    await screenshot('03-today');
    await navigate('Склад');
    await page.getByRole('button',{name:'Покупка',exact:true}).click();
    await form('Новая покупка','Записать покупку',{'Название товара':'Диски','Цена покупки за штуку, $':'1000','Количество':'3'});
    await page.getByRole('heading',{name:'Диски',exact:true}).waitFor();
    await page.getByRole('button',{name:'Фото · Диски'}).click();
    const photo=page.getByRole('dialog').filter({hasText:'Фото · Диски'});
    const transfer=await page.evaluateHandle(async()=>{
      const canvas=document.createElement('canvas');canvas.width=128;canvas.height=96;
      const drawing=canvas.getContext('2d');drawing.fillStyle='#b8a4e8';drawing.fillRect(0,0,128,96);
      const blob=await new Promise(resolve=>canvas.toBlob(resolve,'image/png'));
      const input=new DataTransfer();input.items.add(new File([blob],'qa-photo.png',{type:'image/png'}));
      return input;
    });
    await photo.locator('.photo-drop').dispatchEvent('drop',{dataTransfer:transfer});
    await photo.getByRole('img',{name:'Диски'}).waitFor();
    await photo.getByRole('button',{name:'Закрыть',exact:true}).click();
    await photo.waitFor({state:'hidden'});

    await new Promise(r=>setTimeout(r,1100));
    await page.getByRole('button',{name:'Продать',exact:true}).click();
    const sale=page.getByRole('dialog').filter({hasText:'Новая продажа'});
    await sale.getByLabel('Цена продажи за штуку, $').fill('1800');
    await sale.getByRole('button',{name:'Проверить расчёт'}).click();
    await sale.getByText('Чистая прибыль').waitFor();
    await screenshot('04-sale');
    await sale.getByRole('button',{name:'Записать продажу'}).click();
    await sale.waitFor({state:'hidden'});
    await page.getByText('2 шт. · $2 000').waitFor();
    await screenshot('05-stock');
    await navigate('История');
    await page.getByText(/Диски.*шт/).first().waitFor();
    assert.equal(await page.getByText(/commission_bps/).count(),0);
    await screenshot('06-history');
    await navigate('Виджеты');
    const checkbox=page.getByRole('switch').first();
    const popup=context.waitForEvent('page');
    await checkbox.check();
    const balanceWidget=await popup;
    await balanceWidget.getByText('Баланс',{exact:true}).waitFor();
    await balanceWidget.screenshot({path:resolve(output,'21-widget-balance.png'),animations:'disabled'});
    await balanceWidget.getByRole('button',{name:'Закрыть окно'}).click();
    await navigate('Сегодня');
    const quickWindow=context.waitForEvent('page');
    await page.getByRole('button',{name:/Быстрое меню поверх игры/}).click();
    const quick=await quickWindow;
    await quick.getByRole('button',{name:'Доход',exact:true}).waitFor();
    await quick.screenshot({path:resolve(output,'22-quick-menu.png'),animations:'disabled'});
    await quick.getByRole('button',{name:'Расход',exact:true}).click();
    await quick.getByRole('heading',{name:'Быстрый расход'}).waitFor();
    const closed=quick.waitForEvent('close');
    await quick.getByRole('button',{name:'Закрыть окно'}).click();
    await closed;
    await navigate('Счета');
    await page.getByRole('button',{name:'Сверить',exact:true}).first().click();
    await page.getByRole('button',{name:'Сверить несколько счетов'}).click();
    await page.getByRole('heading',{name:'Сверка нескольких счетов'}).waitFor();
    await screenshot('23-reconcile');
    await page.getByRole('dialog').getByRole('button',{name:'Отмена'}).click();
    await navigate('Цели');
    await page.getByRole('button',{name:'Новая цель'}).click();
    await form('Новая цель','Сохранить',{'Название':'Автомобиль','Стоимость, $':'500000'});
    await page.getByRole('heading',{name:'Автомобиль'}).waitFor();
    for(const [name,file] of [['Перекуп','07-trade'],['Цели','08-goals'],['Фарм','09-farm'],['Счета','10-accounts'],['Доходы','11-income'],['Расходы','12-expense'],['Аренда','13-rentals'],['Аналитика','14-analytics'],['Игроки','15-players'],['Рейтинги','16-rankings'],['Достижения','17-achievements'],['Виджеты','18-widgets'],['Настройки','19-settings']]){
      await navigate(name);
      await screenshot(file);
    }
    await page.getByText('Расширенные технические настройки').click();
    await page.getByLabel('Адрес облачного API').waitFor();
  }else{
    await page.getByRole('heading',{name:'Добро пожаловать, Upgrade QA'}).waitFor();
    await page.getByText('$500',{exact:true}).first().waitFor();
    await screenshot('20-upgrade');
  }
  assert.deepEqual(errors,[]);
  console.log(JSON.stringify({mode,success:true,url:page.url(),pageErrors:errors}));
}finally{
  await browser.close();
}
