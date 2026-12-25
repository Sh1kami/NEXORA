import { money, type Workspace, type Account, type Money, type Row, type Stock, type Goal, type Farm, type Trade, type Rental } from './api';
import {uiText} from './ui-text';
import type {Locale} from './i18n';
import jobCatalog from '../../assets/majestic-jobs.json';
import {farmCapability} from './farm-mode';

export type Option={value:string;label:string};
export type Field={key:string;label:string;type?:'number'|'date'|'check'|'textarea'|'farm-job';options?:Option[];value?:string|boolean;required?:boolean;half?:boolean;placeholder?:string};
export const farmJobs=jobCatalog as {label:string;jobs:[string,number][]}[];
export const isFarmJob=(name:string)=>farmJobs.some(group=>group.jobs.some(([job])=>job===name));
export function jobLabel(locale:Locale,name:string){const canonical=name==='Автобусник'?'Водитель автобуса':name;return isFarmJob(canonical)?uiText(locale,canonical):name;}
export type FormSpec={name:string;title:string;description?:string;fields:Field[];extra?:Field[];values?:Record<string,string|boolean>;submit?:string;danger?:boolean};
const f=(key:string,label:string,opts:Partial<Field>={}):Field=>({key,label,...opts});
const num=(key:string,label:string,opts:Partial<Field>={}):Field=>f(key,label,{type:'number',...opts});
const opt=(key:string,label:string,opts:Partial<Field>={}):Field=>f(key,label,{required:false,...opts});
const flag=(key:string,label:string):Field=>f(key,label,{type:'check'});
const formatted=(value:Money|null|undefined)=>value==null?'':String(value);
const options=(items:{id:string;name:string}[]):Option[]=>items.map(item=>({value:item.id,label:item.name}));
const account=(w:Workspace,label='Счёт',key='account',chosen?:string)=>f(key,label,{
  options:w.accounts.map(a=>({value:a.id,label:a.name+' · '+money(a.balance)})),
  value:chosen??w.accounts.find(a=>a.id===w.lastAccount)?.id??w.accounts[0]?.id??''
});
const date=()=>opt('date','Дата операции',{type:'date'});
const comment=()=>opt('comment','Комментарий',{type:'textarea'});
export const confirm=(name:string,title:string,description:string,values:FormSpec['values'],danger=false):FormSpec=>
  ({name,title,description,values,fields:[],submit:'Подтвердить',danger});
