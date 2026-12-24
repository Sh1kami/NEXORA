// Admin-only recording of an independently settled donation/refund.
// A callback or redirect is never proof of settlement, identity, or consent.
// This is an accounting record, not a checkout, transfer or refund operation.
import {readRaw} from './supporters-providers.mjs';

const CURRENCIES=new Set(['USD','EUR','UAH','KZT']);
const APPROVAL=Object.freeze({
  'manual':'SUPPORTERS_MANUAL_APPROVED',
  'donatello':'SUPPORTERS_DONATELLO_APPROVED',
  'wayforpay':'SUPPORTERS_WAYFORPAY_APPROVED',
  'kofi':'SUPPORTERS_KOFI_APPROVED',
  'mono-jar':'SUPPORTERS_MONO_JAR_APPROVED'
});
const integer=(v,min,max)=>Number.isSafeInteger(v)&&v>=min&&v<=max;
const reference=v=>typeof v==='string'&&/^[A-Za-z0-9_.:-]{1,120}$/.test(v);
const identity=v=>typeof v==='string'&&/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(v);
const nickname=v=>typeof v==='string'&&v.trim().length>0&&[...v].length<=40&&!/[<>\x00-\x1f\x7f]/.test(v);
const now=()=>Math.floor(Date.now()/1000);
const reply=(body,status=200)=>Response.json(body,{status,headers:{'Cache-Control':'no-store'}});
const bool=v=>typeof v==='boolean';
const allowed=(env,p)=>typeof p==='string'&&Object.hasOwn(APPROVAL,p)&&env[APPROVAL[p]]==='1';
const kyivDate=t=>{
  const fields=Object.fromEntries(new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Kyiv',year:'numeric',month:'2-digit',day:'2-digit'}).formatToParts(new Date(t*1000)).map(p=>[p.type,p.value]));
  return fields.year+fields.month+fields.day;
};

async function priorPayment(db,d){
  const row=await db.prepare(`SELECT p.amount,p.currency,p.paid_at,p.test,p.fee_minor,p.net_minor,p.usd_cents,
    i.participant,i.nickname,i.anonymous,i.hide_amount FROM support_payments p
    JOIN support_intents i ON i.id=p.intent WHERE p.provider=? AND p.transaction_id=?`).bind(d.provider,d.transaction).first();
  if(!row)return null;
  const same=row.test===0&&row.amount===d.amount&&row.currency===d.currency&&row.paid_at===d.paidAt&&
    row.fee_minor===d.feeMinor&&row.net_minor===d.netMinor&&row.participant===d.participant&&
    row.nickname===d.nickname&&row.anonymous===+d.anonymous&&row.hide_amount===+d.hideAmount;
  return same?reply({recorded:true,duplicate:true,usdCents:row.usd_cents}):reply({error:'receipt_conflict'},409);
}

async function reconcilePayment(db,input,{historicalRate,convertMinor}){
  if(!identity(input.participant)||!nickname(input.nickname)||!CURRENCIES.has(input.currency)||
      !integer(input.amount,1,100000000)||!integer(input.paidAt,1,now()+60)||
      !bool(input.anonymous)||!bool(input.hideAmount)||input.settlementReviewed!==true||
      input.identityReviewed!==true||input.publicationConsent!==true)return reply({error:'invalid_request'},400);
  // Even anonymous donations affect public counts: require informed consent.
  // Profile/role linking is separate; participant is solely an admin-reviewed
  // pseudonymous local key. Never infer a NEXORA profile from this field.
  const d={...input,nickname:input.anonymous?'Anonymous':input.nickname.trim(),
    feeMinor:input.feeMinor??null,netMinor:input.netMinor??null};
  if((d.feeMinor===null)!==(d.netMinor===null)||
    (d.feeMinor!==null&&(!integer(d.feeMinor,0,d.amount)||!integer(d.netMinor,0,d.amount)||
      d.feeMinor+d.netMinor!==d.amount)))return reply({error:'invalid_money'},400);

  const prior=await priorPayment(db,d);if(prior)return prior;
  // If a verified positive notification for this transaction is present, it
  // must agree with the independently reviewed statement. No event is required
  // because manual review must also support failed callbacks and manual-only
  // providers. A contradictory report requires investigation.
  const conflict=await db.prepare(`SELECT event_id FROM support_provider_events
    WHERE provider=? AND transaction_id=? AND test=0 AND kind='payment_reported'
    AND (amount_minor!=? OR currency!=?) LIMIT 1`).bind(d.provider,d.transaction,d.amount,d.currency).first();
  if(conflict)return reply({error:'receipt_conflict'},409);
  let rate,usd;
  try{
    rate=await historicalRate(d.currency,kyivDate(d.paidAt));
    usd=convertMinor(d.amount,rate.num,rate.den);
  }catch{return reply({error:'rate_unavailable'},503);}
  const id=crypto.randomUUID();
  try{
    // D1 batch is transactional; a unique transaction collision rolls back
    // intent and ledger insertion together. Additive DB triggers audit both.
    await db.batch([
      db.prepare(`INSERT INTO support_intents
        (id,participant,nickname,anonymous,hide_amount,currency,amount,provider,expires,test)
        VALUES(?,?,?,?,?,?,?,?,?,0)`).bind(id,d.participant,d.nickname,+d.anonymous,+d.hideAmount,d.currency,d.amount,d.provider,d.paidAt),
      db.prepare(`INSERT INTO support_payments
        (provider,transaction_id,intent,paid_at,amount,currency,rate_num,rate_den,rate_source,usd_cents,fee_minor,net_minor,test)
        VALUES(?,?,?,?,?,?,?,?,?,?,?,?,0)`).bind(d.provider,d.transaction,id,d.paidAt,d.amount,d.currency,rate.num,rate.den,rate.source,usd,d.feeMinor,d.netMinor)
    ]);
  }catch{
    // An exact duplicate is safe even when first and replay race. Unknown
    // storage failures are never reported as accepted.
    try{return await priorPayment(db,d)??reply({error:'receipt_storage_unavailable'},503);}
    catch{return reply({error:'receipt_storage_unavailable'},503);}
  }
  return reply({recorded:true,usdCents:usd});
}

async function reconcileRefund(db,d){
  if(!reference(d.refund)||!integer(d.amount,1,100000000)||
      !integer(d.refundedAt,1,now()+60)||d.settlementReviewed!==true)return reply({error:'invalid_request'},400);
  const prior=async()=>{
    const row=await db.prepare(`SELECT r.transaction_id,r.amount,r.refunded_at,p.test
      FROM support_refunds r JOIN support_payments p USING(provider,transaction_id)
      WHERE r.provider=? AND r.refund_id=?`).bind(d.provider,d.refund).first();
    if(!row)return null;
    return row.test===0&&row.transaction_id===d.transaction&&row.amount===d.amount&&row.refunded_at===d.refundedAt?
      reply({recorded:true,duplicate:true}):reply({error:'receipt_conflict'},409);
  };
  const previous=await prior();if(previous)return previous;
  const inserted=await db.prepare(`INSERT OR IGNORE INTO support_refunds
    (provider,refund_id,transaction_id,amount,refunded_at)
    SELECT p.provider,?,p.transaction_id,?,? FROM support_payments p
    WHERE p.provider=? AND p.transaction_id=? AND p.test=0 AND p.paid_at<=?
    AND COALESCE((SELECT SUM(amount) FROM support_refunds r WHERE r.provider=p.provider
      AND r.transaction_id=p.transaction_id),0)+?<=p.amount
    RETURNING refund_id`).bind(d.refund,d.amount,d.refundedAt,d.provider,d.transaction,d.refundedAt,d.amount).first();
  if(inserted)return reply({recorded:true});
  return await prior()??reply({error:'invalid_refund'},409);
}

export async function manualSupportReconciliation(request,env,deps){
  const path=new URL(request.url).pathname;
  const payment=path==='/supporters/admin/reconcile-payment';
  if((!payment&&path!=='/supporters/admin/reconcile-refund')||request.method!=='POST')return reply({error:'not_found'},404);
  const auth=request.headers.get('authorization');
  if(!auth?.startsWith('Bearer ')||!await deps.matchesSecret(auth.slice(7),env.SUPPORTERS_ADMIN_KEY))return reply({error:'unauthorized'},401);
  if(!env.SUPPORTERS||env.SUPPORTERS_MANUAL_REVIEW!=='1'||env.SUPPORTERS_PROVIDER_TEST_MODE!=='0'||
      env.SUPPORTERS_TEST_MODE==='1')return reply({error:'disabled'},503);
  let d;
  try{d=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(await readRaw(request)));}catch{return reply({error:'invalid_request'},400);}
  const keys=payment?['provider','transaction','amount','currency','paidAt','participant','nickname','anonymous','hideAmount',
    'feeMinor','netMinor','settlementReviewed','identityReviewed','publicationConsent']:
    ['provider','transaction','refund','amount','refundedAt','settlementReviewed'];
  if(!d||typeof d!=='object'||Array.isArray(d)||Object.keys(d).some(k=>!keys.includes(k))||!reference(d.transaction))return reply({error:'invalid_request'},400);
  if(!allowed(env,d.provider))return reply({error:'provider_not_approved'},403);
  // A previous D1 must be explicitly migrated before live reconciliation.
  // Check both the list and a marker which verifies the live audit triggers.
  try{
    await env.SUPPORTERS.prepare('SELECT event_id FROM support_provider_events LIMIT 1').first();
    const marker=await env.SUPPORTERS.prepare("SELECT value FROM support_config WHERE key='provider_reconciliation_schema'").first();
    if(marker?.value!=='1')return reply({error:'receipt_storage_unavailable'},503);
    return payment?await reconcilePayment(env.SUPPORTERS,d,deps):await reconcileRefund(env.SUPPORTERS,d);
  }catch{return reply({error:'receipt_storage_unavailable'},503);}
}
