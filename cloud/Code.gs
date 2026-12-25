const API_VERSION = 1;
const MAX_I64 = '9223372036854775807';
const MIN_I64 = '-9223372036854775808';
const MAX_BODY = 160000;
const MAX_IMAGE_BODY = 1500000;
const MAX_IMAGE_BYTES = 1048576;
const MAX_BATCH = 100;
const PAGE_SIZE = 30;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const SECRET = /^[a-f0-9]{64}$/;
const RENTAL_ENTITIES = new Set(['rentalAssets', 'rentalPhotos']);
const PRIVATE_ENTITIES = new Set([
  'accounts', 'transactions', 'goals', 'trades', 'farmSessions', 'farmTrips',
  'categories', 'achievements', 'settings', 'images'
].concat(Array.from(RENTAL_ENTITIES)));

function hiddenQa_(nicknameKey) {
  return nicknameKey.startsWith('nick:nexora_qa_');
}

// Run interactively from the Apps Script project bound to the private spreadsheet.
function initialize() {
  const sheet = SpreadsheetApp.getActiveSpreadsheet();
  if (!sheet) throw new Error('Откройте Apps Script из таблицы NEXORA.');
  const properties = PropertiesService.getScriptProperties();
  const existing = properties.getProperty('DATABASE_ID');
  if (existing && existing !== sheet.getId()) throw new Error('Уже привязана другая таблица.');
  const schema = {
    Users: ['nickname_key', 'nickname', 'server', 'owner_id', 'secret_hash','google_subject_hash','last_seen','static_claims_json'],
    SyncChanges: ['owner_id', 'batch_id', 'digest', 'changes_json', 'committed_at'],
    SchemaVersions: ['version'], PublicProfiles: ['owner_id', 'options_json'],
    Images: ['owner_id', 'media_id', 'file_id', 'sha256'],
    SharedGoals: ['goal_id','owner_id','server','title','target'],
    SharedGoalMembers: ['goal_id','member_id','contribution'],
    SharedGoalRequests: ['request_id','goal_id','sender_id','recipient_id','kind','state']
  };
  for (const [name, header] of Object.entries(schema)) {
    const tab = sheet.getSheetByName(name) || sheet.insertSheet(name);
    if(typeof tab.getMaxColumns==='function'&&tab.getMaxColumns()<header.length){
      const width=tab.getMaxColumns();tab.insertColumnsAfter(width,header.length-width);
    }
    if (!tab.getLastRow()) tab.appendRow(header);
    const actual = tab.getRange(1, 1, 1, header.length).getValues()[0];
    if (name === 'SyncChanges' && !actual[4] && header.slice(0, 4).every((value, i) => value === actual[i])) {
      tab.getRange(1, 5, 1, 1).setValue(header[4]);
      actual[4] = header[4];
    }
    if(name==='Users'&&!actual[5]&&header.slice(0,5).every((value,i)=>value===actual[i])){
      tab.getRange(1,6,1,1).setValue(header[5]);
      actual[5]=header[5];
    }
    if(name==='Users'&&!actual[6]&&header.slice(0,6).every((value,i)=>value===actual[i])){
      tab.getRange(1,7,1,1).setValue(header[6]);
      actual[6]=header[6];
    }
    if(name==='Users'&&!actual[7]&&header.slice(0,7).every((value,i)=>value===actual[i])){
      tab.getRange(1,8,1,1).setValue(header[7]);
      actual[7]=header[7];
    }
    if (!header.every((value, index) => value === actual[index])) {
      throw new Error('Несовместимая схема: ' + name);
    }
  }
  const versions = sheet.getSheetByName('SchemaVersions');
  if (versions.getLastRow() === 1) versions.appendRow([1]);
  if (versions.getLastRow() === 2) versions.appendRow([2]);
  if (versions.getLastRow() === 3) versions.appendRow([3]);
  properties.setProperty('DATABASE_ID', sheet.getId());
  properties.setProperty('NEXORA_SCHEMA_VERSION','3');
  properties.setProperty('NEXORA_STATIC_SCHEMA','1');
}

function doGet(event) {
  if(event&&event.parameter&&event.parameter.stats==='1')return response_(publicStatistics_());
  const properties = PropertiesService.getScriptProperties();
  const key = properties.getProperty('NEXORA_AI_GRANT_KEY');
  const initialized = Boolean(properties.getProperty('DATABASE_ID'));
  return response_({ ok: true, version: API_VERSION, rental_sync: true, farm_trip_sync:true, hidden_qa_profiles: true,
    initialized, image_storage_initialized: initialized && Boolean(properties.getProperty('IMAGE_FOLDER_ID')),
    ai_profile_grants: initialized && typeof key === 'string' && SECRET.test(key),
    account_deletion: initialized, shared_goals: properties.getProperty('NEXORA_SCHEMA_VERSION')==='3',
    google_recovery:true, owner_routing:true, public_statistics:true,
    static_locking: initialized && properties.getProperty('NEXORA_STATIC_SCHEMA')==='1',
    google_required: properties.getProperty('NEXORA_GOOGLE_REQUIRED')==='1' });
}

function publicStatistics_(){
  const cache=CacheService.getScriptCache();
  const cached=cache.get('public-statistics-v1');
  if(cached)return JSON.parse(cached);
  const id=PropertiesService.getScriptProperties().getProperty('DATABASE_ID');
  if(!id)return {ok:false,error:'not_initialized'};
  try{
    const users=SpreadsheetApp.openById(id).getSheetByName('Users');
    const profiles=rows_(users,7).filter(row=>typeof row[0]==='string'&&row[0].startsWith('nick:')&&!hiddenQa_(row[0])&&UUID.test(row[3]||''));
    const now=Math.floor(Date.now()/1000);
    const stats={ok:true,registered:profiles.length,online:profiles.filter(row=>Number.isSafeInteger(row[6])&&row[6]>=now-300&&row[6]<=now).length,window_seconds:300,checked:now};
    cache.put('public-statistics-v1',JSON.stringify(stats),30);
    return stats;
  }catch(_){return {ok:false,error:'temporarily_unavailable'};}
}

// Run once from the Apps Script editor when enabling the Google identity bridge.
function authorizeNexoraIdentityService() {
  const reply=UrlFetchApp.fetch('https://nexora-ai.nexora-shikami.workers.dev/quota',{
    method:'get',followRedirects:false,timeoutSeconds:10});
  if(reply.getResponseCode()!==200)throw new Error('Cloudflare identity service unavailable');
  console.log('NEXORA external HTTPS access authorized.');
}

function doPost(event) {
  try {
    const raw = event && event.postData && event.postData.contents;
    if (!raw || raw.length > MAX_IMAGE_BODY) return response_({ ok: false, error: 'invalid_request' });
    let request;
    try {
      request = JSON.parse(raw);
    } catch (_) {
      return response_({ ok: false, error: 'invalid_request' });
    }
    if (!request || request.version !== API_VERSION) {
      return response_({ ok: false, error: 'api_version' });
    }
    if (raw.length > MAX_BODY && request.action !== 'image_put') {
      return response_({ ok: false, error: 'invalid_request' });
    }
    if(request.action==='ai_grant')return response_(issueAiGrant_(request));
    if(request.action==='google_profile_status')return response_(googleProfileStatus_(request));
    if(request.action==='admin_panel_status'||request.action==='admin_panel_session')
      return response_(adminPanelRequest_(request));
    if(request.action==='identity_style_get'||request.action==='identity_style_set')
      return response_(identityStyleRequest_(request));
    const lock = LockService.getScriptLock();
    if (!lock.tryLock(5000)) return response_({ ok: false, error: 'busy' });
    // Hold the script lock only for the authenticated directory snapshot, not
    // for optional remote cosmetic metadata. Owner UUIDs stay in this private
    // context and are never included in the public directory response.
    const projection = request.action === 'players' || request.action === 'rankings' ? [] : null;
    let result;
    try {
      const dbId = PropertiesService.getScriptProperties().getProperty('DATABASE_ID');
      if (!dbId) return response_({ ok: false, error: 'not_initialized' });
      const db = SpreadsheetApp.openById(dbId);
      result = dispatch_(db, request, undefined, projection);
    } finally {
      lock.releaseLock();
    }
    if (result.ok && projection && projection.length) decorateSupporterBadges_(projection);
    return response_(result);
  } catch (_) {
    // Avoid logging request content or authentication material.
    return response_({ ok: false, error: 'temporarily_unavailable' });
  }
}

// Check the profile before the remote Google verifier, then release the global
// sync lock during that network request. Recheck credentials under the lock
// before issuing a grant, so rotation or deletion cannot race verification.
function issueAiGrant_(request){
  if(typeof request.secret!=='string'||!SECRET.test(request.secret))return {ok:false,error:'invalid_credentials'};
  if(!UUID.test(request.owner||'')||typeof request.body_hash!=='string'||!SECRET.test(request.body_hash))return {ok:false,error:'invalid_request'};
  const properties=PropertiesService.getScriptProperties();
  const database=properties.getProperty('DATABASE_ID');
  const key=properties.getProperty('NEXORA_AI_GRANT_KEY');
  if(!database)return {ok:false,error:'not_initialized'};
  if(typeof key!=='string'||!SECRET.test(key))return {ok:false,error:'ai_unavailable'};
  const lock=LockService.getScriptLock();
  if(!lock.tryLock(5000))return {ok:false,error:'busy'};
  try{
    const users=SpreadsheetApp.openById(database).getSheetByName('Users');
    const owner=rows_(users,7).find(row=>row[3]===request.owner);
    if(!owner||!equalDigest_('sha256:'+digest_(request.secret),owner[4]))return {ok:false,error:'unauthorized'};
    if(!permit_('ai-grant:'+request.owner,30))return {ok:false,error:'quota'};
  }finally{lock.releaseLock();}
  let verified;
  try{verified=googleSubject_(request.google_token);}catch(_){return {ok:false,error:'ai_identity_unavailable'};}
  if(!verified)return {ok:false,error:'google_required'};
  if(!lock.tryLock(5000))return {ok:false,error:'busy'};
  try{
    if(properties.getProperty('DATABASE_ID')!==database)return {ok:false,error:'busy'};
    return dispatch_(SpreadsheetApp.openById(database),request,verified);
  }finally{lock.releaseLock();}
}

// Primary sign-in can discover whether this verified Google account already has
// a linked NEXORA profile, without changing its credential or exposing its ID.
function googleProfileStatus_(request){
  const properties=PropertiesService.getScriptProperties();
  const database=properties.getProperty('DATABASE_ID');
  if(!database)return {ok:false,error:'not_initialized'};
  const lock=LockService.getScriptLock();
  if(!lock.tryLock(5000))return {ok:false,error:'busy'};
  try{if(!permit_('google-profile-status',120))return {ok:false,error:'quota'};}finally{lock.releaseLock();}
  let linked;
  try{linked=googleSubject_(request.google_token);}catch(_){return {ok:false,error:'temporarily_unavailable'};}
  if(!linked)return {ok:false,error:'google_required'};
  if(!lock.tryLock(5000))return {ok:false,error:'busy'};
  try{
    if(properties.getProperty('DATABASE_ID')!==database)return {ok:false,error:'busy'};
    const users=SpreadsheetApp.openById(database).getSheetByName('Users');
    return {ok:true,existing:rows_(users,6).some(row=>row[5]===linked)};
  }finally{lock.releaseLock();}
}