export function entry(w:Workspace,type:string,row?:Row):FormSpec {
  const title={income:'Новый доход',expense:'Быстрый расход',opening:'Начальный баланс',transfer:'Перевод между счетами'}[type]??'Изменить операцию';
  const fields=[num('amount','Сумма, $',{placeholder:'0'}),account(w,type==='transfer'?'Со счёта':'Счёт')];
  if(type==='transfer') fields.push(account(w,'На счёт','target',w.accounts[1]?.id));
  let values:FormSpec['values']={type};
  const extra=[date(),comment()];
  if(row){
    fields.splice(1,fields.length-1);
    if(row.debit_id)fields.push(account(w,'Счёт списания','debit',row.debit_id));
    if(row.credit_id)fields.push(account(w,'Счёт зачисления','credit',row.credit_id));
    values={id:row.id,version:String(row.version),amount:String(row.amount),date:new Date(row.date*1000).toISOString().slice(0,10),category:row.category,comment:row.comment};
  } else if(type==='income'||type==='expense') {
    extra.push(opt('session','Сессия фарма',{options:w.farm.filter(s=>s.state!=='Cancelled').map(s=>({value:s.id,label:s.title}))}));
  }
  return {name:row?'entry-edit':'entry',title:row?'Изменить операцию':title,fields:[...fields,opt('category','Категория',{placeholder:type==='expense'?'Заправка, еда, ремонт…':'Например, работа'})],extra,values,submit:'Записать'};
}
export function reconcile(w:Workspace,chosen?:Account):FormSpec {
  return {name:'reconcile',title:'Сверить баланс',description:'Сравните сумму в игре с остатком выбранного счёта.',
    fields:[account(w,'Счёт','account',chosen?.id),num('actual','Фактический баланс, $'),
      opt('reason','Причина расхождения',{options:[{value:'adjustment',label:'Техническая корректировка'},{value:'unrecorded',label:'Неучтённый доход или расход'}]})],
    submit:'Подтвердить'};
}
export function stock(w:Workspace,sale:boolean,product?:Stock):FormSpec {
  const productOptions=options(w.stock.filter(p=>!sale||p.units>0));
  const fields=[
    ...(sale?[f('product','Товар со склада',{options:productOptions,value:product?.id??''})]:
      [f('title','Название товара',{value:product?.name??''})]),
    num('amount',sale?'Цена продажи за штуку, $':'Цена покупки за штуку, $',{half:true}),
    num('units','Количество',{half:true,value:'1'}),
    account(w,sale?'Счёт зачисления':'Счёт списания'),
  ];
  return {name:sale?'stock-sell':'stock-buy',title:sale?'Новая продажа':'Новая покупка',fields,
    values:{product:product?.id??''},extra:sale?[num('commission','Комиссия, сотые процента',{required:false,placeholder:'300 = 3%'}),opt('buyer','Покупатель')]:
      [num('costs','Дополнительные расходы на партию, $',{required:false}),opt('product','Пополнить существующий товар',{options:productOptions})],
    submit:sale?'Записать продажу':'Записать покупку'};
}
export function goal(w:Workspace,item?:Goal):FormSpec {
  return {name:item?'goal-edit':'goal-add',title:item?'Изменить цель':'Новая цель',
    fields:[f('title','Название'),num('amount','Стоимость, $'),flag('enabled','Сделать главной целью')],
    values:item?{id:item.id,title:item.name,amount:String(item.price),description:item.description,category:item.category,
      desiredDate:item.desired_date??'',enabled:item.main,priority:String(item.priority)}:undefined,
    extra:[opt('description','Описание',{type:'textarea'}),opt('category','Категория'),opt('desiredDate','Желаемая дата',{type:'date'}),
      opt('priority','Приоритет',{options:[{value:'0',label:'Низкий'},{value:'1',label:'Обычный'},{value:'2',label:'Высокий'}],value:'1'})]};
}
export const purchaseGoal=(w:Workspace,item:Goal):FormSpec=>({name:'goal-purchase',title:'Подтвердить покупку цели',
  description:item.name,values:{id:item.id},fields:[num('amount','Фактическая цена, $',{value:String(item.price)}),account(w)]});
export const createAccount=(item?:Account):FormSpec=>({name:item?'account-edit':'account-add',title:item?'Изменить счёт':'Новый счёт',
  values:item?{id:item.id,title:item.name,enabled:item.available}:{enabled:true},fields:[f('title','Название счёта'),flag('enabled','Включать в доступный баланс')]});
export const startFarm=(w:Workspace,selected?:string):FormSpec=>({name:'farm-start',title:'Начать фарм',fields:[
  f('title','Работа',{type:'farm-job',value:(selected??w.favoriteFarm)==='Автобусник'?'Водитель автобуса':(selected??w.favoriteFarm??'')}),
  account(w),flag('favorite','Выбирать эту работу в следующий раз'),
  f('autoCapture','Автоучёт заработка по HUD',{type:'check',value:false}),
  f('showWidget','Отобразить виджет фарма',{type:'check',value:w.farmWidget??false})],submit:'Начать сессию'});
/** The existing posting command atomically writes and links a single entry.
 * Do not allow a backdated midnight to fall outside the session boundary. */
export function farmEntry(w:Workspace,item:Farm,type:'income'|'expense'):FormSpec {
  const form=entry(w,type);
  return {...form,description:item.title,values:{...form.values,session:item.id,account:item.account,category:item.title},
    extra:form.extra?.filter(field=>field.key!=='session'&&field.key!=='date')};
}
export const finishFarm=(w:Workspace,item:Farm):FormSpec=>{
  const actual=num('actual','Фактический остаток, $',{required:false});
  const manual=farmCapability(item.title).mode==='manual';
  return {name:'farm-state',title:'Завершить фарм',description:item.title,
    values:{id:item.id,state:'2',expected:formatted(w.accounts.find(a=>a.id===item.account)?.balance)},
    fields:manual?[]:[actual],extra:manual?[actual]:undefined,submit:'Завершить сессию'};
};
export const editFarm=(item:Farm):FormSpec=>({name:'farm-edit',title:'Изменить сессию',values:{id:item.id,title:item.title,comment:item.comment,seconds:String(item.active_seconds)},
  fields:[f('title','Название'),comment(),...(item.state==='Finished'?[num('seconds','Активное время в секундах',{required:false})]:[])]});
