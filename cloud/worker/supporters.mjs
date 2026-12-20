const CURRENCIES=new Set(['USD','EUR','UAH','KZT']);
const DEFAULT_TIERS=[{name:'Supporter',cents:100},{name:'Silver Supporter',cents:500},{name:'Gold Supporter',cents:1000},{name:'Diamond Supporter',cents:2500},{name:'Legendary Supporter',cents:5000}];
const encoder=new TextEncoder();
const integer=(value,min,max)=>Number.isSafeInteger(value)&&value>=min&&value<=max;
const identity=value=>typeof value==='string'&&/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(value);
const reference=value=>typeof value==='string'&&/^[A-Za-z0-9_.:-]{1,120}$/.test(value);
const nickname=value=>typeof value==='string'&&value.trim().length>0&&[...value].length<=40&&!/[<>\x00-\x1f]/.test(value);
const now=()=>Math.floor(Date.now()/1000);
const reply=(body,status=200)=>Response.json(body,{status,headers:{'Cache-Control':'no-store','Access-Control-Allow-Origin':'*'}});

export function convertMinor(amount,num,den){
  if(!integer(amount,0,100000000)||!integer(num,1,1000000000)||!integer(den,1,1000000000))throw Error('invalid money');
  const cents=(BigInt(amount)*BigInt(num)+BigInt(den)/2n)/BigInt(den);
  if(cents>BigInt(Number.MAX_SAFE_INTEGER))throw Error('overflow');
  return Number(cents);
}

export async function historicalRate(currency,date,fetcher=fetch){
  if(!CURRENCIES.has(currency)||!/^\d{8}$/.test(date))throw Error('invalid rate lookup');
  if(currency==='USD')return {num:1,den:1,source:'USD'};
  const rate=async code=>{
    if(code==='UAH')return 1000000;
    const url=new URL('https://bank.gov.ua/NBUStatService/v1/statdirectory/exchangeNew');
    url.searchParams.set('json','');url.searchParams.set('valcode',code);url.searchParams.set('date',date);
    const response=await fetcher(url,{redirect:'error',signal:AbortSignal.timeout(10000)});
    if(!response.ok)throw Error('rate unavailable');
    const data=await response.json();const expected=`${date.slice(6,8)}.${date.slice(4,6)}.${date.slice(0,4)}`;
    const row=Array.isArray(data)&&data.find(item=>item.cc===code&&item.exchangedate===expected);
    const decimal=String(row?.rate??'');
    if(!/^\d+(?:\.\d{1,6})?$/.test(decimal))throw Error('invalid rate');
    const [whole,fraction='']=decimal.split('.');const scaled=Number(whole)*1000000+Number(fraction.padEnd(6,'0'));
    if(!integer(scaled,1,1000000000))throw Error('invalid rate');return scaled;
  };
  const [num,den]=await Promise.all([rate(currency),rate('USD')]);
  return {num,den,source:`NBU exchangeNew ${date}`};
}

async function matchesSecret(value,secret){
  if(typeof value!=='string'||typeof secret!=='string'||secret.length<32||value.length>256)return false;
  const [left,right]=await Promise.all([value,secret].map(item=>crypto.subtle.digest('SHA-256',encoder.encode(item))));
  const a=new Uint8Array(left),b=new Uint8Array(right);let diff=0;for(let i=0;i<a.length;i++)diff|=a[i]^b[i];return diff===0;
}

async function body(request){
  const text=await request.text();if(text.length>12000)throw Error('invalid body');return JSON.parse(text);
}

async function audit(db,action,subject){
  await db.prepare('INSERT INTO support_audit VALUES(?,?,?,?)').bind(crypto.randomUUID(),action,subject,now()).run();
}

async function tiers(db){
  const row=await db.prepare("SELECT value FROM support_config WHERE key='tiers'").first();
  return row?JSON.parse(row.value):DEFAULT_TIERS;
}