// Privileged authorization is deliberately independent of public cosmetics,
// supporter tiers, nicknames and client UI. Default is disabled. A separate
// session key is optional and must never equal any existing service/admin key.
function adminPanelConfig_(properties, issuing) {
  const owner=properties.getProperty('NEXORA_ADMIN_PROFILE_ID');
  const subject=properties.getProperty('NEXORA_ADMIN_GOOGLE_SUBJECT_HASH');
  const googleKey=properties.getProperty('NEXORA_AI_GRANT_KEY');
  if(properties.getProperty('NEXORA_ADMIN_PANEL_ENABLED')!=='1'||
    typeof owner!=='string'||!UUID.test(owner)||owner!==owner.toLowerCase()||
    typeof subject!=='string'||!SECRET.test(subject)||
    typeof googleKey!=='string'||!SECRET.test(googleKey))return null;
  const key=issuing?properties.getProperty('NEXORA_ADMIN_SESSION_KEY'):null;
  if(issuing&&(properties.getProperty('NEXORA_ADMIN_SESSION_ENABLED')!=='1'||
    typeof key!=='string'||!SECRET.test(key)||
    key===googleKey||
    key===properties.getProperty('SUPPORTERS_ADMIN_KEY')))return null;
  return {owner,subject,key,googleKey};
}
function sameAdminPanelConfig_(a,b){
  return Boolean(a&&b&&a.owner===b.owner&&a.subject===b.subject&&a.key===b.key&&a.googleKey===b.googleKey);
}
function adminPanelProfile_(db,config,profileHash){
  const users=rows_(db.getSheetByName('Users'),7);
  // Any duplicate or mismatched owner/subject pairing is corruption, not a
  // reason to choose the first matching nickname or recover a binding.
  const matches=users.filter(row=>row[3]===config.owner||row[5]===config.subject);
  if(matches.length!==1)return false;
  const person=matches[0];
  return person[3]===config.owner&&person[5]===config.subject&&
    typeof person[0]==='string'&&person[0].startsWith('nick:')&&!hiddenQa_(person[0])&&
    equalDigest_(profileHash,person[4]);
}
function adminPanelRequest_(request){
  const issuing=request.action==='admin_panel_session';
  const denied=()=>issuing?{ok:false,error:'unauthorized'}:{ok:true,authorized:false};
  if(typeof request.owner!=='string'||!UUID.test(request.owner)||
    typeof request.secret!=='string'||!SECRET.test(request.secret)||
    typeof request.google_token!=='string')return denied();
  const properties=PropertiesService.getScriptProperties();
  const database=properties.getProperty('DATABASE_ID');
  const config=adminPanelConfig_(properties,issuing);
  if(!database||!config||request.owner!==config.owner||(issuing&&config.key===request.secret))return denied();
  const profileHash='sha256:'+digest_(request.secret);
  const lock=LockService.getScriptLock();
  if(!lock.tryLock(5000))return {ok:false,error:'busy'};
  try{
    if(!sameAdminPanelConfig_(config,adminPanelConfig_(properties,issuing))||
      properties.getProperty('DATABASE_ID')!==database)return denied();
    if(!permit_('admin-panel-proof:'+config.owner,60))return {ok:false,error:'quota'};
    if(!adminPanelProfile_(SpreadsheetApp.openById(database),config,profileHash))return denied();
    if(!permit_((issuing?'admin-panel-session:':'admin-panel-status:')+config.owner,issuing?6:30))
      return {ok:false,error:'quota'};
  }finally{lock.releaseLock();}
  let identity;
  // Bypass the ordinary profile-token cache. The Google verifier checks
  // signature, exact audience, issuer, sub and live expiration afresh.
  try{identity=googleIdentityProof_(request.google_token,true);}
  catch(_){return {ok:false,error:'identity_unavailable'};}
  if(!identity||identity.subject!==config.subject)return denied();
  if(!lock.tryLock(5000))return {ok:false,error:'busy'};
  try{
    const current=adminPanelConfig_(properties,issuing);
    if(properties.getProperty('DATABASE_ID')!==database||
      !sameAdminPanelConfig_(config,current)||
      !adminPanelProfile_(SpreadsheetApp.openById(database),current,profileHash))return denied();
    const now=Math.floor(Date.now()/1000);
    if(identity.expires<=now)return denied();
    // Public-client status is only a launch affordance. No session or
    // administrative capability is returned or forwarded to the EXE.
    if(!issuing)return {ok:true,authorized:true};
    // Future private console, separately disabled by default. This narrow
    // session cannot mutate user data or payment/supporter records.
    const scope='supporters-read';
    const expiry=Math.min(now+120,identity.expires);
    const id=Utilities.getUuid().toLowerCase();
    if(expiry<=now||!UUID.test(id))return denied();
    const proof=['nexora-admin-v1',scope,now,expiry,id].join('.');
    // Bind the session to both configured identities without exposing either
    // identifier inside the returned Bearer string.
    const binding=[proof,current.owner,current.subject].join('.');
    const mac=Utilities.computeHmacSha256Signature(binding,current.key,Utilities.Charset.UTF_8)
      .map(byte=>('0'+(byte&255).toString(16)).slice(-2)).join('');
    return {ok:true,authorized:true,scope,expires:expiry,token:proof+'.'+mac};
  }finally{lock.releaseLock();}
}

// A private preference, never HTML, CSS, font URLs or client-defined colors.
const IDENTITY_STYLE_PRESETS = {
  gradient:['none','aurora','violet','ember','ocean','mint'],
  glow:['none','soft','bright'],
  shimmer:['none','subtle'],
  font:['default','inter','noto','display']
};
function normalizeIdentityStyle_(value){
  if(!value||typeof value!=='object'||Array.isArray(value)||Object.keys(value).length!==4)return null;
  const result={};
  for(const key of Object.keys(IDENTITY_STYLE_PRESETS)){
    if(!Object.prototype.hasOwnProperty.call(value,key)||!IDENTITY_STYLE_PRESETS[key].includes(value[key]))return null;
    result[key]=value[key];
  }
  return result;
}

function styleOwner_(owner,subject){
  try{
    const properties=PropertiesService.getScriptProperties();
    return UUID.test(owner||'')&&SECRET.test(subject||'')&&
      properties.getProperty('NEXORA_OWNER_PROFILE_ID')===owner&&
      properties.getProperty('NEXORA_OWNER_GOOGLE_SUBJECT_HASH')===subject;
  }catch(_){return false;}
}

// Exact authenticated, already linked account UUID. Do not hold the global
// sync lock while contacting Google verification or the optional badge bridge.
// Recheck database binding, account secret, linked subject and entitlement
// configuration under the lock before saving or returning a private style.
function identityStyleRequest_(request){
  const writing=request.action==='identity_style_set';
  if(typeof request.owner!=='string'||!UUID.test(request.owner)||typeof request.secret!=='string'||!SECRET.test(request.secret))
    return {ok:false,error:'invalid_credentials'};
  if(writing&&request.style!==null&&!normalizeIdentityStyle_(request.style))return {ok:false,error:'invalid_style'};
  const style=writing?normalizeIdentityStyle_(request.style):null;
  const properties=PropertiesService.getScriptProperties();
  const database=properties.getProperty('DATABASE_ID');
  if(!database)return {ok:false,error:'not_initialized'};
  const lock=LockService.getScriptLock();
  const denied=()=>writing&&style?{ok:false,error:'not_entitled',entitled:false,style:null}:{ok:true,entitled:false,style:null};
  const account=(db)=>rows_(db.getSheetByName('Users'),7).find(row=>row[3]===request.owner);
  const hash='sha256:'+digest_(request.secret);
  let linked=null;
  if(!lock.tryLock(5000))return {ok:false,error:'busy'};
  try{
    const person=account(SpreadsheetApp.openById(database));
    if(!person||!equalDigest_(hash,person[4]))return {ok:false,error:'unauthorized'};
    if(!permit_('identity-style:'+request.owner,30))return {ok:false,error:'quota'};
    // Existing Google linkage is necessary; this route cannot create or
    // change it, grant itself a badge, or style a hidden QA profile.
    if(!SECRET.test(person[5]||'')||hiddenQa_(person[0]))return denied();
    linked=person[5];
  }finally{lock.releaseLock();}
  let verified;
  try{verified=googleSubject_(request.google_token);}catch(_){return {ok:false,error:'identity_unavailable'};}
  if(verified!==linked)return {ok:false,error:'google_required'};

  const ownerProfile=styleOwner_(request.owner,linked);
  // Read fresh actual Worker entitlement, never a client-submitted tier.
  // The owner is independently verified in private server configuration.
  const bridge=ownerProfile?null:badgeBridgeConfig_();
  const tiers=bridge?supporterTiers_([request.owner.toLowerCase()],bridge):new Map();
  if(!lock.tryLock(5000))return {ok:false,error:'busy'};
  try{
    if(properties.getProperty('DATABASE_ID')!==database)return {ok:false,error:'busy'};
    const db=SpreadsheetApp.openById(database);
    const person=account(db);
    if(!person||!equalDigest_(hash,person[4])||person[5]!==linked||hiddenQa_(person[0]))
      return {ok:false,error:'unauthorized'};
    const entitled=styleOwner_(request.owner,linked)||
      (sameBadgeBridge_(bridge,badgeBridgeConfig_())&&tiers.has(request.owner.toLowerCase()));
    if(writing&&style&&!entitled)return denied();
    const stored=privacy_(db,request.owner);
    if(writing){
      if(style)stored.nicknameStyle=style;
      else delete stored.nicknameStyle; // An authenticated owner can clear a stale preference.
      if(!writePrivacy_(db,request.owner,stored))return {ok:false,error:'not_initialized'};
    }
    return {ok:true,entitled,style:entitled?normalizeIdentityStyle_(stored.nicknameStyle):null};
  }finally{lock.releaseLock();}
}

