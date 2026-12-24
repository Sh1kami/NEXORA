// Provider intake is not a checkout, payout service, or automatic award.
// Keep authenticated provider reports in a private reconciliation inbox.
// Official protocols: https://wiki.wayforpay.com/en/view/852102 and
// https://help.ko-fi.com/hc/en-us/articles/360004162298-Does-Ko-fi-have-an-API-or-webhook.
// No unsigned nickname, email, card details, dates, fee or payment redirect
// can authorize a public supporter entry.
import {createHash,createHmac,timingSafeEqual} from 'node:crypto';
import {Buffer} from 'node:buffer';

const MAX_BODY=32768;
const DONATELLO_RESERVED=new Set(['main','open','rules','individuals','verification','terms','privacy','about','contacts','login','register','customer-account','faq','blog','api','dashboard','help','support','pricing','fop','en','uk','ru']);
const CURRENCIES=new Set(['USD','EUR','UAH','KZT']);
const reference=value=>typeof value==='string'&&/^[A-Za-z0-9_.:-]{1,120}$/.test(value);
const plain=(value,pattern)=>typeof value==='string'&&pattern.test(value);
const integer=(value,min,max)=>Number.isSafeInteger(value)&&value>=min&&value<=max;
const now=()=>Math.floor(Date.now()/1000);
const response=(data,status=200)=>Response.json(data,{status,headers:{'Cache-Control':'no-store'}});
const digest=value=>createHash('sha256').update(value).digest('hex');
const mac=(algorithm,secret,value)=>createHmac(algorithm,secret).update(value).digest('hex');

function signatureMatches(expected,supplied){
  if(typeof supplied!=='string'||supplied.length!==expected.length||!/^([0-9a-f]{2})+$/i.test(supplied))return false;
  return timingSafeEqual(Buffer.from(expected,'hex'),Buffer.from(supplied,'hex'));
}

function validSecret(secret){
  return typeof secret==='string'&&secret.length>=16&&secret.length<=256&&!/[\x00-\x1f\x7f]/.test(secret);
}

// These are public, hosted creator pages only, never arbitrary URLs or
// provider dashboards. An operator must independently verify ownership.
export function verifiedPaymentLink(id,value){
  if(typeof value!=='string'||value.length>200)return null;
  let url;
  try{url=new URL(value);}catch{return null;}
  if(url.protocol!=='https:'||url.username||url.password||url.port||url.search||url.hash)return null;
  if(id==='donatello'&&url.hostname==='donatello.to'&&/^\/[A-Za-z0-9_-]{1,80}\/?$/.test(url.pathname)&&
      !DONATELLO_RESERVED.has(url.pathname.replace(/^\/|\/$/g,'').toLowerCase()))return url.href;
  if(id==='wayforpay'&&url.hostname==='secure.wayforpay.com'&&/^\/donate\/[A-Za-z0-9_-]{1,80}\/?$/.test(url.pathname))return url.href;
  if(id==='kofi'&&['ko-fi.com','www.ko-fi.com'].includes(url.hostname)&&/^\/[A-Za-z0-9_-]{1,80}\/?$/.test(url.pathname))return url.href;
  if(id==='mono-jar'&&url.hostname==='send.monobank.ua'&&/^\/jar\/[A-Za-z0-9]{1,80}\/?$/.test(url.pathname))return url.href;
  return null;
}

function providerConfig(env,id){
  if(env.SUPPORTERS_PROVIDER_INTAKE!=='1'||!env.SUPPORTERS)return null;
  // APPROVED is an explicit operator attestation of provider eligibility and
  // ownership. PayPal's current integration eligibility classifies Ukraine
  // as send-only. Do not set KOFI_APPROVED without actual written approval.
  // Donatello's creator rules explicitly restrict primarily AI-developed apps.
  // No public technical webhook contract was verified. Only an explicitly
  // approved and owner-verified creator page with manual reconciliation.
  if(id==='donatello'&&env.SUPPORTERS_DONATELLO_APPROVED==='1'&&env.SUPPORTERS_MANUAL_REVIEW==='1'){
    return {id,label:'Donatello',url:verifiedPaymentLink(id,env.SUPPORTERS_DONATELLO_URL)};
  }
  if(id==='wayforpay'&&env.SUPPORTERS_WAYFORPAY_APPROVED==='1'&&
      reference(env.SUPPORTERS_WAYFORPAY_MERCHANT)&&validSecret(env.SUPPORTERS_WAYFORPAY_SECRET)){
    return {id,label:'WayForPay',merchant:env.SUPPORTERS_WAYFORPAY_MERCHANT,secret:env.SUPPORTERS_WAYFORPAY_SECRET,url:verifiedPaymentLink(id,env.SUPPORTERS_WAYFORPAY_URL)};
  }
  if(id==='kofi'&&env.SUPPORTERS_KOFI_APPROVED==='1'&&validSecret(env.SUPPORTERS_KOFI_TOKEN)){
    return {id,label:'Ko-fi',secret:env.SUPPORTERS_KOFI_TOKEN,url:verifiedPaymentLink(id,env.SUPPORTERS_KOFI_URL)};
  }
  if(id==='mono-jar'&&env.SUPPORTERS_MONO_JAR_APPROVED==='1'&&env.SUPPORTERS_MANUAL_REVIEW==='1'){
    // No API token, no account statement polling, no financial credentials.
    // The owner must obtain bank confirmation of permitted use first.
    return {id,label:'monobank Банка',url:verifiedPaymentLink(id,env.SUPPORTERS_MONO_JAR_URL)};
  }
  return null;
}