async function hall(db,test,period){
  const cutoff=period==='month'?Math.floor(Date.UTC(new Date().getUTCFullYear(),new Date().getUTCMonth(),1)/1000):0;
  const result=await db.prepare(`SELECT i.participant,i.nickname,i.anonymous,i.hide_amount,p.paid_at,p.amount,p.rate_num,p.rate_den,
    COALESCE((SELECT SUM(r.amount) FROM support_refunds r WHERE r.provider=p.provider AND r.transaction_id=p.transaction_id),0) AS refunded,
    m.nickname AS moderated_name,COALESCE(m.hidden,0) AS hidden
    FROM support_payments p JOIN support_intents i ON i.id=p.intent LEFT JOIN support_moderation m ON m.participant=i.participant
    WHERE p.test=? ORDER BY p.paid_at,p.transaction_id`).bind(test).all();
  const people=new Map(),recent=[];
  for(const payment of result.results){
    if(payment.refunded>=payment.amount||payment.hidden)continue;
    const cents=convertMinor(payment.amount-payment.refunded,payment.rate_num,payment.rate_den);
    let person=people.get(payment.participant);
    if(!person){person={id:payment.participant,name:'',anonymous:false,hiddenAmount:false,total:0,period:0,first:payment.paid_at};people.set(payment.participant,person);}
    person.anonymous||=Boolean(payment.anonymous);person.hiddenAmount||=Boolean(payment.hide_amount);
    person.name=person.anonymous?'':payment.moderated_name??payment.nickname;
    person.total+=cents;if(!Number.isSafeInteger(person.total))throw Error('overflow');
    if(payment.paid_at>=cutoff){person.period+=cents;recent.push({participant:payment.participant,cents,at:payment.paid_at});}
  }
  const levels=await tiers(db);
  const founders=new Set([...people.values()].sort((a,b)=>a.first-b.first||a.id.localeCompare(b.id)).slice(0,25).map(person=>person.id));
  const rank=[...people.values()].filter(person=>person.period>0).sort((a,b)=>b.period-a.period||a.first-b.first||a.id.localeCompare(b.id));
  const display=person=>({name:person.anonymous?null:person.name,amount:person.hiddenAmount?null:person.period,anonymous:person.anonymous,
    status:levels.filter(level=>person.total>=level.cents).at(-1)?.name??null,founding:founders.has(person.id)});
  return {count:people.size,leaders:rank.slice(0,100).map(display),recent:recent.reverse().slice(0,20).map(item=>{
    const person=people.get(item.participant);return {name:person.anonymous?null:person.name,amount:person.hiddenAmount?null:item.cents,anonymous:person.anonymous,at:item.at};
  })};
}

async function createIntent(db,data){
  if(!identity(data.participant)||!nickname(data.nickname)||!CURRENCIES.has(data.currency)||!integer(data.amount,1,100000000)||typeof data.anonymous!=='boolean'||typeof data.hideAmount!=='boolean'||(data.claimable!==undefined&&typeof data.claimable!=='boolean'))return reply({error:'invalid_request'},400);
  const id=crypto.randomUUID();
  await db.prepare('INSERT INTO support_intents VALUES(?,?,?,?,?,?,?,?,?,1)').bind(id,data.participant,data.nickname.trim(),+data.anonymous,+data.hideAmount,data.currency,data.amount,'fixture',now()+3600).run();
  if(!data.claimable)return reply({id,test:true,expires:now()+3600});
  const code=Array.from(crypto.getRandomValues(new Uint8Array(32)),byte=>byte.toString(16).padStart(2,'0')).join('');
  const expires=now()+30*86400;
  await db.prepare('INSERT INTO support_claims(intent,proof,expires) VALUES(?,?,?)').bind(id,await claimProof(code),expires).run();
  return reply({id,test:true,expires:now()+3600,claimCode:code,claimExpires:expires});
}

async function claimProof(code){
  return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',encoder.encode(code))),byte=>byte.toString(16).padStart(2,'0')).join('');
}

// Test harness only. A live adapter must supply a server-authenticated profile ID.
async function claim(db,data){
  if(!identity(data.participant)||typeof data.code!=='string'||!/^[a-f0-9]{64}$/.test(data.code))return reply({error:'invalid_request'},400);
  const accepted=await db.prepare(`UPDATE support_claims SET claimed_by=?,claimed_at=?
    WHERE proof=? AND expires>=? AND claimed_by IS NULL
      AND EXISTS(SELECT 1 FROM support_payments p WHERE p.intent=support_claims.intent AND p.test=1
        AND COALESCE((SELECT SUM(r.amount) FROM support_refunds r WHERE r.provider=p.provider AND r.transaction_id=p.transaction_id),0)<p.amount)
    RETURNING intent`).bind(data.participant,now(),await claimProof(data.code),now()).first();
  return accepted?reply({claimed:true}):reply({error:'invalid_or_used_claim'},409);
}
async function confirm(db,data){
  if(!identity(data.intent)||!reference(data.transaction)||!integer(data.amount,1,100000000)||!CURRENCIES.has(data.currency)||!integer(data.num,1,1000000000)||!integer(data.den,1,1000000000)||!integer(data.paidAt,1,now()+60))return reply({error:'invalid_request'},400);
  const usd=convertMinor(data.amount,data.num,data.den);
  const existing=await db.prepare("SELECT intent,amount,currency FROM support_payments WHERE provider='fixture' AND transaction_id=?").bind(data.transaction).first();
  if(existing)return reply({confirmed:existing.intent===data.intent&&existing.amount===data.amount&&existing.currency===data.currency,duplicate:true},existing.intent===data.intent&&existing.amount===data.amount&&existing.currency===data.currency?200:409);
  const inserted=await db.prepare(`INSERT OR IGNORE INTO support_payments SELECT 'fixture',?,i.id,?,i.amount,i.currency,?,?,'fixture',?,NULL,NULL,1
    FROM support_intents i WHERE i.id=? AND i.test=1 AND i.provider='fixture' AND i.amount=? AND i.currency=? AND i.expires>=? RETURNING transaction_id`)
    .bind(data.transaction,data.paidAt,data.num,data.den,usd,data.intent,data.amount,data.currency,data.paidAt).first();
  if(!inserted)return reply({error:'invalid_or_used_intent'},409);
  return reply({confirmed:true,usdCents:usd});
}