function dispatch_(db, request, verifiedGoogle, badgeProjection) {
  const nickname = typeof request.nickname === 'string' ? request.nickname.normalize('NFKC').trim() : '';
  if (!/^[\p{L}\p{N}_ -]{3,32}$/u.test(nickname) || typeof request.secret !== 'string'
      || !SECRET.test(request.secret)) {
    return { ok: false, error: 'invalid_credentials' };
  }
  const nicknameKey = "nick:" + nickname.toLowerCase();
  const users = db.getSheetByName('Users');
  const allUsers = staticUsersRows_(users);
  if (request.action === 'google_recover') {
    if (!permit_('google-recovery-attempt',120)) return {ok:false,error:'quota'};
    const linked = googleSubject_(request.google_token);
    if (!linked) return {ok:false,error:'google_required'};
    const index = allUsers.findIndex(row => row[5] === linked);
    if (index < 0) return {ok:false,error:'google_profile_missing'};
    if (!permit_('google-recovery:'+linked, 6)) return {ok:false,error:'quota'};
    const row=allUsers[index];
    users.getRange(index+2,5,1,1).setValue('sha256:'+digest_(request.secret));
    SpreadsheetApp.flush();
    return Object.assign({ok:true,owner:row[3],nickname:JSON.parse(row[1]),server:JSON.parse(row[2]),rental_sync:true,farm_trip_sync:true}, staticIdentityReply_(db,row,JSON.parse(row[2])));
  }
  const sharedAction = typeof request.action === 'string' && request.action.startsWith('shared_goal_');
  const byOwner = typeof request.owner === 'string' && UUID.test(request.owner);
  const personOffset = allUsers.findIndex(row => byOwner ? row[3] === request.owner : row[0] === nicknameKey);
  const person = allUsers[personOffset];
  const hash = digest_(request.secret);
  const requireGoogle = PropertiesService.getScriptProperties().getProperty('NEXORA_GOOGLE_REQUIRED')==='1';
  if (request.action === 'delete_account' && request.confirm === true && UUID.test(request.owner || '') && !person) {
    const receipt = CacheService.getScriptCache().get('deleted:' + digest_(request.owner + ':' + request.secret));
    if (receipt === '1') return { ok: true, owner: request.owner };
  }
  if (request.action === 'register' && !person) {
    if (byOwner) return {ok:false,error:'unauthorized'};
    if (!permit_('registration', 24)) return { ok: false, error: 'quota' };
    const server = request.server;
    if (typeof server !== 'string' || !/^[\p{L}\p{N}][\p{L}\p{N}_ -]{0,63}$/u.test(server)) {
      return { ok: false, error: 'invalid_server' };
    }
    const owner = Utilities.getUuid();
    let linked='';
    if(requireGoogle || request.google_token){
      linked=googleSubject_(request.google_token);
      if(!linked)return {ok:false,error:'google_required'};
      if(allUsers.some(row=>row[5]===linked))return {ok:false,error:'google_already_linked'};
    }
    const row=[nicknameKey,JSON.stringify(nickname),JSON.stringify(server),owner,'sha256:'+hash,linked,Math.floor(Date.now()/1000),''];
    const requiresStatic=PropertiesService.getScriptProperties().getProperty('NEXORA_STATIC_REQUIRED')==='1';
    if (hasStaticConfirmation_(request) || requiresStatic) {
      if (!hasStaticConfirmation_(request)) return {ok:false,error:'static_id_required'};
      const result=prepareStaticClaim_(db,allUsers,row,server,request);
      if (!result.ok) return result;
      row[7]=JSON.stringify(result.claims);
    }
    // One authoritative row binds nickname, credential and confirmed static.
    // A retry after an interrupted response uses the same owner and claim.
    users.appendRow(staticColumnPresent_(db)?row:row.slice(0,7));
    SpreadsheetApp.flush();
    return Object.assign({ok:true,owner,nickname,server,rental_sync:true,farm_trip_sync:true},staticIdentityReply_(db,row,server));
  }
  if (!person || !equalDigest_("sha256:" + hash, person[4])) {
    return { ok: false, error: request.action === 'register' ? 'nickname_unavailable' : 'unauthorized' };
  }
  const owner = person[3];
  let googleIdentity=null;
  if (!permit_('account:' + owner, 120)) return { ok: false, error: 'quota' };
  if (request.action === 'delete_account') {
    if (request.confirm !== true || request.owner !== owner) return { ok: false, error: 'invalid_request' };
    return deleteAccount_(db, owner, request.secret);
  }
  const grantKey = request.action === 'ai_grant' ? PropertiesService.getScriptProperties().getProperty('NEXORA_AI_GRANT_KEY') : null;
  if (request.action === 'ai_grant') {
    if (request.owner !== owner || typeof request.body_hash !== 'string' || !SECRET.test(request.body_hash)) return {ok:false,error:'invalid_request'};
    if (typeof grantKey !== 'string' || !SECRET.test(grantKey)) return {ok:false,error:'ai_unavailable'};
  }
  // AI always requires Google identity, including during migration of legacy sync clients.
  if(requireGoogle || person[5] || request.google_token || request.action==='ai_grant'){
    const linked=request.action==='ai_grant'&&typeof verifiedGoogle==='string'&&SECRET.test(verifiedGoogle)?verifiedGoogle:googleSubject_(request.google_token);
    if(!linked)return {ok:false,error:'google_required'};
    if(person[5]&&person[5]!==linked)return {ok:false,error:'google_mismatch'};
    if(!person[5]){
      if(allUsers.some(item=>item[5]===linked))return {ok:false,error:'google_already_linked'};
      users.getRange(personOffset+2,6,1,1).setValue(linked);
      SpreadsheetApp.flush();
    }
    googleIdentity=linked;
  }
  if (sharedAction) return sharedGoal_(db, person, request);
  if (request.action === 'register' || request.action === 'authenticate') {
    const seen=Math.floor(Date.now()/1000);
    if(!hiddenQa_(person[0])&&(!Number.isSafeInteger(person[6])||seen-person[6]>=60))users.getRange(personOffset+2,7,1,1).setValue(seen);
    const server=JSON.parse(person[2]);
    if(request.action==='register' && hasStaticConfirmation_(request)){
      if(serverKey_(request.server)!==serverKey_(server))return {ok:false,error:'invalid_server'};
      const result=commitStaticClaim_(db,users,allUsers,person,personOffset,server,request);
      if(!result.ok)return result;
    }
    return Object.assign({ok:true,owner,nickname:JSON.parse(person[1]),server,rental_sync:true,farm_trip_sync:true},staticIdentityReply_(db,person,server));
  }
  if (request.action === 'ai_grant') {
    const exp = Math.floor(Date.now() / 1000) + 90;
    // Re-registering a deleted profile must not reset the daily AI account quota.
    const quotaOwner=googleIdentity.slice(0,32).replace(/^(........)(....)(....)(....)(............)$/,'$1-$2-$3-$4-$5');
    const scope = ['nexora-ai-v1', quotaOwner, Utilities.getUuid(), exp, request.body_hash].join('.');
    const signature = Utilities.computeHmacSha256Signature(scope, grantKey, Utilities.Charset.UTF_8);
    const proof = signature.map(byte => ('0' + (byte & 255).toString(16)).slice(-2)).join('');
    return { ok: true, token: scope + '.' + proof };
  }
  if (request.action === 'rotate_key') {
    if (typeof request.next_secret !== 'string' || !SECRET.test(request.next_secret)
        || equalDigest_('sha256:' + digest_(request.next_secret), person[4])) {
      return { ok: false, error: 'invalid_credentials' };
    }
    users.getRange(personOffset + 2, 5, 1, 1).setValue('sha256:' + digest_(request.next_secret));
    SpreadsheetApp.flush();
    return { ok: true, owner };
  }
  if (request.action === 'profile_server') {
    if (typeof request.server !== 'string' || !/^[\p{L}\p{N}][\p{L}\p{N}_ -]{0,63}$/u.test(request.server)) {
      return { ok: false, error: 'invalid_server' };
    }
    // Old clients may switch without a new claim during the transition; an
    // existing claim on either server is never cleared or replaced. A modern
    // client confirms the target ID first, and retries are idempotent.
    if(hasStaticConfirmation_(request)){
      const result=commitStaticClaim_(db,users,allUsers,person,personOffset,request.server,request);
      if(!result.ok)return result;
    }
    users.getRange(personOffset + 2, 3, 1, 1).setValue(JSON.stringify(request.server));
    SpreadsheetApp.flush();
    return Object.assign({ok:true,owner,server:request.server},staticIdentityReply_(db,person,request.server));
  }
  if (request.action === 'profile_nickname') {
    const next = typeof request.next_nickname === 'string' ? request.next_nickname.normalize('NFKC').trim() : '';
    if (!/^[\p{L}\p{N}_ -]{3,32}$/u.test(next)) return { ok: false, error: 'invalid_credentials' };
    const nextKey = 'nick:' + next.toLowerCase();
    if (allUsers.some(row => row[0] === nextKey && row[3] !== owner)) return { ok: false, error: 'nickname_unavailable' };
    if (hiddenQa_(nicknameKey) !== hiddenQa_(nextKey) || hiddenQa_(person[0]) !== hiddenQa_(nextKey)) return { ok: false, error: 'invalid_credentials' };
    users.getRange(personOffset + 2, 1, 1, 2).setValues([[nextKey, JSON.stringify(next)]]);
    SpreadsheetApp.flush();
    return { ok: true, owner, nickname: next, server: JSON.parse(person[2]), rental_sync: true, farm_trip_sync:true };
  }
  const log = db.getSheetByName('SyncChanges');
  if (request.action === 'image_put' || request.action === 'image_get') {
    return imageRequest_(db, owner, request);
  }
  if (request.action === 'public_goal_image') return publicGoalImage_(db, allUsers, log, request);
  if (request.action === 'privacy_get') return { ok: true, options: visiblePrivacy_(privacy_(db, owner)) };
  if (request.action === 'privacy_set') return savePrivacy_(db, owner, request.options);
  if (request.action === 'profile_static') {
    const server=typeof request.server==='string'?request.server:JSON.parse(person[2]);
    if(!validStaticServer_(server))return {ok:false,error:'invalid_server'};
    if(hasStaticConfirmation_(request)){
      if(serverKey_(server)!==serverKey_(JSON.parse(person[2])))return {ok:false,error:'invalid_server'};
      const result=commitStaticClaim_(db,users,allUsers,person,personOffset,server,request);
      if(!result.ok)return result;
    }
    return Object.assign({ok:true},staticIdentityReply_(db,person,server));
  }
  if (request.action === 'public_static') return staticId_(db, owner, JSON.parse(person[2]), request);
  if (request.action === 'players' || request.action === 'rankings') {
    return publicDirectory_(db, users, log, owner, request, badgeProjection);
  }
  if (request.action === 'pull') return pull_(log, owner, request.after, request.rental_sync === true,request.farm_trip_sync===true);
  if (request.action === 'push') return push_(log, owner, request);
  return { ok: false, error: 'unknown_action' };
}

// Run under the existing script lock. Scrub the history in place to preserve every
// other user's global cursor and base revisions. The user row is removed last.
function deleteAccount_(db, owner, secret) {
  const users = db.getSheetByName('Users');
  const log = db.getSheetByName('SyncChanges');
  const publicProfiles = db.getSheetByName('PublicProfiles');
  const images = db.getSheetByName('Images');
  if (!users || !log || !publicProfiles || !images) return { ok: false, error: 'not_initialized' };
  const folderId = PropertiesService.getScriptProperties().getProperty('IMAGE_FOLDER_ID');
  const ownedImages = rows_(images, 4).filter(row => row[0] === owner);
  if (ownedImages.length && !folderId) return { ok: false, error: 'image_storage_not_initialized' };
  if (folderId) {
    const folder = DriveApp.getFolderById(folderId);
    // Include a file saved immediately before an interrupted image_put journal append.
    const files = folder.getFiles();
    const selected=[];
    while (files.hasNext()) {
      const file = files.next();
      if (file.getName().startsWith(owner + '-')) selected.push(file.getId());
    }
    for(const record of ownedImages)if(!selected.includes(record[2]))selected.push(record[2]);
    const headers={Authorization:'Bearer '+ScriptApp.getOAuthToken()};
    for(const id of selected){
      const fileUrl='https://www.googleapis.com/drive/v3/files/'+encodeURIComponent(id);
      const metadata=UrlFetchApp.fetch(fileUrl+'?fields=name,parents',{
        method:'get',headers,muteHttpExceptions:true,followRedirects:false,timeoutSeconds:15});
      if(metadata.getResponseCode()===404)continue;
      if(metadata.getResponseCode()!==200)throw new Error('Image verification unavailable');
      const file=JSON.parse(metadata.getContentText());
      if(typeof file.name!=='string'||!file.name.startsWith(owner+'-')||!Array.isArray(file.parents)||!file.parents.includes(folderId))
        return {ok:false,error:'invalid_image'};
      const reply=UrlFetchApp.fetch(fileUrl,{
        method:'delete',headers,muteHttpExceptions:true,followRedirects:false,timeoutSeconds:15});
      if(reply.getResponseCode()!==204&&reply.getResponseCode()!==404)throw new Error('Image deletion unavailable');
    }
  }
  const history = rows_(log, 5);
  for (let index = 0; index < history.length; index++) {
    if (history[index][0] === owner) {
      log.getRange(index + 2, 1, 1, 5).setValues([['deleted', '', '', '[]', '']]);
    }
  }
  const removeRows = (tab, width, column) => {
    const records = rows_(tab, width);
    for (let index = records.length - 1; index >= 0; index--) {
      if (records[index][column] === owner) tab.deleteRow(index + 2);
    }
  };
  removeRows(publicProfiles, 2, 0);
  removeRows(images, 4, 0);
  deleteSharedGoalAccount_(db, owner);
  SpreadsheetApp.flush();
  removeRows(users, 5, 3);
  if(secret)CacheService.getScriptCache().put('deleted:' + digest_(owner + ':' + secret), '1', 600);
  SpreadsheetApp.flush();
  return { ok: true, owner };
}