export const depositAdd=():FormSpec=>({name:'deposit-add',title:'Открыть вклад',
  fields:[f('title','Название'),num('rate','Ставка, сотые процента',{half:true,placeholder:'100 = 1%'}),num('period','Период, дней',{half:true,value:'30'}),
    flag('compound','Капитализация'),flag('enabled','Включать в доступный баланс')]});
export const depositEntry=(w:Workspace,item:string,type:string):FormSpec=>({name:'deposit-entry',title:{in:'Пополнить вклад',out:'Снять со вклада',interest:'Записать проценты'}[type]??'Операция по вкладу',
  values:{id:item,type},fields:[num('amount','Сумма, $'),...(type==='interest'?[]:[account(w)])],extra:[date(),comment()]});
export const legacyTrade=(w:Workspace,mode:string,item?:Trade):FormSpec=>{
  if(mode==='edit'&&item)return {name:'trade-edit',title:'Изменить сделку',fields:[f('title','Название'),num('amount','Сумма покупки, $'),num('sale','Сумма продажи, $',{required:false}),flag('enabled','Архивировать')],
    values:{id:item.id,version:String(item.version),title:item.title,amount:String(item.purchase),sale:formatted(item.sale),enabled:item.removed,
      category:item.details.category,comment:item.details.note,seller:item.details.seller,sellerStatic:item.details.seller_static,buyer:item.details.buyer,buyerStatic:item.details.buyer_static},
    extra:[opt('category','Категория'),comment(),opt('seller','Продавец'),opt('sellerStatic','Static ID продавца'),opt('buyer','Покупатель'),opt('buyerStatic','Static ID покупателя')]};
  return {name:'trade-'+mode,title:{add:'Индивидуальная покупка',sell:'Продать товар',expense:'Расход по сделке'}[mode]??'Сделка',values:{id:item?.id??''},
    fields:[...(mode==='add'?[f('title','Название')]:[]),num('amount','Сумма, $'),account(w)],extra:[date(),opt('category','Категория'),comment(),...(mode==='add'?[opt('seller','Продавец'),opt('sellerStatic','Static ID продавца')]:[])]};
};
const assetCategories=['Транспортное средство','Дом','Квартира','Гараж','Офис','Бизнес','Другое'];
export const rentalAsset=(asset?:Workspace['assets'][number]['asset']):FormSpec=>({name:asset?'rental-asset-edit':'rental-asset',title:asset?'Изменить имущество':'Добавить имущество',
  values:asset?{id:asset.id,title:asset.title,amount:String(asset.value),category:asset.category}:undefined,
  fields:[f('title','Название'),num('amount','Стоимость, $',{value:'0'}),opt('category','Категория',{options:[...new Set([...assetCategories,asset?.category??''].filter(Boolean))].map(value=>({value,label:value}))})]});
export const rentalStart=(id:string):FormSpec=>({name:'rental-start',title:'Новый договор',values:{id},
  fields:[f('renter','Арендатор'),opt('staticId','Static ID'),num('amount','Ставка, $'),num('period','Период, дней',{half:true,value:'7'}),num('days','Срок, дней',{half:true,value:'7'})],extra:[date()]});
export const rentalExtend=(item:Rental):FormSpec=>({name:'rental-extend',title:'Продлить аренду',values:{id:item.id,due:String(item.due)},fields:[num('days','Дополнительные дни',{value:'7'})]});
export const rentalEntry=(w:Workspace,item:Rental,expense:boolean):FormSpec=>({name:'rental-entry',title:expense?'Расход по аренде':'Получен платёж',values:{id:item.id,enabled:expense},
  fields:[num('amount','Сумма, $'),account(w)],extra:[date(),comment()]});