async function refund(db,data){
  if(!reference(data.provider)||!reference(data.transaction)||!reference(data.refund)||!integer(data.amount,1,100000000))return reply({error:'invalid_request'},400);
  const existing=await db.prepare('SELECT transaction_id,amount FROM support_refunds WHERE provider=? AND refund_id=?').bind(data.provider,data.refund).first();
  if(existing)return reply({refunded:existing.transaction_id===data.transaction&&existing.amount===data.amount,duplicate:true},existing.transaction_id===data.transaction&&existing.amount===data.amount?200:409);
  const inserted=await db.prepare(`INSERT OR IGNORE INTO support_refunds SELECT p.provider,?,p.transaction_id,?,? FROM support_payments p
    WHERE p.provider=? AND p.transaction_id=? AND p.test=1 AND COALESCE((SELECT SUM(amount) FROM support_refunds r WHERE r.provider=p.provider AND r.transaction_id=p.transaction_id),0)+?<=p.amount RETURNING refund_id`)
    .bind(data.refund,data.amount,now(),data.provider,data.transaction,data.amount).first();
  if(!inserted)return reply({error:'invalid_refund'},409);
  return reply({refunded:true});
}

export async function supporters(request,env){
  const url=new URL(request.url),path=url.pathname;
  if(path==='/supporters'&&request.method==='GET'){
    if(!env.SUPPORTERS)return reply({configured:false,providers:[],leaders:[],recent:[],count:null});
    return reply({configured:true,providers:[],...(await hall(env.SUPPORTERS,0,url.searchParams.get('period')))});
  }
  if(!env.SUPPORTERS)return reply({error:'unconfigured'},503);
  if(!await matchesSecret(request.headers.get('authorization')?.replace(/^Bearer /,''),env.SUPPORTERS_ADMIN_KEY))return reply({error:'unauthorized'},401);
  const db=env.SUPPORTERS;
  try{
    if(path==='/supporters/admin/ledger'&&request.method==='GET'){
      const payments=await db.prepare('SELECT p.*,i.participant,i.nickname,i.anonymous,i.hide_amount FROM support_payments p JOIN support_intents i ON i.id=p.intent ORDER BY p.paid_at DESC LIMIT 1000').all();
      const refunds=await db.prepare('SELECT * FROM support_refunds ORDER BY refunded_at DESC LIMIT 1000').all();
      const events=await db.prepare('SELECT * FROM support_audit ORDER BY created_at DESC LIMIT 1000').all();
      return reply({payments:payments.results,refunds:refunds.results,audit:events.results,tiers:await tiers(db)});
    }
    if(path==='/supporters/admin/tiers'&&request.method==='POST'){
      const data=await body(request);
      if(!Array.isArray(data)||data.length!==5||data.some((level,index)=>!nickname(level.name)||!integer(level.cents,1,10000000)||(index>0&&level.cents<=data[index-1].cents)))return reply({error:'invalid_tiers'},400);
      await db.prepare("INSERT INTO support_config VALUES('tiers',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value").bind(JSON.stringify(data)).run();await audit(db,'tiers','supporters');return reply({ok:true});
    }
    if(path==='/supporters/admin/moderate'&&request.method==='POST'){
      const data=await body(request);if(!identity(data.participant)||!nickname(data.nickname)||typeof data.hidden!=='boolean')return reply({error:'invalid_request'},400);
      await db.prepare('INSERT INTO support_moderation VALUES(?,?,?) ON CONFLICT(participant) DO UPDATE SET nickname=excluded.nickname,hidden=excluded.hidden').bind(data.participant,data.nickname,+data.hidden).run();await audit(db,'moderate',data.participant);return reply({ok:true});
    }
    if(env.SUPPORTERS_TEST_MODE!=='1')return reply({error:'disabled'},403);
    if(path==='/supporters/test/hall'&&request.method==='GET')return reply(await hall(db,1,url.searchParams.get('period')));
    if(request.method!=='POST')return reply({error:'not_found'},404);
    if(path==='/supporters/test/intent')return await createIntent(db,await body(request));
    if(path==='/supporters/test/confirm'&&await matchesSecret(request.headers.get('x-fixture-secret'),env.SUPPORTERS_FIXTURE_SECRET))return await confirm(db,await body(request));
    if(path==='/supporters/test/claim'&&await matchesSecret(request.headers.get('x-fixture-secret'),env.SUPPORTERS_FIXTURE_SECRET))return await claim(db,await body(request));
    if(path==='/supporters/test/refund')return await refund(db,await body(request));
    return reply({error:'not_found'},404);
  }catch{return reply({error:'invalid_request'},400);}
}