function validGoogleTokenShape_(token) {
  return typeof token==='string'&&token.length>=32&&token.length<=10000&&
    /^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/.test(token);
}
function googleIdentityProof_(token,strict) {
  if(!validGoogleTokenShape_(token))return null;
  const secret=PropertiesService.getScriptProperties().getProperty('NEXORA_AI_GRANT_KEY');
  if(typeof secret!=='string'||!SECRET.test(secret))return null;
  const body=JSON.stringify(strict?{token,strict:true}:{token});
  const now=Math.floor(Date.now()/1000);
  const proof=['nexora-google-v1',now+60,digest_(body)].join('.');
  const mac=Utilities.computeHmacSha256Signature(proof,secret,Utilities.Charset.UTF_8)
    .map(byte=>('0'+(byte&255).toString(16)).slice(-2)).join('');
  const reply=UrlFetchApp.fetch('https://nexora-ai.nexora-shikami.workers.dev/google-identity',{
    method:'post',contentType:'application/json',payload:body,followRedirects:false,muteHttpExceptions:true,timeoutSeconds:10,
    headers:{Authorization:'Bearer '+proof+'.'+mac}
  });
  const status=reply.getResponseCode();
  if(status===401||status===400)return null;
  if(status!==200)throw new Error('Identity verifier unavailable');
  const result=JSON.parse(reply.getContentText());
  if(!result||!SECRET.test(result.subject||'')||!Number.isSafeInteger(result.expires)||
    result.expires<=Math.floor(Date.now()/1000))return null;
  // Older verifier deployments ignore unknown body keys. Never let admin
  // silently degrade to ordinary verification against such a deployment.
  if(strict&&result.strict!==true)return null;
  return {subject:result.subject,expires:result.expires};
}
function googleSubject_(token) {
  if(!validGoogleTokenShape_(token))return null;
  const cache=CacheService.getScriptCache();
  const key='google:'+digest_(token);
  const cached=cache.get(key);
  if(cached&&SECRET.test(cached))return cached;
  const result=googleIdentityProof_(token,false);
  if(!result)return null;
  const ttl=Math.min(600,result.expires-Math.floor(Date.now()/1000));
  if(ttl<=0)return null;
  cache.put(key,result.subject,ttl);
  return result.subject;
}

function sharedGoalTabs_(db) {
  const goals = db.getSheetByName('SharedGoals');
  const members = db.getSheetByName('SharedGoalMembers');
  const requests = db.getSheetByName('SharedGoalRequests');
  return goals && members && requests ? {goals, members, requests} : null;
}

function deleteSharedGoalAccount_(db, owner) {
  const tabs = sharedGoalTabs_(db);
  if (!tabs) return;
  const goals = rows_(tabs.goals, 5);
  const owned = new Set(goals.filter(row => row[1] === owner).map(row => row[0]));
  for (const [tab, width, predicate] of [
    [tabs.requests, 6, row => owned.has(row[1]) || row[2] === owner || row[3] === owner],
    [tabs.members, 3, row => owned.has(row[0]) || row[1] === owner],
    [tabs.goals, 5, row => owned.has(row[0])],
  ]) {
    const records = rows_(tab, width);
    for (let i = records.length - 1; i >= 0; i--) if (predicate(records[i])) tab.deleteRow(i + 2);
  }
}

function sharedGoal_(db, person, request) {
  const tabs = sharedGoalTabs_(db);
  if (!tabs) return {ok:false,error:'not_initialized'};
  const owner = person[3], server = JSON.parse(person[2]), qa = hiddenQa_(person[0]);
  const profiles = rows_(db.getSheetByName('Users'),5).filter(row => hiddenQa_(row[0]) === qa);
  const users = new Map(profiles
    .map(row => [row[3], JSON.parse(row[1])]));
  const goals = rows_(tabs.goals,5).filter(row => JSON.parse(row[2]) === server && users.has(row[1]));
  const members = rows_(tabs.members,3);
  const requests = rows_(tabs.requests,6);
  const visible = new Map(goals.map(row => [row[0],row]));
  const pending = () => requests.filter(row => row[3] === owner && row[5] === 'pending' && visible.has(row[1]) && users.has(row[2]))
    .map(row => ({id:row[0],goal:row[1],title:JSON.parse(visible.get(row[1])[3]),from:users.get(row[2]),kind:row[4]}));
  if (request.action === 'shared_goal_notifications') return {ok:true,pending:pending()};
  if (request.action === 'shared_goal_list') {
    const offset = request.offset === undefined ? 0 : request.offset;
    if (!Number.isSafeInteger(offset) || offset < 0) return {ok:false,error:'invalid_cursor'};
    const list = goals.slice(offset,offset+40).map(goal => {
      const contributions = members.filter(row=>row[0]===goal[0]&&users.has(row[1]))
        .map(row=>({nickname:users.get(row[1]),mine:row[1]===owner,amount:JSON.parse(row[2])}));
      let total='0';
      for (const entry of contributions) total=addInt_(total,entry.amount);
      return {id:goal[0],owner:users.get(goal[1]),mine:goal[1]===owner,title:JSON.parse(goal[3]),
        target:JSON.parse(goal[4]),total,joined:contributions.some(entry=>entry.mine),contributions};
    });
    return {ok:true,goals:list,more:offset+40<goals.length,pending:pending()};
  }
  if (request.action === 'shared_goal_create') {
    if (!UUID.test(request.id || '') || typeof request.title !== 'string' || !request.title.trim() || request.title.length>128)
      return {ok:false,error:'invalid_request'};
    const target=readI64_(request.target);
    if (target===null || compareInt_(target,'0')<=0) return {ok:false,error:'invalid_request'};
    const duplicate=rows_(tabs.goals,5).find(row=>row[0]===request.id);
    if (duplicate) {
      if(duplicate[1]!==owner||JSON.parse(duplicate[2])!==server||JSON.parse(duplicate[3])!==request.title.trim()||JSON.parse(duplicate[4])!==target)
        return {ok:false,error:'conflict'};
      if(!members.some(row=>row[0]===request.id&&row[1]===owner))tabs.members.appendRow([request.id,owner,JSON.stringify('0')]);
      SpreadsheetApp.flush();
      return {ok:true,id:request.id};
    }
    if (goals.filter(row=>row[1]===owner).length>=20) return {ok:false,error:'quota'};
    tabs.goals.appendRow([request.id,owner,JSON.stringify(server),JSON.stringify(request.title.trim()),JSON.stringify(target)]);
    tabs.members.appendRow([request.id,owner,JSON.stringify('0')]);
    SpreadsheetApp.flush();
    return {ok:true,id:request.id};
  }
  const goal=visible.get(request.goal);
  if (!goal) return {ok:false,error:'invalid_request'};
  const membership=members.findIndex(row=>row[0]===goal[0]&&row[1]===owner);
  if (request.action==='shared_goal_contribute') {
    const amount=readI64_(request.amount);
    if(membership<0||amount===null||compareInt_(amount,'0')<0)return {ok:false,error:'invalid_request'};
    tabs.members.getRange(membership+2,3,1,1).setValue(JSON.stringify(amount));
    SpreadsheetApp.flush();
    return {ok:true};
  }
  if (request.action==='shared_goal_invite'||request.action==='shared_goal_join') {
    let recipient,kind;
    if(request.action==='shared_goal_invite'){
      if(goal[1]!==owner||typeof request.invitee!=='string')return {ok:false,error:'unauthorized'};
      const nick=request.invitee.normalize('NFKC').trim().toLowerCase();
      const match=profiles.find(row=>row[0]==='nick:'+nick&&JSON.parse(row[2])===server);
      recipient=match&&match[3];
      kind='invite';
    } else { recipient=goal[1];kind='join'; }
    const candidate=kind==='invite'?recipient:owner;
    if(!recipient||recipient===owner||members.some(row=>row[0]===goal[0]&&row[1]===candidate))
      return {ok:false,error:'invalid_request'};
    if(requests.some(row=>row[1]===goal[0]&&row[2]===owner&&row[3]===recipient&&row[5]==='pending'))return {ok:true};
    if(requests.filter(row=>row[2]===owner&&row[5]==='pending').length>=50)return {ok:false,error:'quota'};
    tabs.requests.appendRow([Utilities.getUuid(),goal[0],owner,recipient,kind,'pending']);
    SpreadsheetApp.flush();
    return {ok:true};
  }
  if (request.action==='shared_goal_respond') {
    const index=requests.findIndex(row=>row[0]===request.id&&row[1]===goal[0]&&row[3]===owner);
    if(index<0||typeof request.accept!=='boolean')return {ok:false,error:'unauthorized'};
    const item=requests[index];
    const status=request.accept?'accepted':'declined';
    if(item[5]!=='pending')return item[5]===status?{ok:true}:{ok:false,error:'conflict'};
    const candidate=item[4]==='invite'?owner:item[2];
    if(!users.has(candidate))return {ok:false,error:'invalid_request'};
    if(request.accept&&!members.some(row=>row[0]===goal[0]&&row[1]===candidate)){
      if(members.filter(row=>row[0]===goal[0]).length>=25)return {ok:false,error:'quota'};
      tabs.members.appendRow([goal[0],candidate,JSON.stringify('0')]);
    }
    tabs.requests.getRange(index+2,6,1,1).setValue(status);
    SpreadsheetApp.flush();
    return {ok:true};
  }
  return {ok:false,error:'unknown_action'};
}

// Calls run under the script lock. Cache eviction can reset the counters.
function permit_(scope, limit) {
  const cache = CacheService.getScriptCache();
  const minute = Math.floor(Date.now() / 60000);
  const key = 'request:' + minute + ':' + scope;
  const count = Number(cache.get(key) || 0);
  if (count >= limit) return false;
  cache.put(key, String(count + 1), 120);
  return true;
}

