import { invoke } from '@tauri-apps/api/core';
import { languages, type Locale } from './i18n';
import { uiText } from './ui-text';

export type Money = number | string;
export type Account = { id:string; name:string; balance:Money; available:boolean };
export type Goal = { id:string; name:string; price:Money; main:boolean; archived:boolean; completed:boolean; description:string; category:string; priority:number; desired_date:string|null; is_public:boolean; public_photo:boolean;forecast:number|null };
export type Stock = { id:string; name:string; units:number; cost:Money };
export type FarmTrip={id:string;observed_at:number;distance_m:number;duration_s:number;fuel_ml:number|null;payout:Money;cargo:string};
export type Farm = { id:string; title:string; state:'Running'|'Paused'|'Finished'|'Cancelled'; active_seconds:number; account:string; income:Money; expense:Money; net:Money; hourly:Money|null; comment:string;needsConfirmation?:boolean;trips?:FarmTrip[] };
export type Day = { unix_day:number; capital:Money; available:Money; income:Money; expense:Money; interest:Money; realized_trade:Money };
export type Row = {id:string; date:number; kind:number; amount:Money; debit:string|null; credit:string|null; debit_id:string|null; credit_id:string|null; category:string; comment:string; version:number};
export type TradeDetails = {category:string;note:string;seller:string;seller_static:string;buyer:string;buyer_static:string};
export type Trade = {id:string;title:string;purchase:Money;expenses:Money;sale:Money|null;profit:Money|null;removed:boolean;version:number;details:TradeDetails};
export type Deposit = {account:string;name:string;balance:Money;terms:{rate_bps:number;period_days:number;compound:boolean}};
export type Rental = {id:string;renter:string;static_id:string;rate:Money;period_days:number;due:number;ended:number|null;paid:Money;costs:Money};
export type Asset = {asset:{id:string;title:string;category:string;value:Money};rentals:Rental[]};
export type Achievement={id:string;name:string;category:string;progress:Money;target:Money};
export type Workspace={
  server:string;nickname:string|null;accounts:Account[];archived:Account[];capital:Money;available:Money;
  staticIdentity?:import('./static-identity').StaticStatus;
  deposits:Deposit[];goals:Goal[];stock:Stock[];trades:Trade[];
  trade:{in_stock:Money;revenue:Money;commission:Money;profit:Money;losses:Money;sales:number;profitable:number};
  farm:Farm[];assets:Asset[];days:Day[];achievements:Achievement[];lastReconciliation:number|null;
  game:boolean;advanced:boolean;lastAccount:string|null;cloudActive:boolean;templates:{title:string;amount:string;category:string;comment:string}[];
  favoriteFarm?:string|null;farmWidget?:boolean;farmCaptureReady?:boolean;
};
export type Boot={locale?:import('./i18n').Locale;server:string|null;nickname:string|null;cloudAvailable:boolean;cloudActive:boolean;cloudPromptDismissed?:boolean;recovery?:string;recoveryWritable?:boolean;backups?:string[]};
export type Payload=Record<string, unknown>;
export type VexoraState='not_installed'|'idle'|'running'|'starting'|'error'|'unavailable';
export type VexoraAccess={authorized:boolean;remaining_ms:number};
export type VexoraStatus={state:VexoraState;detail:string|null};
export type VexoraSession={url:string;token:string;generation:string};
export const api={
  boot:()=>invoke<Boot>('bootstrap'),
  vexoraAccess:()=>invoke<VexoraAccess>('get_vexora_access'),
  vexoraStatus:()=>invoke<VexoraStatus>('get_vexora_status'),
  vexoraStart:()=>invoke<VexoraSession>('start_vexora'),
  vexoraStop:()=>invoke<VexoraStatus>('stop_vexora'),
  appDetails:()=>invoke<{version:string;revision:string|null;builtAt:string|null;architecture:string;installed:boolean}>('app_details'),
  projectLink:(page:'website'|'project'|'developer'|'changes'|'issues'|'suggestion'|'support')=>invoke<void>('project_link',{page}),
  farmSuggestion:(job:string)=>invoke<void>('project_link',{page:'farm-suggestion',job}),
  workspace:()=>invoke<Workspace>('workspace'),
  history:(kind=0,query='',offset=0,sort='newest')=>invoke<Row[]>('history',{kind,query,offset,sort}),
  action:<T=unknown>(name:string,data:Payload={})=>invoke<T>('action',{name,data}),
  cloud:<T=unknown>(name:string,data:Payload={})=>invoke<T>('cloud',{name,data}),
  legal:<T=unknown>(name:string, data:Record<string,unknown>={})=>invoke<T>('legal',{name,data}),
  assistant:<T=unknown>(name:string, data:Record<string,unknown>={})=>invoke<T>('assistant',{name,data}),
  speech:<T=unknown>(name:string,data:Record<string,unknown>={})=>invoke<T>('speech',{name,data}),
  afkMonitor:<T=unknown>(name:string,data:Payload={})=>invoke<T>('afk_monitor',{name,data}),
  farmCapture:<T=unknown>(name:string,data:Payload={})=>invoke<T>('farm_capture',{name,data}),
  googleDrive:<T=unknown>(name:string,requestId?:string,confirmed?:boolean)=>invoke<T>('google_drive',{name,requestId,confirmed}),
  storage:<T=unknown>(name:string,data:Payload={})=>invoke<T>('storage',{name,data}),
  photo:(name:string,entity:string,id:string,bytes?:string)=>invoke<string|null>('photo',{name,entity,id,bytes}),
  native:<T=void>(name:string,data:Payload={})=>invoke<T>('native',{name,data}),
  preferences:()=>invoke<Record<string,string|boolean|null>>('preferences'),
};
export const servers=['New York','Detroit','Chicago','San Francisco','Atlanta','San Diego','Los Angeles','Miami',
  'Las Vegas','Washington','Dallas','Boston','Houston','Seattle','Phoenix','Denver','Portland','Orlando','Memphis'];