export async function publicSupportProviders(env){
  if(env.SUPPORTERS_PROVIDER_LINKS!=='1'||env.SUPPORTERS_PROVIDER_TEST_MODE!=='0'||env.SUPPORTERS_TEST_MODE==='1')return [];
  const providers=['donatello','wayforpay','kofi','mono-jar'].map(id=>providerConfig(env,id)).filter(p=>p?.url);
  if(!providers.length)return [];
  // An existing production D1 may not have received the additive migration.
  // Fail closed rather than advertise a payment flow with no receipt inbox.
  try{
    await env.SUPPORTERS.prepare('SELECT event_id FROM support_provider_events LIMIT 1').first();
    const schema=await env.SUPPORTERS.prepare("SELECT value FROM support_config WHERE key='provider_reconciliation_schema'").first();
    if(schema?.value!=='1')return [];
  }catch{return [];}
  return providers.map(({id,label,url})=>({id,label,url}));
}

// Parse a two-decimal supported currency without rounding. Other currencies
// must be explicitly enabled/reconciled before they enter our money ledger.
export function exactMinor(value,allowZero=false){
  if(typeof value!=='number'&&typeof value!=='string')throw Error('money');
  if(typeof value==='number'&&!Number.isFinite(value))throw Error('money');
  const text=String(value);
  if(!/^(?:0|[1-9]\d{0,6})(?:\.\d{1,2})?$/.test(text))throw Error('money');
  const [whole,fraction='']=text.split('.');
  const result=Number(whole)*100+Number(fraction.padEnd(2,'0'));
  if(!integer(result,allowZero?0:1,100000000))throw Error('money');
  return result;
}

export async function readRaw(request){
  const length=request.headers.get('content-length');
  if(length!==null&&(!/^\d{1,8}$/.test(length)||Number(length)>MAX_BODY))throw Error('body');
  if(!request.body)throw Error('body');
  const reader=request.body.getReader();const chunks=[];let size=0;
  try{
    while(true){
      const {done,value}=await reader.read();if(done)break;
      size+=value.byteLength;
      if(size>MAX_BODY){await reader.cancel();throw Error('body');}
      chunks.push(value);
    }
  }finally{reader.releaseLock();}
  const bytes=new Uint8Array(size);let offset=0;
  for(const chunk of chunks){bytes.set(chunk,offset);offset+=chunk.byteLength;}
  return bytes;
}

function parseJson(bytes){
  const data=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes));
  if(!data||typeof data!=='object'||Array.isArray(data))throw Error('body');
  return data;
}

// Only documented fields participate in the provider's HMAC. The other
// values (particularly processingDate, nickname and fee) are NOT authenticated
// by this signature, so they are intentionally not used or stored.
export function verifyWayForPay(data,config){
  if(data.merchantAccount!==config.merchant||!reference(data.orderReference)||
      !CURRENCIES.has(data.currency)||!plain(data.transactionStatus,/^[A-Za-z][A-Za-z0-9]{0,40}$/))throw Error('invalid');
  const reason=String(data.reasonCode);
  if((typeof data.reasonCode!=='number'&&typeof data.reasonCode!=='string')||!/^\d{1,5}$/.test(reason))throw Error('invalid');
  // Provider documents a masked number. Never accept a full PAN even solely
  // for signature verification.
  const authCode=data.authCode===null?'':data.authCode;
  const cardPan=data.cardPan===null?'':data.cardPan;
  if(!plain(authCode,/^[A-Za-z0-9_-]{0,40}$/)||!plain(cardPan,/^(?:[0-9Xx*]{1,32})?$/)||
      (cardPan!==''&&!/[*Xx]/.test(cardPan)))throw Error('invalid');
  const amount=exactMinor(data.amount,true);
  const signed=[data.merchantAccount,data.orderReference,String(data.amount),data.currency,
    authCode,cardPan,data.transactionStatus,reason].join(';');
  if(!signatureMatches(mac('md5',config.secret,signed),data.merchantSignature))return null;
  const successful=data.transactionStatus==='Approved'&&reason==='1100'&&amount>0;
  const refund=['Refunded','Voided','RefundInProcessing'].includes(data.transactionStatus);
  return {
    provider:'wayforpay',
    event_id:digest(JSON.stringify([data.orderReference,data.transactionStatus,reason,amount,data.currency])),
    transaction_id:data.orderReference,
    kind:successful?'payment_reported':refund?'refund_reported':'status_reported',
    status:data.transactionStatus,
    amount_minor:amount,currency:data.currency,provider_at:null
  };
}