function push_(log, owner, request) {
  if (typeof request.batch !== 'string' || !UUID.test(request.batch)
      || !Array.isArray(request.changes) || !request.changes.length
      || request.changes.length > MAX_BATCH) {
    return { ok: false, error: 'invalid_batch' };
  }
  const keys = new Set();
  const changes = [];
  for (const item of request.changes) {
    if (!item || !PRIVATE_ENTITIES.has(item.entity) || typeof item.id !== 'string' || !UUID.test(item.id)
        || !Number.isSafeInteger(item.base) || item.base < 0 || typeof item.deleted !== 'boolean'
        || (!item.deleted && (!item.data || Array.isArray(item.data) || typeof item.data !== 'object'))) {
      return { ok: false, error: 'invalid_change' };
    }
    if(item.entity==='farmTrips'){
      const trip=item.data;
      if(item.deleted||!UUID.test(trip.session||'')||typeof trip.server!=='string'||!trip.server||
        !Number.isSafeInteger(trip.observed_at)||trip.observed_at<0||
        !Number.isSafeInteger(trip.distance_m)||trip.distance_m<1||trip.distance_m>10000000||
        !Number.isSafeInteger(trip.duration_s)||trip.duration_s<1||trip.duration_s>86400||
        (trip.fuel_ml!==null&&(!Number.isSafeInteger(trip.fuel_ml)||trip.fuel_ml<0||trip.fuel_ml>10000000))||
        readI64_(trip.payout)===null||compareInt_(readI64_(trip.payout),'0')<0||
        typeof trip.cargo!=='string'||trip.cargo.length>128)return {ok:false,error:'invalid_change'};
    }
    const change = {
      entity: item.entity, id: item.id.toLowerCase(), base: item.base,
      deleted: item.deleted, data: item.deleted ? null : item.data
    };
    const key = change.entity + '/' + change.id;
    if (keys.has(key)) return { ok: false, error: 'duplicate_entity' };
    changes.push(change);
    keys.add(key);
  }
  const payload = JSON.stringify(changes);
  if (payload.length > 45000) return { ok: false, error: 'batch_too_large' };
  const fingerprint = "sha256:" + digest_(payload);
  const batch = request.batch.toLowerCase();
  const latest = new Map();
  const stock = new Map();
  const stockBatch = changes.some(isStockEntry_);
  const rows = rows_(log, 4);
  for (let offset = 0; offset < rows.length; offset++) {
    const row = rows[offset];
    const revision = offset + 1;
    if (row[0] !== owner) continue;
    if (row[1] === batch) {
      return row[2] === fingerprint
        ? { ok: true, revision }
        : { ok: false, error: 'batch_id_reused' };
    }
    for (const change of JSON.parse(row[3])) {
      const key = change.entity + '/' + change.id;
      if (keys.has(key)) latest.set(key, Object.assign({}, change, { revision }));
      if (stockBatch && isStockEntry_(change)) stock.set(change.id, change);
    }
  }
  const conflicts = [];
  for (const change of changes) {
    const existing = latest.get(change.entity + '/' + change.id);
    if (change.base !== (existing ? existing.revision : 0)) {
      conflicts.push({ proposed: change, existing: existing || null });
    }
  }
  if (conflicts.length) return { ok: false, error: 'conflict', conflicts };
  for (const change of changes) {
    if (isStockEntry_(latest.get(change.entity + '/' + change.id))) {
      return { ok: false, error: 'invalid_stock' };
    }
    if (isStockEntry_(change)) stock.set(change.id, change);
  }
  if (stockBatch && !stockBalancesValid_(stock)) return { ok: false, error: 'invalid_stock' };
  // The single authoritative row is the entire commit. There are no secondary writes to repair.
  log.appendRow([owner, batch, fingerprint, payload, Math.floor(Date.now() / 1000)]);
  SpreadsheetApp.flush();
  return { ok: true, revision: rows.length + 1 };
}

function isStockEntry_(entry) {
  const data = entry && entry.entity === 'transactions' && entry.data;
  return !!data && ((data.kind === 4 && data.category === 'Товарная партия')
    || (data.kind === 5 && data.category === 'Продажа из партии'));
}

function stockBalancesValid_(stock) {
  const products = new Map();
  const entries = Array.from(stock.values()).sort((a, b) => a.data.date - b.data.date
    || (a.id < b.id ? -1 : a.id === b.id ? 0 : 1));
  for (const { data } of entries) {
    if (typeof data.server !== 'string' || !Number.isSafeInteger(data.date)
        || typeof data.comment !== 'string' || data.voided === true) return false;
    let item;
    try { item = JSON.parse(data.comment); } catch (_) { return false; }
    if (!item || typeof item.product !== 'string' || !UUID.test(item.product)) return false;
    const units = readI64_(item.units);
    const amount = readI64_(data.amount);
    if (units === null || amount === null || compareInt_(units, '0') <= 0
        || compareInt_(amount, '0') <= 0) return false;
    const key = JSON.stringify([data.server, item.product]);
    if (data.kind === 4) {
      if (!products.has(key)) products.set(key, { lots: [], first: 0, units: '0', cost: '0' });
      const product = products.get(key);
      product.units = addInt_(product.units, units);
      product.cost = addInt_(product.cost, amount);
      if (compareInt_(product.units, MAX_I64) > 0 || compareInt_(product.cost, MAX_I64) > 0) return false;
      product.lots.push({ units, amount, sold: '0', allocated: '0' });
      continue;
    }

    const product = products.get(key);
    const price = readI64_(item.price);
    const expectedCost = readI64_(item.cost);
    const rate = item.commission_bps;
    if (!product || compareInt_(units, product.units) > 0 || price === null
        || compareInt_(price, '0') <= 0 || expectedCost === null
        || !Number.isInteger(rate) || rate < 0 || rate >= 10000) return false;
    const gross = multiplyUnsigned_(units, price);
    if (compareInt_(gross, MAX_I64) > 0
        || amount !== subtractInt_(gross, multiplyDivide_(gross, String(rate), '10000'))) return false;
    let remaining = units, cost = '0';
    while (remaining !== '0') {
      const lot = product.lots[product.first];
      const inStock = subtractInt_(lot.units, lot.sold);
      const count = compareInt_(remaining, inStock) < 0 ? remaining : inStock;
      lot.sold = addInt_(lot.sold, count);
      const exhausted = lot.sold === lot.units;
      const allocated = exhausted ? lot.amount : multiplyDivide_(lot.amount, lot.sold, lot.units);
      cost = addInt_(cost, subtractInt_(allocated, lot.allocated));
      lot.allocated = allocated;
      remaining = subtractInt_(remaining, count);
      if (exhausted) product.first++;
    }
    if (cost !== expectedCost) return false;
    product.units = subtractInt_(product.units, units);
    product.cost = subtractInt_(product.cost, cost);
  }
  return true;
}

// Run from the Apps Script editor. This self-test does not touch Sheets or Drive.
function verifyV8Compatibility() {
  const product = '00000000-0000-4000-8000-000000000001';
  const changes = [
    { id: 'first', data: { server: 'QA', date: 1, kind: 4, category: 'Товарная партия',
      amount: MAX_I64, comment: JSON.stringify({ product, units: '3' }) } },
    { id: 'second', data: { server: 'QA', date: 2, kind: 5, category: 'Продажа из партии',
      amount: '8700300000000000002', comment: JSON.stringify({
        product, units: '2', price: '4500000000000000001', commission_bps: 333,
        cost: '6148914691236517204'
      }) } }
  ];
  if (!stockBalancesValid_(new Map(changes.map(change => [change.id, change])))) {
    throw new Error('Проверка FIFO и комиссии не прошла.');
  }
  if (addInt_(MAX_I64, '1') !== '9223372036854775808'
      || compareInt_('9007199254740993', '9007199254740992') <= 0
      || multiplyDivide_('-5', '3600', '7') !== '-2571'
      || readI64_('9223372036854775808') !== null) {
    throw new Error('Проверка точной арифметики не прошла.');
  }
  console.log('PASS Apps Script V8: точная арифметика, FIFO, комиссия и сравнение рейтингов.');
}

function pull_(log, owner, after, rentalSync, farmTripSync) {
  if (!Number.isSafeInteger(after) || after < 0) {
    return { ok: false, error: 'invalid_cursor' };
  }
  const last = Math.max(0, log.getLastRow() - 1);
  if (after > last) return { ok: false, error: 'invalid_cursor' };
  const count = Math.min(PAGE_SIZE, last - after);
  const rows = count ? log.getRange(after + 2, 1, count, 4).getValues() : [];
  const batches = [];
  rows.forEach((row, offset) => {
    if (row[0] === owner) {
      let changes = JSON.parse(row[3]);
      if (!rentalSync) changes = changes.filter(change => !RENTAL_ENTITIES.has(change.entity));
      if(!farmTripSync)changes=changes.filter(change=>change.entity!=='farmTrips');
      if (changes.length) batches.push({ revision: after + offset + 1, batch: row[1], changes });
    }
  });
  const cursor = after + count;
  return { ok: true, cursor, more: cursor < last, batches };
}

function rows_(tab, columns) {
  const count = tab.getLastRow() - 1;
  return count > 0 ? tab.getRange(2, 1, count, columns).getValues() : [];
}

function equalDigest_(a, b) {
  if (typeof b !== 'string' || a.length !== b.length) return false;
  let difference = 0;
  for (let i = 0; i < a.length; i++) difference |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return difference === 0;
}

function digest_(text) {
  return Utilities.computeDigest(Utilities.DigestAlgorithm.SHA_256, text, Utilities.Charset.UTF_8)
    .map(byte => (byte & 255).toString(16).padStart(2, '0')).join('');
}

function response_(result) {
  return ContentService.createTextOutput(JSON.stringify(result)).setMimeType(ContentService.MimeType.JSON);
}

const PUBLIC_METRICS = [
  'capital', 'available', 'earnings', 'expense', 'farm', 'hourly',
  'trade', 'goals', 'achievements', 'farmSeconds'
];
const PRIVACY_KEYS = PUBLIC_METRICS.concat('lastWork', 'lastSync', 'goalProgress');

function privacy_(db, owner) {
  const tab = db.getSheetByName('PublicProfiles');
  if (!tab) return {};
  const row = rows_(tab, 2).find(item => item[0] === owner);
  return row ? JSON.parse(row[1]) : {};
}

function savePrivacy_(db, owner, options) {
  if (!options || typeof options !== 'object' || Array.isArray(options)
      || Object.keys(options).some(key => !PRIVACY_KEYS.includes(key) || typeof options[key] !== 'boolean')) {
    return { ok: false, error: 'invalid_options' };
  }
  const stored = privacy_(db, owner);
  const payload = Object.assign({}, options);
  if (stored.staticByServer) payload.staticByServer = stored.staticByServer;
  const style=normalizeIdentityStyle_(stored.nicknameStyle);
  if(style)payload.nicknameStyle=style;
  return writePrivacy_(db, owner, payload) ? { ok: true, options } : { ok: false, error: 'not_initialized' };
}

function visiblePrivacy_(stored) {
  const result = {};
  for (const key of PRIVACY_KEYS) if (typeof stored[key] === 'boolean') result[key] = stored[key];
  return result;
}

// Self-confirmed in NEXORA, NOT independently verified by the game server.
// The immutable per-server authority lives in the Users row, not the mutable
// privacy document. Public legacy values remain untouched until explicit claim.
function serverKey_(value){return typeof value==='string'?value.normalize('NFKC').trim().toLowerCase():'';}
function validStaticServer_(value){return typeof value==='string'&&/^[\p{L}\p{N}][\p{L}\p{N}_ -]{0,63}$/u.test(value.trim());}
function normalizeStaticId_(value){
  if(typeof value!=='string'||!/^\d{1,12}$/.test(value.trim()))return null;
  const id=value.trim().replace(/^0+(?=\d)/,'');
  return id==='0'?null:id;
}
function staticUsersRows_(users){
  const width=typeof users.getMaxColumns==='function'?Math.min(8,users.getMaxColumns()):8;
  return rows_(users,width);
}
function staticColumnPresent_(db){
  const users=db.getSheetByName('Users');
  return Boolean(users&&(typeof users.getMaxColumns!=='function'||users.getMaxColumns()>=8)&&users.getRange(1,8,1,1).getValues()[0][0]==='static_claims_json');
}
function staticReady_(db){return PropertiesService.getScriptProperties().getProperty('NEXORA_STATIC_SCHEMA')==='1'&&staticColumnPresent_(db);}