export const amount=(value:Money|null|undefined)=>BigInt(value ?? 0);
export const money=(value:Money|bigint|null|undefined, locale='ru-RU')=>{
  const n=BigInt(value ?? 0);
  return (n<0n?'−':'')+'$'+new Intl.NumberFormat(locale).format(n<0n?-n:n).replaceAll('\u00a0','\u202f');
};
export const net=(day?:Day)=>day?amount(day.income)-amount(day.expense)+amount(day.interest)+amount(day.realized_trade):0n;
export const progress=(numerator:Money,denominator:Money)=>{
  const n=amount(numerator),d=amount(denominator);
  return d<=0n?0:Math.min(100,Math.max(0,Number(n*1000n/d)/10));
};
export const signed=(value:Money|bigint, locale='ru-RU')=>(BigInt(value)>0n?'+':'')+money(value,locale);
export const date=(epoch:number|null, locale='ru-RU')=>epoch?new Intl.DateTimeFormat(locale,{dateStyle:'medium'}).format(epoch*1000):'—';
export const duration=(seconds:number)=>[Math.floor(seconds/3600),Math.floor(seconds/60)%60,seconds%60].map(n=>String(n).padStart(2,'0')).join(':');
export const message=(value:unknown)=>{
  const text=value instanceof Error?value.message:String(value);
  const locale=document.documentElement.lang;
  return Object.hasOwn(languages,locale)?uiText(locale as Locale,text):text;
};
export const kinds:Record<number,string>={1:'Начальный баланс',2:'Доход',3:'Расход',4:'Покупка товара',5:'Продажа товара',6:'Перевод',7:'Пополнение вклада',8:'Снятие вклада',9:'Проценты',10:'Корректировка',11:'Покупка цели'};
