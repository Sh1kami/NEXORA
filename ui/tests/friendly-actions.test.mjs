import test from 'node:test';
import assert from 'node:assert/strict';
import {friendly,friendlyRouteHint} from '../src/friendly-actions.ts';

test('explicit record-making labels and distinct descriptions in all app locales',()=>{
  for(const locale of ['ru','uk','en','kk']){
    const actions=['recordIncome','recordExpense','recordPurchase','recordSale'].map(key=>friendly(locale,key));
    assert.equal(new Set(actions).size,4);
    assert.ok(actions.every(label=>typeof label==='string'&&label.trim().length>5));
    assert.notEqual(friendly(locale,'purchaseHint'),friendly(locale,'saleHint'));
    assert.notEqual(friendly(locale,'noStock'),friendly(locale,'saleHint'));
    assert.ok(friendly(locale,'linkExistingHint').length>40);
    for(const route of ['home','accounts','history','income','expense','analytics','goals','trade','vexora','stock','farm','assets','rentals','players','rankings','achievements','supporters','legal','assistant','profile','about','widgets','settings','more']){
      assert.ok(friendlyRouteHint(locale,route).length>=4,`${locale}: ${route}`);
    }
    assert.equal(friendlyRouteHint(locale,'not-a-route'),'');
    assert.equal(friendlyRouteHint(locale,'__proto__'),'');
  }
  assert.equal(friendly('ru','recordIncome'),'Записать доход');
  assert.equal(friendly('ru','recordExpense'),'Записать расход');
  assert.equal(friendly('ru','recordPurchase'),'Записать покупку');
  assert.equal(friendly('ru','stockSaleRecord'),'Учесть продажу');
});