function hasStaticConfirmation_(request){return request.static_id!==undefined||request.static_confirmed!==undefined;}
function staticClaims_(row){
  const claims=Object.create(null);
  if(!row[7])return claims;
  const parsed=JSON.parse(row[7]);
  if(!parsed||typeof parsed!=='object'||Array.isArray(parsed))throw new Error('Invalid static claims');
  for(const key of Object.keys(parsed)){
    const claim=parsed[key];
    if(!key||key!==serverKey_(key)||!claim||normalizeStaticId_(claim.id)!==claim.id||!Number.isSafeInteger(claim.confirmed_at)||claim.confirmed_at<=0)throw new Error('Invalid static claim');
    claims[key]={id:claim.id,confirmed_at:claim.confirmed_at};
  }
  return claims;
}
function legacyStatics_(stored,key){
  const values=(stored&&stored.staticByServer)||{};
  return Array.from(new Set(Object.keys(values).filter(name=>serverKey_(name)===key&&typeof values[name]==='string'&&/^\d{1,12}$/.test(values[name])).map(name=>normalizeStaticId_(values[name])||values[name])));
}
function staticIdentityReply_(db,row,server){
  const key=serverKey_(server),claim=staticColumnPresent_(db)?staticClaims_(row)[key]:null;
  const legacy=legacyStatics_(privacy_(db,row[3]),key);
  return {static_locking:Boolean(staticReady_(db)),static_identity:{server,static_id:claim?claim.id:null,locked:Boolean(claim),legacy_static_id:!claim&&legacy.length===1?legacy[0]:null,legacy_ambiguous:!claim&&legacy.length>1}};
}
function staticAvailable_(db,users,person,key,id){
  const profiles=db.getSheetByName('PublicProfiles');
  if(!profiles)throw new Error('Missing profiles');
  const stored=new Map(rows_(profiles,2).map(row=>[row[0],JSON.parse(row[1])]));
  const claimsPresent=staticColumnPresent_(db);
  for(const other of users){
    if(other[3]===person[3]||hiddenQa_(other[0])!==hiddenQa_(person[0]))continue;
    const claim=claimsPresent?staticClaims_(other)[key]:null;
    if(claim){if(claim.id===id)return false;continue;}
    if(legacyStatics_(stored.get(other[3]),key).some(value=>normalizeStaticId_(value)===id))return false;
  }
  return true;
}
function prepareStaticClaim_(db,users,person,server,request){
  if(!staticReady_(db))return {ok:false,error:'static_not_initialized'};
  if(!validStaticServer_(server))return {ok:false,error:'invalid_server'};
  const id=normalizeStaticId_(request.static_id);
  if(!id||request.static_confirmed!==true)return {ok:false,error:'static_id_required'};
  const key=serverKey_(server),claims=staticClaims_(person),claim=claims[key];
  if(claim)return claim.id===id?{ok:true,claims,changed:false}:{ok:false,error:'static_id_locked'};
  const previous=legacyStatics_(privacy_(db,person[3]),key);
  if(previous.length>1)return {ok:false,error:'static_legacy_changed'};
  // The caller must acknowledge a different legacy value explicitly; no
  // automatic replacement from a stale local/offline confirmation.
  if(previous.length===1&&previous[0]!==id&&request.previous_static_id!==previous[0])return {ok:false,error:'static_legacy_changed'};
  if(!staticAvailable_(db,users,person,key,id))return {ok:false,error:'static_id_unavailable'};
  claims[key]={id,confirmed_at:Math.floor(Date.now()/1000)};
  return {ok:true,claims,changed:true};
}
function commitStaticClaim_(db,users,allUsers,person,offset,server,request){
  const result=prepareStaticClaim_(db,allUsers,person,server,request);
  if(!result.ok)return result;
  if(result.changed){
    const data=JSON.stringify(result.claims);
    users.getRange(offset+2,8,1,1).setValue(data);
    SpreadsheetApp.flush();
    person[7]=data;
  }
  return result;
}
function staticId_(db, owner, server, request) {
  if (request.server !== server) return { ok: false, error: 'invalid_server' };
  const users=staticUsersRows_(db.getSheetByName('Users'));
  const person=users.find(row=>row[3]===owner);
  if(!person)return {ok:false,error:'unauthorized'};
  const key=serverKey_(server),claimsPresent=staticColumnPresent_(db),claim=claimsPresent?staticClaims_(person)[key]:null;
  if(!claimsPresent&&request.static_id!==undefined&&users.some(row=>row[7]))return {ok:false,error:'static_not_initialized'};
  if(claim){
    if(request.static_id!==undefined&&normalizeStaticId_(request.static_id)!==claim.id)return {ok:false,error:'static_id_locked'};
    return {ok:true,static_id:claim.id};
  }
  // Backward compatibility for unconfirmed legacy profiles only. The existing
  // optional display format is retained until the user confirms a claim.
  const stored=privacy_(db,owner),ids=Object.assign(Object.create(null),stored.staticByServer||{});
  if(request.static_id!==undefined){
    if(request.static_id===null)delete ids[server];
    else if(typeof request.static_id==='string'&&/^\d{1,12}$/.test(request.static_id)){
      const next=normalizeStaticId_(request.static_id);
      if(!next)return {ok:false,error:'invalid_static_id'};
      if(!staticAvailable_(db,users,person,key,next))return {ok:false,error:'static_id_unavailable'};
      ids[server]=request.static_id;
    }else return {ok:false,error:'invalid_static_id'};
    stored.staticByServer=ids;
    if(!writePrivacy_(db,owner,stored))return {ok:false,error:'not_initialized'};
  }
  return {ok:true,static_id:ids[server]||null};
}

function writePrivacy_(db, owner, stored) {
  const tab = db.getSheetByName('PublicProfiles');
  if (!tab) return false;
  const row = rows_(tab, 2).findIndex(item => item[0] === owner);
  const payload = JSON.stringify(stored);
  if (row < 0) tab.appendRow([owner, payload]);
  else tab.getRange(row + 2, 2, 1, 1).setValue(payload);
  SpreadsheetApp.flush();
  return true;
}

function collectPublicState_(log, lookup) {
  for (const row of rows_(log, 5)) {
    const player = lookup.get(row[0]);
    if (!player) continue;
    if (Number.isSafeInteger(row[4])) player.lastSync = row[4];
    for (const item of JSON.parse(row[3])) {
      const key = item.entity + '/' + item.id;
      if (item.deleted) player.entities.delete(key);
      else if (item.data && item.data.server === player.server) player.entities.set(key, item);
    }
  }
}

function publicGoals_(entities, progressBalance) {
  const result = [];
  for (const item of entities.values()) {
    const data = item.data;
    if (item.entity !== 'goals' || data.is_public !== true || data.archived === true
        || typeof data.name !== 'string') continue;
    const image = entities.get('images/' + item.id);
    const photo = image && image.data;
    const price = integer_(data.price);
    let percent;
    if (progressBalance !== null && compareInt_(price, '0') > 0) {
      const current = compareInt_(progressBalance, '0') > 0 ? progressBalance : '0';
      percent = data.purchase || compareInt_(current, price) >= 0 ? 100
        : Number(multiplyDivide_(current, '100', price));
    }
    result.push({
      id: item.id, title: data.name.slice(0, 160), main: data.main === true, percent, target:compareInt_(price,'0')>0?price:null,
      photo: data.public_photo === true && !!photo && photo.entity === 'goal'
        && typeof photo.media_id === 'string' && data.public_media === photo.media_id,
    });
  }
  return result.sort((a, b) => Number(b.main) - Number(a.main)).slice(0, 20);
}

function publicGoalImage_(db, users, log, request) {
  const goal = typeof request.goal !== 'string' ? '' : request.goal.toLowerCase();
  const name = typeof request.player !== 'string' ? '' : request.player.normalize('NFKC').trim().toLowerCase();
  if (!UUID.test(goal) || !name || name.length > 64) return { ok: false, error: 'missing_image' };
  const person = users.find(row => row[0] === 'nick:' + name);
  if (!person || hiddenQa_(person[0])) return { ok: false, error: 'missing_image' };
  const player = { server: JSON.parse(person[2]), entities: new Map() };
  collectPublicState_(log, new Map([[person[3], player]]));
  const goalEntry = player.entities.get('goals/' + goal);
  const imageEntry = player.entities.get('images/' + goal);
  const card = goalEntry && goalEntry.data;
  const photo = imageEntry && imageEntry.data;
  if (!card || card.is_public !== true || card.archived === true || card.public_photo !== true
      || !photo || photo.entity !== 'goal' || typeof photo.media_id !== 'string' || card.public_media !== photo.media_id) {
    return { ok: false, error: 'missing_image' };
  }
  return imageRequest_(db, person[3], { action: 'image_get', id: photo.media_id });
}

function publicDirectory_(db, users, log, owner, request, badgeProjection) {
  const days = { day: 1, week: 7, month: 30, all: null };
  const period = request.period || 'all';
  if (!Object.prototype.hasOwnProperty.call(days, period)) return { ok: false, error: 'invalid_period' };
  const serverFilter = typeof request.server === 'string' ? request.server.trim().toLowerCase() : '';
  const metric = request.metric;
  const ranking = request.action === 'rankings';
  if (ranking && !PUBLIC_METRICS.includes(metric)) return { ok: false, error: 'invalid_metric' };
  const offset = request.offset === undefined ? 0 : request.offset;
  if (!Number.isSafeInteger(offset) || offset < 0) return { ok: false, error: 'invalid_cursor' };
  const claimsPresent=staticColumnPresent_(db);
  const directory = staticUsersRows_(users).filter(row => !hiddenQa_(row[0])).map(row => ({
    nickname: JSON.parse(row[1]), server: JSON.parse(row[2]), owner: row[3], googleSubject: row[5], staticClaims:claimsPresent?staticClaims_(row):Object.create(null), entities: new Map(),
  })).filter(player => !serverFilter || player.server.toLowerCase() === serverFilter);
  const properties = PropertiesService.getScriptProperties();
  const ownerProfile = properties.getProperty('NEXORA_OWNER_PROFILE_ID');
  const ownerSubject = properties.getProperty('NEXORA_OWNER_GOOGLE_SUBJECT_HASH');
  const verifiedOwner = UUID.test(ownerProfile || '') && SECRET.test(ownerSubject || '');
  const projection = new Map();
  const profileSheet = db.getSheetByName('PublicProfiles');
  const settings = new Map(profileSheet ? rows_(profileSheet, 2).map(row => [row[0], JSON.parse(row[1])]) : []);
  const lookup = new Map(directory
    .filter(player => !ranking || (settings.get(player.owner) || {})[metric] === true)
    .map(player => [player.owner, player]));
  collectPublicState_(log, lookup);
  const now = Math.floor(Date.now() / 1000);
  const since = days[period] === null ? 0 : (Math.floor(now / 86400) - days[period] + 1) * 86400;
  const players = [];
  for (const player of directory) {
    const options = settings.get(player.owner) || {};
    if (ranking && options[metric] !== true) continue;
    const totals = publicTotals_(player.entities, since);
    const stats = {};
    for (const key of PUBLIC_METRICS) {
      if (options[key] === true) stats[key] = totals[key].toString();
    }
    const summary = { nickname: player.nickname, server: player.server, self: owner === player.owner, stats };
    // A valid linked Google subject and exact configured profile UUID are
    // both required for this cosmetic owner label. They grant no privileges.
    if (verifiedOwner && ownerProfile === player.owner && ownerSubject === player.googleSubject) summary.cosmetics = {owner: true};
    if (UUID.test(player.owner || '') && SECRET.test(player.googleSubject || '')) projection.set(summary,{
      profileId:player.owner.toLowerCase(),
      ownerProfileId:summary.cosmetics&&summary.cosmetics.owner===true?player.owner:null,
      ownerSubject:summary.cosmetics&&summary.cosmetics.owner===true?player.googleSubject:null,
      style:normalizeIdentityStyle_(options.nicknameStyle)
    });
    const claim=player.staticClaims[serverKey_(player.server)];
    const staticId = claim?claim.id:(options.staticByServer || {})[player.server];
    if (typeof staticId === 'string' && /^[0-9]{1,12}$/.test(staticId)) summary.static_id = staticId;
    if (!ranking) {
      summary.goals = publicGoals_(player.entities, options.goalProgress === true ? totals.available : null);
      if (options.lastSync === true && player.lastSync) summary.last_sync = player.lastSync;
      if (options.lastWork === true) {
        let lastWork;
        for (const item of player.entities.values()) {
          if (item.entity === 'farmSessions' && item.data.state !== 3
              && Number.isSafeInteger(item.data.started) && typeof item.data.title === 'string'
              && (!lastWork || item.data.started > lastWork.started)) lastWork = item.data;
        }
        if (lastWork) summary.last_work = lastWork.title.slice(0, 128);
      }
    }
    players.push(summary);
  }
  players.sort((a,b) => {
    if (ranking) {
      const difference = compareInt_(b.stats[metric], a.stats[metric]);
      if (difference) return difference;
    }
    return a.nickname.localeCompare(b.nickname);
  });
  const page = players.slice(offset, offset + 50);
  if (badgeProjection) for (const summary of page) {
    const data = projection.get(summary);
    if (data) badgeProjection.push(Object.assign({summary},data));
  }
  return { ok: true, players: page, more: offset + 50 < players.length };
}