// Ko-fi's official help article includes the payment payload example at
// https://help.ko-fi.com/hc/article_attachments/41131794746269. It shows a
// verification_token, message_id and kofi_transaction_id, NOT an HMAC.
// This is bearer-token authentication: no arbitrary raw payloads are trusted
// without matching the secret. Validate exact dashboard delivery format in
// isolated QA before enabling; current help page gives POST and 200/retries.
function parseKofi(raw){
  const text=new TextDecoder('utf-8',{fatal:true}).decode(raw);
  if(text.trimStart().startsWith('{'))return parseJson(raw);
  // Accept the traditional data=<JSON> transport only if there is exactly
  // one field. A dashboard test will verify the actual encoding.
  const form=new URLSearchParams(text);
  if([...form.keys()].length!==1||!form.has('data'))throw Error('invalid');
  return parseJson(new TextEncoder().encode(form.get('data')));
}

export function verifyKofi(raw,secret){
  const data=parseKofi(raw);
  if(typeof data.verification_token!=='string'||data.verification_token.length>256||
      !signatureMatches(digest(secret),digest(data.verification_token)))return {authenticated:false,event:null};
  if(!reference(data.message_id)||!reference(data.kofi_transaction_id)||typeof data.type!=='string')throw Error('invalid');
  if(data.type!=='Donation'||data.is_subscription_payment!==false)return {authenticated:true,event:null};
  if(!CURRENCIES.has(data.currency)||!plain(data.timestamp,/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,3})?Z$/))throw Error('invalid');
  const date=Math.floor(Date.parse(data.timestamp)/1000);
  if(!integer(date,1,now()+300))throw Error('invalid');
  const amount=exactMinor(data.amount);
  // The documented test sample does not carry a live/test marker. Therefore
  // receipt intake remains unpublished and dashboard tests MUST use a separate
  // database/explicit test configuration. The operator checks actual settlement.
  return {authenticated:true,event:{
    provider:'kofi',
    event_id:digest(JSON.stringify([data.kofi_transaction_id,'Donation'])),
    transaction_id:data.kofi_transaction_id,
    kind:'payment_reported',status:'Donation',amount_minor:amount,currency:data.currency,provider_at:date
  }};
}

async function recordEvent(db,event,test){
  // Only normalized non-PII facts. A verified event does not establish
  // payout/settlement, grant anything, identify a NEXORA account, or make a
  // donor agree to public listing.
  const values=[event.provider,event.event_id,event.transaction_id,event.kind,event.status,
    event.amount_minor,event.currency,event.provider_at,test];
  const inserted=await db.prepare(`INSERT OR IGNORE INTO support_provider_events
    (provider,event_id,transaction_id,kind,status,amount_minor,currency,provider_at,test,received_at)
    VALUES(?,?,?,?,?,?,?,?,?,?) RETURNING event_id`).bind(...values,now()).first();
  if(inserted)return 'new';
  const existing=await db.prepare(`SELECT transaction_id,kind,status,amount_minor,currency,provider_at
    FROM support_provider_events WHERE provider=? AND event_id=? AND test=?`).bind(event.provider,event.event_id,test).first();
  return existing&&['transaction_id','kind','status','amount_minor','currency','provider_at'].every(key=>existing[key]===event[key])?'duplicate':'conflict';
}

function wayForPayAck(orderReference,secret){
  const status='accept',time=now();
  return response({orderReference,status,time,signature:mac('md5',secret,[orderReference,status,time].join(';'))});
}

export async function providerWebhook(request,env){
  const path=new URL(request.url).pathname;
  const id=path==='/supporters/webhook/wayforpay'?'wayforpay':path==='/supporters/webhook/kofi'?'kofi':null;
  if(id===null||request.method!=='POST')return response({error:'not_found'},404);
  const config=providerConfig(env,id);
  if(!config||!['0','1'].includes(env.SUPPORTERS_PROVIDER_TEST_MODE)||
      (env.SUPPORTERS_PROVIDER_TEST_MODE==='0'&&env.SUPPORTERS_TEST_MODE==='1'))return response({error:'disabled'},503);
  let event;
  try{
    const raw=await readRaw(request);
    if(id==='wayforpay'){
      event=verifyWayForPay(parseJson(raw),config);
      if(!event)return response({error:'unauthorized'},401);
    }else{
      const verified=verifyKofi(raw,config.secret);
      if(!verified.authenticated)return response({error:'unauthorized'},401);
      if(!verified.event)return response({ok:true,ignored:true});
      event=verified.event;
    }
  }catch{return response({error:'invalid_event'},400);}
  // Use separate test flag and per-provider test credentials in isolated QA
  // only. Ko-fi does not advertise a live-mode marker in the payload example;
  // dashboard test events MUST never be directed to a live environment.
  const test=env.SUPPORTERS_PROVIDER_TEST_MODE==='1'?1:0;
  let outcome;
  try{outcome=await recordEvent(env.SUPPORTERS,event,test);}
  catch{return response({error:'receipt_storage_unavailable'},503);}
  if(outcome==='conflict')return response({error:'receipt_conflict'},409);
  return id==='wayforpay'?wayForPayAck(event.transaction_id,config.secret):response({ok:true});
}