// Optional domain-separated, HTTPS-only server-to-server bridge. Only a
// fresh, fully validated response from the approved endpoint grants supporter
// cosmetics. Inactive bindings, revocation, malformed answers, or outages
// leave normal names intact; no client ranks or cached entitlements.
function badgeBridgeConfig_(){
  try{
    const properties=PropertiesService.getScriptProperties();
    if(properties.getProperty('NEXORA_SUPPORTER_BADGES')!=='1')return null;
    const key=properties.getProperty('NEXORA_AI_GRANT_KEY');
    const endpoint=properties.getProperty('NEXORA_SUPPORTER_BADGES_ENDPOINT');
    if(typeof key!=='string'||!SECRET.test(key)||typeof endpoint!=='string'||
      !/^https:\/\/nexora-ai(?:-qa)?\.nexora-shikami\.workers\.dev\/supporters\/profile-badges$/.test(endpoint))return null;
    return {key,endpoint};
  }catch(_){return null;}
}
function sameBadgeBridge_(left,right){
  return Boolean(left&&right&&left.key===right.key&&left.endpoint===right.endpoint);
}
function supporterTiers_(profileIds,config){
  try{
    if(!config||!sameBadgeBridge_(config,badgeBridgeConfig_()))return new Map();
    const owners=Array.from(new Set(profileIds));
    if(!owners.length||owners.length>50||owners.some(id=>typeof id!=='string'||!UUID.test(id)||id!==id.toLowerCase()))return new Map();
    const body=JSON.stringify({owners});
    const proof=['nexora-badges-v1',Math.floor(Date.now()/1000)+60,digest_(body)].join('.');
    const mac=Utilities.computeHmacSha256Signature(proof,config.key,Utilities.Charset.UTF_8)
      .map(byte=>('0'+(byte&255).toString(16)).slice(-2)).join('');
    const reply=UrlFetchApp.fetch(config.endpoint,{
      method:'post',contentType:'application/json',payload:body,followRedirects:false,muteHttpExceptions:true,timeoutSeconds:5,
      headers:{Authorization:'Bearer '+proof+'.'+mac}
    });
    if(reply.getResponseCode()!==200||!sameBadgeBridge_(config,badgeBridgeConfig_()))return new Map();
    const raw=reply.getContentText();
    if(typeof raw!=='string'||raw.length>12000)return new Map();
    const result=JSON.parse(raw);
    if(!result||!Array.isArray(result.badges)||result.badges.length>owners.length)return new Map();
    const ranks=new Set(['supporter','silver','gold','diamond','legendary']);
    const known=new Set(owners),badges=new Map();
    for(const item of result.badges){
      if(!item||!known.has(item.owner)||badges.has(item.owner)||!ranks.has(item.tier))return new Map();
      badges.set(item.owner,item.tier);
    }
    return badges;
  }catch(_){return new Map();}
}
function decorateSupporterBadges_(projection){
  // Projection includes private UUID/subject/style context; never serialize
  // that object. Only the curated preset reaches a currently entitled name.
  const tiers=supporterTiers_(projection.map(item=>item.profileId),badgeBridgeConfig_());
  for(const item of projection){
    const tier=tiers.get(item.profileId);
    const owner=styleOwner_(item.ownerProfileId,item.ownerSubject);
    const cosmetics={};
    if(owner)cosmetics.owner=true;
    if(tier)cosmetics.supporter=tier;
    const style=normalizeIdentityStyle_(item.style);
    if((owner||tier)&&style)cosmetics.style=style;
    if(Object.keys(cosmetics).length)item.summary.cosmetics=cosmetics;
    else delete item.summary.cosmetics;
  }
}

// Decimal strings keep i64 fields, wider intermediate products and aggregates exact.
function readI64_(value) {
  if (typeof value === 'number' && Number.isSafeInteger(value)) return String(value);
  if (typeof value !== 'string' || !/^-?[0-9]{1,19}$/.test(value)) return null;
  const negative = value[0] === '-';
  const magnitude = stripZeroes_(negative ? value.slice(1) : value);
  const normalized = negative ? negateInt_(magnitude) : magnitude;
  return compareInt_(normalized, MIN_I64) >= 0 && compareInt_(normalized, MAX_I64) <= 0
    ? normalized : null;
}

function integer_(value) {
  return readI64_(value) || '0';
}

function stripZeroes_(digits) {
  return digits.replace(/^0+(?=[0-9])/, '');
}

function negateInt_(value) {
  return value === '0' ? value : value[0] === '-' ? value.slice(1) : '-' + value;
}

function compareUnsigned_(left, right) {
  return left.length - right.length || (left === right ? 0 : left < right ? -1 : 1);
}

function compareInt_(left, right) {
  if (left[0] === '-') return right[0] === '-' ? compareUnsigned_(right.slice(1), left.slice(1)) : -1;
  return right[0] === '-' ? 1 : compareUnsigned_(left, right);
}

function addUnsigned_(left, right) {
  const digits = [];
  let carry = 0;
  for (let i = left.length - 1, j = right.length - 1; i >= 0 || j >= 0 || carry; i--, j--) {
    const sum = carry + (i < 0 ? 0 : left.charCodeAt(i) - 48) + (j < 0 ? 0 : right.charCodeAt(j) - 48);
    digits.push(sum % 10);
    carry = Math.floor(sum / 10);
  }
  return digits.reverse().join('');
}

// Both values are unsigned and left is at least right.
function subtractUnsigned_(left, right) {
  const digits = [];
  let borrow = 0;
  for (let i = left.length - 1, j = right.length - 1; i >= 0; i--, j--) {
    const digit = left.charCodeAt(i) - 48 - borrow - (j < 0 ? 0 : right.charCodeAt(j) - 48);
    borrow = digit < 0 ? 1 : 0;
    digits.push(digit + borrow * 10);
  }
  return stripZeroes_(digits.reverse().join(''));
}

function addInt_(left, right) {
  if (left === '0') return right;
  if (right === '0') return left;
  const negativeLeft = left[0] === '-';
  const negativeRight = right[0] === '-';
  const a = negativeLeft ? left.slice(1) : left;
  const b = negativeRight ? right.slice(1) : right;
  if (negativeLeft === negativeRight) {
    const sum = addUnsigned_(a, b);
    return negativeLeft ? '-' + sum : sum;
  }
  const order = compareUnsigned_(a, b);
  if (order === 0) return '0';
  if (order > 0) return negativeLeft ? '-' + subtractUnsigned_(a, b) : subtractUnsigned_(a, b);
  return negativeRight ? '-' + subtractUnsigned_(b, a) : subtractUnsigned_(b, a);
}

function subtractInt_(left, right) {
  return addInt_(left, negateInt_(right));
}

function multiplyUnsigned_(left, right) {
  if (left === '0' || right === '0') return '0';
  if (left === '1') return right;
  if (right === '1') return left;
  const digits = new Array(left.length + right.length).fill(0);
  for (let i = left.length - 1; i >= 0; i--) {
    const a = left.charCodeAt(i) - 48;
    let carry = 0;
    for (let j = right.length - 1; j >= 0; j--) {
      const k = i + j + 1;
      const product = a * (right.charCodeAt(j) - 48) + digits[k] + carry;
      digits[k] = product % 10;
      carry = Math.floor(product / 10);
    }
    digits[i] = carry;
  }
  return stripZeroes_(digits.join(''));
}

// Long division with a positive denominator. Each quotient digit is at most nine.
function divideUnsigned_(numerator, denominator) {
  if (denominator === '0') throw new Error('Zero denominator');
  if (denominator === '1') return numerator;
  let remainder = '0';
  let quotient = '';
  for (const digit of numerator) {
    remainder = remainder === '0' ? digit : remainder + digit;
    let count = 0;
    while (compareUnsigned_(remainder, denominator) >= 0) {
      remainder = subtractUnsigned_(remainder, denominator);
      count++;
    }
    quotient += count;
  }
  return stripZeroes_(quotient);
}

// The multiplier and denominator are unsigned. Signed division truncates toward zero.
function multiplyDivide_(value, multiplier, denominator) {
  const negative = value[0] === '-';
  const product = multiplyUnsigned_(negative ? value.slice(1) : value, multiplier);
  const quotient = divideUnsigned_(product, denominator);
  return negative ? negateInt_(quotient) : quotient;
}

function publicTotals_(changes, since) {
  const result = {};
  for (const key of PUBLIC_METRICS) result[key] = '0';
  const accounts = new Map(), transactions = new Map(), costs = new Set(), farmCosts = new Set();
  for (const item of changes.values()) {
    if (item.entity === 'accounts') accounts.set(item.id, item.data);
    if (item.entity === 'transactions' && item.data.voided !== true) transactions.set(item.id, item.data);
    if (item.entity === 'trades' && item.data.removed !== true && Array.isArray(item.data.costs)) {
      for (const id of item.data.costs) costs.add(id);
    }
  }
  const net = entry => entry.kind === 2 ? integer_(entry.amount) :
    entry.kind === 3 ? negateInt_(integer_(entry.amount)) : '0';
  const date = entry => Number.isSafeInteger(entry.date) && entry.date >= since;
  let deals = 0, positiveDeals = 0, goals = 0, expensiveGoals = 0, sessions = 0;
  for (const item of changes.values()) {
    const data = item.data;
    if (item.entity === 'trades' && data.removed !== true && transactions.has(data.purchase) && transactions.has(data.sale)) {
      const sale = transactions.get(data.sale);
      if (!date(sale)) continue;
      let profit = subtractInt_(integer_(sale.amount), integer_(transactions.get(data.purchase).amount));
      for (const id of new Set(Array.isArray(data.costs) ? data.costs : [])) {
        if (transactions.has(id)) profit = subtractInt_(profit, integer_(transactions.get(id).amount));
      }
      deals++;
      if (compareInt_(profit, '0') > 0) positiveDeals++;
      result.trade = addInt_(result.trade, profit);
    } else if (item.entity === 'goals' && transactions.has(data.purchase) && date(transactions.get(data.purchase))) {
      goals++;
      if (compareInt_(integer_(data.price), '10000000') > 0) expensiveGoals++;
    } else if (item.entity === 'farmSessions' && data.state === 2 && Number.isSafeInteger(data.ended) && data.ended >= since) {
      sessions++;
      result.farmSeconds = addInt_(result.farmSeconds, integer_(data.active_seconds));
      for (const id of Array.isArray(data.entries) ? data.entries : []) {
        if (transactions.has(id) && !farmCosts.has(id)) {
          result.farm = addInt_(result.farm, net(transactions.get(id)));
          farmCosts.add(id);
        }
      }
    }
  }
  for (const [id, entry] of transactions) {
    const amount = integer_(entry.amount);
    if (compareInt_(amount, '0') <= 0) continue;
    for (const [account, delta] of [[entry.debit, negateInt_(amount)], [entry.credit, amount]]) {
      if (!accounts.has(account)) continue;
      result.capital = addInt_(result.capital, delta);
      if (accounts.get(account).available === true && accounts.get(account).archived !== true) {
        result.available = addInt_(result.available, delta);
      }
    }
    if (!date(entry)) continue;
    if (entry.kind === 2 || entry.kind === 9) result.earnings = addInt_(result.earnings, amount);
    if (entry.kind === 5 && entry.category === 'Продажа из партии') {
      let sale;
      try { sale = JSON.parse(entry.comment); } catch (_) { continue; }
      const profit = subtractInt_(amount, integer_(sale && sale.cost));
      deals++;
      if (compareInt_(profit, '0') > 0) positiveDeals++;
      result.trade = addInt_(result.trade, profit);
    }
    if ((entry.kind === 3 && !costs.has(id)) || entry.kind === 11) {
      result.expense = addInt_(result.expense, amount);
      result.earnings = subtractInt_(result.earnings, amount);
    }
  }
  result.goals = String(goals);
  result.earnings = addInt_(result.earnings, result.trade);
  if (compareInt_(result.farmSeconds, '0') > 0) {
    result.hourly = multiplyDivide_(result.farm, '3600', result.farmSeconds);
  }
  const reached = (value, thresholds) => thresholds.filter(target => compareInt_(value, target) >= 0).length;
  result.achievements = String(
    reached(result.capital, ['1000000','5000000','10000000','25000000','50000000','100000000']) +
    Number(sessions > 0) + reached(result.farmSeconds, ['36000','180000','360000','1800000']) +
    reached(result.farm, ['1000000']) + Number(positiveDeals > 0) +
    Number(deals >= 10) + Number(deals >= 50) + Number(deals >= 100) +
    reached(result.trade, ['1000000','10000000']) +
    Number(goals >= 1) + Number(goals >= 5) + Number(goals >= 10) + Number(expensiveGoals > 0));
  return result;
}

// Private image storage is deployment-owned, not per NEXORA user. No
// request path or initializer creates Drive folders. The deployment owner
// provisions one private child under their existing NEXORA parent, binds
// its ID explicitly, and can recover an old binding from the media index.
const IMAGE_STORAGE_MARKER_PREFIX = 'NEXORA image storage v1:';

function imageStorageMarker_(databaseId) {
  return IMAGE_STORAGE_MARKER_PREFIX + digest_('NEXORA image storage v1:' + databaseId);
}

// Read-only setup diagnostic for the owner in the Apps Script editor. Set
// the chosen private folder's description to this exact value only when
// creating a new empty storage location. Different QA DBs have different
// markers, so a copied candidate property cannot bind a production folder.
function imageStorageBindingLabel() {
  const databaseId = PropertiesService.getScriptProperties().getProperty('DATABASE_ID');
  if (!databaseId) throw new Error('Сначала запустите initialize.');
  const marker = imageStorageMarker_(databaseId);
  console.log(marker);
  return marker;
}

function privateImageFolder_(id, marker, requireMarker) {
  if (typeof id !== 'string' || !/^[A-Za-z0-9_-]{1,256}$/.test(id)) {
    throw new Error('Некорректный ID папки изображений.');
  }
  const root = DriveApp.getRootFolder();
  const folder = DriveApp.getFolderById(id);
  // Root owner is the executing Drive account (no extra OAuth identity
  // scope). Do not silently adopt the root, Shared Drive or shared folder.
  const rootOwner = root.getOwner();
  const owner = folder.getOwner();
  const expected = rootOwner && rootOwner.getEmail();
  const actual = owner && owner.getEmail();
  if (id === root.getId() || folder.isTrashed() || !expected ||
      !actual || actual.toLowerCase() !== expected.toLowerCase() ||
      folder.getSharingAccess() !== DriveApp.Access.PRIVATE ||
      folder.getViewers().length || folder.getEditors().some(user => {
        const email = user.getEmail();
        return !email || email.toLowerCase() !== expected.toLowerCase();
      })) {
    throw new Error('Выберите свою закрытую папку NEXORA без общего доступа.');
  }
  const description = folder.getDescription() || '';
  if ((description.startsWith(IMAGE_STORAGE_MARKER_PREFIX) && description !== marker) ||
      (requireMarker && description !== marker)) {
    throw new Error('Папка относится к другой базе NEXORA или не подтверждена. Проверьте imageStorageBindingLabel.');
  }
  return folder;
}

function legacyImageFolder_(databaseId) {
  const images = SpreadsheetApp.openById(databaseId).getSheetByName('Images');
  if (!images) throw new Error('Сначала запустите initialize.');
  const records = rows_(images, 4);
  // An unknown/huge or interrupted migration must not trigger creation.
  // The existing configured ID/owner's backup remains authoritative.
  if (records.length > 2000) {
    throw new Error('Слишком много старых записей. Восстановите прежний IMAGE_FOLDER_ID из настроек развёртывания.');
  }
  let id = null;
  for (const record of records) {
    if (!UUID.test(record[0] || '') || !UUID.test(record[1] || '') ||
        typeof record[2] !== 'string' || !/^[A-Za-z0-9_-]{1,256}$/.test(record[2])) {
      throw new Error('Некорректная запись изображения. Папка не изменена.');
    }
    const file = DriveApp.getFileById(record[2]);
    if (!file || file.isTrashed() || file.getName() !== record[0] + '-' + record[1] + '.jpg') {
      throw new Error('Старое изображение недоступно или не подтверждено. Папка не изменена.');
    }
    const parents = file.getParents();
    if (!parents.hasNext()) throw new Error('У старого изображения нет папки. Папка не изменена.');
    const parent = parents.next().getId();
    if (parents.hasNext() || (id !== null && id !== parent)) {
      throw new Error('Найдены разные старые папки NEXORA. Восстановите исходный IMAGE_FOLDER_ID вручную; файлы не перемещены.');
    }
    id = parent;
  }
  return id;
}

// Run separately in the Apps Script editor as deployment owner. Existing
// explicit IDs are authoritative; no name-based Drive searching, creation,
// sharing, relocation or deletion occurs even if initialization is retried.
function initializeImageStorage() {
  const lock = LockService.getScriptLock();
  lock.waitLock(10000);
  try {
    const properties = PropertiesService.getScriptProperties();
    const databaseId = properties.getProperty('DATABASE_ID');
    if (!databaseId) throw new Error('Сначала запустите initialize.');
    const marker = imageStorageMarker_(databaseId);
    const previousBinding = properties.getProperty('NEXORA_IMAGE_STORAGE_DB');
    if (previousBinding && previousBinding !== marker) {
      throw new Error('Хранилище изображений привязано к другой базе NEXORA. Проверьте настройки QA.');
    }
    const configured = properties.getProperty('IMAGE_FOLDER_ID');
    const candidate = properties.getProperty('NEXORA_IMAGE_FOLDER_CANDIDATE_ID');
    if (configured) {
      if (candidate && candidate !== configured) {
        throw new Error('IMAGE_FOLDER_ID уже установлен. Автоматическая смена папки запрещена.');
      }
      privateImageFolder_(configured, marker, false);
      properties.setProperties({IMAGE_FOLDER_ID: configured, NEXORA_IMAGE_STORAGE_DB: marker});
      return;
    }
    const legacy = legacyImageFolder_(databaseId);
    if (legacy && candidate && legacy !== candidate) {
      throw new Error('Выбранная папка не совпадает с папкой старых изображений. Файлы не перемещены.');
    }
    const id = legacy || candidate;
    if (!id) {
      throw new Error('Укажите ID одной своей закрытой папки в NEXORA_IMAGE_FOLDER_CANDIDATE_ID и её описание из imageStorageBindingLabel. Новая папка автоматически не создаётся.');
    }
    // Legacy rows prove the previously used parent; a new/empty database
    // requires the owner to mark its candidate explicitly. Never change
    // folder description or access from this initializer.
    privateImageFolder_(id, marker, !legacy);
    properties.setProperties({IMAGE_FOLDER_ID: id, NEXORA_IMAGE_STORAGE_DB: marker});
  } finally {
    lock.releaseLock();
  }
}

function imageRequest_(db, owner, request) {
  if (typeof request.id !== 'string' || !UUID.test(request.id)) {
    return { ok: false, error: 'invalid_image' };
  }
  const id = request.id.toLowerCase();
  const folderId = PropertiesService.getScriptProperties().getProperty('IMAGE_FOLDER_ID');
  const images = db.getSheetByName('Images');
  if (!folderId || !images) return { ok: false, error: 'image_storage_not_initialized' };
  const record = rows_(images, 4).find(row => row[0] === owner && row[1] === id);
  if (request.action === 'image_get') {
    if (!record) return { ok: false, error: 'missing_image' };
    const bytes = DriveApp.getFileById(record[2]).getBlob().getBytes();
    if (bytes.length > MAX_IMAGE_BYTES || binaryHash_(bytes) !== record[3]) {
      return { ok: false, error: 'invalid_image' };
    }
    return { ok: true, data: Utilities.base64Encode(bytes) };
  }
  if (typeof request.data !== 'string' || !/^[A-Za-z0-9+/]+={0,2}$/.test(request.data)) {
    return { ok: false, error: 'invalid_image' };
  }
  const bytes = Utilities.base64Decode(request.data);
  if (bytes.length < 4 || bytes.length > MAX_IMAGE_BYTES
      || (bytes[0] & 255) !== 255 || (bytes[1] & 255) !== 216
      || (bytes[bytes.length - 2] & 255) !== 255 || (bytes[bytes.length - 1] & 255) !== 217) {
    return { ok: false, error: 'invalid_image' };
  }
  const hash = binaryHash_(bytes);
  if (record) return hash === record[3] ? { ok: true } : { ok: false, error: 'image_id_reused' };
  const folder = DriveApp.getFolderById(folderId);
  const name = owner + '-' + id + '.jpg';
  const existing = folder.getFilesByName(name);
  let file;
  if (existing.hasNext()) {
    file = existing.next();
    const existingBytes = file.getBlob().getBytes();
    if (existingBytes.length > MAX_IMAGE_BYTES || binaryHash_(existingBytes) !== hash) {
      return { ok: false, error: 'image_id_reused' };
    }
  } else {
    file = folder.createFile(Utilities.newBlob(bytes, 'image/jpeg', name));
  }
  images.appendRow([owner, id, file.getId(), hash]);
  SpreadsheetApp.flush();
  return { ok: true };
}

function binaryHash_(bytes) {
  return 'sha256:' + Utilities.computeDigest(Utilities.DigestAlgorithm.SHA_256, bytes)
    .map(byte => (byte & 255).toString(16).padStart(2, '0')).join('');
}
