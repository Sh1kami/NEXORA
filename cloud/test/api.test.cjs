const assert = require('node:assert/strict');
const { createHash, createHmac, randomUUID } = require('node:crypto');
const { readFileSync } = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

function fixture(options = {}) {
  const tabs = new Map();
  const properties = new Map();
  const files = new Map();
  const cache = new Map();
  let scriptLocked=false;
  const ownerUser={getEmail:()=>options.folderOwner||'owner@example.invalid'};
  const rootUser={getEmail:()=> 'owner@example.invalid'};
  const rootFolder={getId:()=> 'mock-root',getOwner:()=>rootUser};
  const folder = {
    description:'',
    getId: () => 'test-drive-folder',
    getOwner:()=>ownerUser,
    isTrashed:()=>Boolean(options.folderTrashed),
    getSharingAccess:()=>options.folderPublic?'public':'private',
    getViewers:()=>options.folderViewer?[{getEmail:()=> 'viewer@example.invalid'}]:[],
    getEditors:()=>options.folderEditor?[{getEmail:()=> 'editor@example.invalid'}]:[],
    getDescription(){return this.description;},
    getFilesByName(name) {
      const file = [...files.values()].find(value => value.name === name && !value.isTrashed());
      return { hasNext: () => Boolean(file), next: () => file };
    },
    getFiles() {
      const remaining = [...files.values()].filter(file => !file.isTrashed());
      return {hasNext: () => remaining.length > 0, next: () => remaining.shift()};
    },
    createFile(blob) {
      const id = randomUUID();
      let trashed = false;
      const file = { name: blob.name, getId: () => id, getName: () => blob.name, getBlob: () => blob,
        isTrashed: () => trashed, setTrashed: value => { trashed = value; },
        getParents(){const parents=[folder];return {hasNext:()=>parents.length>0,next:()=>parents.shift()};} };
      files.set(id, file);
      return file;
    }
  };
  const spreadsheet = {
    getId: () => 'private-test-id',
    getSheetByName: name => tabs.get(name),
    insertSheet(name) {
      const rows = [];
      const tab = {
        getLastRow: () => rows.length,
        deleteRow: row => rows.splice(row - 1, 1),
        appendRow: row => rows.push(row),
        getRange(row, col, count, width) {
          return {
            setValue: value => { rows[row - 1][col - 1] = value; },
            setValues: matrix => matrix.forEach((line, dy) => line.forEach((value, dx) => { rows[row - 1 + dy][col - 1 + dx] = value; })),
            getValues: () => rows.slice(row - 1, row - 1 + count)
              .map(cells => cells.slice(col - 1, col - 1 + width))
          };
        }
      };
      tabs.set(name, tab);
      return tab;
    }
  };
  const context = vm.createContext({
    BigInt: undefined,
    Date: class extends Date { static now() { return options.now ?? Date.now(); } },
    SpreadsheetApp: { getActiveSpreadsheet: () => spreadsheet, openById: () => spreadsheet,
      flush() { if (options.failFlush) { options.failFlush = false; throw new Error('simulated interruption'); } } },
    CacheService: { getScriptCache: () => ({
      get: key => cache.get(key) || null, put: (key, value) => cache.set(key, value)
    }) },
    UrlFetchApp: {fetch(url, settings) {
      if(url.startsWith('https://www.googleapis.com/drive/v3/files/')){
        const target=new URL(url);
        const id=decodeURIComponent(target.pathname.split('/').pop());
        const file=files.get(id);
        if(!file)return {getResponseCode:()=>404};
        if(settings.method==='delete'){files.delete(id);return {getResponseCode:()=>204};}
        return {getResponseCode:()=>200,getContentText:()=>JSON.stringify({name:file.name,parents:['test-drive-folder']})};
      }
      if(url==='https://nexora-ai-qa.nexora-shikami.workers.dev/supporters/profile-badges'){
        assert.equal(settings.followRedirects,false);
        assert.equal(scriptLocked,false,'cosmetic network request must not hold script lock');
        const [proof,expiry,hash,mac]=settings.headers.Authorization.slice(7).split('.');
        assert.equal(proof,'nexora-badges-v1');
        assert.equal(hash,createHash('sha256').update(settings.payload).digest('hex'));
        assert.equal(mac,createHmac('sha256',properties.get('NEXORA_AI_GRANT_KEY')).update([proof,expiry,hash].join('.')).digest('hex'));
        const owners=JSON.parse(settings.payload).owners;
        const data=options.badgeReply?.(owners);
        return {getResponseCode:()=>data?200:503,getContentText:()=>JSON.stringify(data)};
      }
      assert.equal(url,'https://nexora-ai.nexora-shikami.workers.dev/google-identity');
      assert.equal(settings.followRedirects,false);
      const [proof,expiry,hash,mac]=settings.headers.Authorization.slice(7).split('.');
      assert.equal(proof,'nexora-google-v1');
      assert.equal(hash,createHash('sha256').update(settings.payload).digest('hex'));
      assert.equal(mac,createHmac('sha256',properties.get('NEXORA_AI_GRANT_KEY')).update([proof,expiry,hash].join('.')).digest('hex'));
      const identityRequest=JSON.parse(settings.payload);
      const subject=options.googleSubjects?.[identityRequest.token];
      options.onGoogleVerify?.(scriptLocked,identityRequest);
      const expires=options.googleExpires??Math.floor(Date.now()/1000)+300;
      return {getResponseCode:()=>subject?200:401,getContentText:()=>JSON.stringify({
        subject,expires,...(identityRequest.strict===true&&!options.oldGoogleVerifier?{strict:true}:{})
      })};
    }},
    ScriptApp:{getOAuthToken:()=>'fixture-token'},
    DriveApp: {
      createFolder: () => {throw new Error('Automatic folder creation is forbidden');},
      getRootFolder:()=>rootFolder,
      getFolderById: id => {if(id!==folder.getId())throw new Error('unknown folder');return folder;},
      getFileById: id => files.get(id), Access: { PRIVATE: 'private' }, Permission: { NONE: 'none' } },
    PropertiesService: {
      getScriptProperties: () => ({
        getProperty: name => properties.get(name),
        setProperty: (name, value) => properties.set(name, value),
        setProperties: values => Object.entries(values).forEach(([name,value])=>properties.set(name,value))
      })
    },
    LockService: { getScriptLock: () => ({tryLock(){if(options.locked||scriptLocked)return false;scriptLocked=true;return true;},waitLock(){if(options.imageStorageLocked||scriptLocked)throw new Error('storage lock busy');scriptLocked=true;},releaseLock(){scriptLocked=false;}}) },
    Utilities: {
      getUuid: randomUUID,
      DigestAlgorithm: { SHA_256: 'sha256' },
      Charset: { UTF_8: 'utf8' },
      computeDigest: (algorithm, input, encoding) => Array.from(createHash(algorithm)
        .update(typeof input === 'string' ? input : Buffer.from(input), encoding).digest()),
      base64Decode: input => Array.from(Buffer.from(input, 'base64')),
      base64Encode: bytes => Buffer.from(bytes).toString('base64'),
      computeHmacSha256Signature: (input,key) => Array.from(createHmac('sha256',key).update(input).digest()),
      newBlob: (bytes, type, name) => ({ name, type, getBytes: () => bytes })
    },
    console,
    ContentService: {
      MimeType: { JSON: 'application/json' },
      createTextOutput: output => ({ setMimeType: () => output })
    }
  });
  vm.runInContext(readFileSync(require('node:path').join(__dirname, '../Code.gs'), 'utf8'), context);
  context.initialize();
  // Explicit fixture provisioning (the real owner creates/selects one
  // private folder, never the app). No folder creation by initialization.
  folder.description=context.imageStorageMarker_(spreadsheet.getId());
  if(!options.unboundImageStorage){
    properties.set('NEXORA_IMAGE_FOLDER_CANDIDATE_ID',folder.getId());
    context.initializeImageStorage();
  }
  function call(action, fields) {
    return JSON.parse(context.doPost({ postData: { contents: JSON.stringify({ action, version: 1, ...fields }) } }));
  }
  call.context = context;
  call.files = files;
  call.properties = properties;
  call.cache = cache;
  call.folder = folder;
  return call;
}

const alice = { nickname: 'Alice', server: 'Alpha', secret: 'a'.repeat(64) };
const bob = { nickname: 'Bob', server: 'Alpha', secret: 'b'.repeat(64) };

test('public statistics exclude QA and count authenticated recent profiles without identifiers',()=>{
  const options={now:1780000000000};
  const call=fixture(options);
  assert.ok(call('register',alice).ok);
  assert.ok(call('register',bob).ok);
  assert.ok(call('register',{nickname:'NEXORA_QA_stats',server:'Alpha',secret:'c'.repeat(64)}).ok);
  const stats=()=>JSON.parse(call.context.doGet({parameter:{stats:'1'}}));
  assert.deepEqual(stats(),{ok:true,registered:2,online:2,window_seconds:300,checked:options.now/1000});
  options.now+=301000;
  call.cache.delete('public-statistics-v1');
  assert.equal(stats().online,0);
  assert.ok(call('authenticate',alice).ok);
  assert.equal(call('authenticate',{...bob,secret:'d'.repeat(64)}).error,'unauthorized');
  call.cache.delete('public-statistics-v1');
  assert.equal(stats().online,1);
});

test('authenticated nickname change preserves owner and accepts an old recovery nickname', () => {
  const call = fixture();
  const original = call('register', alice);
  call('register', bob);
  const rename = { ...alice, owner: original.owner };
  assert.equal(call('profile_nickname', { ...rename, next_nickname: 'Bob' }).error, 'nickname_unavailable');
  assert.equal(call('profile_nickname', { ...rename, secret: bob.secret, next_nickname: 'Carol' }).error, 'unauthorized');
  const renamed = call('profile_nickname', { ...rename, next_nickname: 'Carol' });
  assert.equal(renamed.owner, original.owner);
  assert.equal(renamed.nickname, 'Carol');
  assert.equal(call('authenticate', rename).nickname, 'Carol');
  assert.ok(call('pull',{...rename,after:0}).ok);
  assert.equal(call('profile_nickname', { ...rename, next_nickname: 'Carol' }).owner, original.owner);
});

test('health reports database and image initialization without exposing identifiers', () => {
  const call = fixture();
  const status = () => JSON.parse(call.context.doGet());
  assert.equal(status().initialized,true);
  assert.equal(status().image_storage_initialized,true);
  call.properties.delete('IMAGE_FOLDER_ID');
  assert.equal(status().image_storage_initialized,false);
  call.properties.delete('DATABASE_ID');
  const down = status();
  assert.equal(down.ok,true);
  assert.equal(down.version,1);
  assert.equal(down.initialized,false);
  assert.equal(down.ai_profile_grants,false);
  assert.equal(call('authenticate',alice).error,'not_initialized');
});

test('private image storage never creates folders; explicit binding is isolated, locked, and repeatable',()=>{
  const options={unboundImageStorage:true};
  const call=fixture(options), ctx=call.context, props=call.properties;
  const bind=()=>ctx.initializeImageStorage();
  assert.throws(bind,/NEXORA_IMAGE_FOLDER_CANDIDATE_ID/);
  assert.ok(!props.has('IMAGE_FOLDER_ID'));
  assert.ok(call('register',alice).ok);
  assert.equal(call('image_put',{...alice,id:randomUUID(),data:'/9j/2Q=='}).error,'image_storage_not_initialized');
  assert.ok(!props.has('IMAGE_FOLDER_ID'));
  props.set('NEXORA_IMAGE_FOLDER_CANDIDATE_ID',call.folder.getId());
  const original=call.folder.description;
  call.folder.description=ctx.imageStorageMarker_('different-qa-db');
  assert.throws(bind,/другой базе/);
  assert.ok(!props.has('IMAGE_FOLDER_ID'));
  call.folder.description=original;
  for(const flag of ['folderPublic','folderViewer','folderEditor','folderTrashed']){
    options[flag]=true;
    assert.throws(bind,/закрытую папку/);
    assert.ok(!props.has('IMAGE_FOLDER_ID'));
    options[flag]=false;
  }
  options.folderOwner='other@example.invalid';
  assert.throws(bind,/закрытую папку/);
  options.folderOwner=undefined;
  options.imageStorageLocked=true;
  assert.throws(bind,/storage lock busy/);
  assert.ok(!props.has('IMAGE_FOLDER_ID'));
  options.imageStorageLocked=false;
  bind();bind();bind();
  assert.equal(props.get('IMAGE_FOLDER_ID'),call.folder.getId());
  assert.equal(props.get('NEXORA_IMAGE_STORAGE_DB'),original);
  assert.equal(call.folder.description,original);
  // Simulated cloned properties into a different database cannot change
  // the original deployment's binding, even with the original candidate.
  props.set('DATABASE_ID','different-qa-db');
  assert.throws(bind,/другой базе/);
  assert.equal(props.get('IMAGE_FOLDER_ID'),call.folder.getId());
});

test('missing legacy image-folder ID recovers unique indexed parent but rejects ambiguous migration',()=>{
  const call=fixture(), ctx=call.context, props=call.properties;
  assert.ok(call('register',alice).ok);
  const id=randomUUID(), id2=randomUUID(), data='/9j/2Q==';
  assert.ok(call('image_put',{...alice,id,data}).ok);
  assert.ok(call('image_put',{...alice,id:id2,data}).ok);
  const oldIds=[...call.files.keys()];
  call.folder.description=''; // old deployments predate the DB marker
  for(const key of ['IMAGE_FOLDER_ID','NEXORA_IMAGE_STORAGE_DB','NEXORA_IMAGE_FOLDER_CANDIDATE_ID'])props.delete(key);
  ctx.initializeImageStorage();
  assert.equal(props.get('IMAGE_FOLDER_ID'),call.folder.getId());
  assert.deepEqual([...call.files.keys()],oldIds);
  assert.equal(call('image_get',{...alice,id}).data,data);
  for(const key of ['IMAGE_FOLDER_ID','NEXORA_IMAGE_STORAGE_DB'])props.delete(key);
  const file=call.files.get(oldIds[1]), parentReader=file.getParents;
  file.getParents=()=>{const parents=[{getId:()=> 'different-legacy-parent'}];return {hasNext:()=>parents.length>0,next:()=>parents.shift()};};
  assert.throws(()=>ctx.initializeImageStorage(),/разные старые папки/);
  assert.ok(!props.has('IMAGE_FOLDER_ID'));
  assert.deepEqual([...call.files.keys()],oldIds);
  file.getParents=parentReader;
  props.set('NEXORA_IMAGE_FOLDER_CANDIDATE_ID','wrong-candidate');
  assert.throws(()=>ctx.initializeImageStorage(),/не совпадает/);
  assert.ok(!props.has('IMAGE_FOLDER_ID'));
  props.delete('NEXORA_IMAGE_FOLDER_CANDIDATE_ID');
  ctx.initializeImageStorage();
  assert.equal(props.get('IMAGE_FOLDER_ID'),call.folder.getId());
  assert.deepEqual([...call.files.keys()],oldIds);
  assert.equal(call('image_get',{...alice,id:id2}).data,data);
});

test('AI grants require a real profile, expire, and bind the exact request digest', () => {
  const now = 1780000000000;
  const googleToken='a'.repeat(40)+'.b.c';
  const subject='1'.repeat(64);
  const call = fixture({now,googleSubjects:{[googleToken]:subject}});
  const {owner}=call('register',alice);
  const body_hash='b'.repeat(64);
  const request={...alice,owner,body_hash};
  assert.equal(call('ai_grant',request).error,'ai_unavailable');
  const key='a'.repeat(64);
  call.context.PropertiesService.getScriptProperties().setProperty('NEXORA_AI_GRANT_KEY',key);
  assert.equal(call('ai_grant',{...request,secret:bob.secret}).error,'unauthorized');
  assert.equal(call('ai_grant',{...request,body_hash:'other'}).error,'invalid_request');
  assert.equal(call('ai_grant',request).error,'google_required');
  const {token}=call('ai_grant',{...request,google_token:googleToken});
  const [aud,sub,id,exp,digest,mac]=token.split('.');
  assert.equal(aud,'nexora-ai-v1');
  assert.equal(sub,'11111111-1111-1111-1111-111111111111');
  assert.match(id,/^[0-9a-f-]{36}$/);
  assert.equal(Number(exp),now/1000+90);
  assert.equal(digest,body_hash);
  assert.equal(mac,createHmac('sha256',key).update([aud,sub,id,exp,digest].join('.')).digest('hex'));
  assert.equal(call('authenticate',alice).error,'google_required');
  assert.equal(call('register',{...bob,google_token:googleToken}).error,'google_already_linked');
});

test('AI verification releases the sync lock and rechecks a concurrently rotated credential',()=>{
  const googleToken='a'.repeat(40)+'.b.c';
  const options={googleSubjects:{[googleToken]:'1'.repeat(64)}};
  const call=fixture(options);
  const {owner}=call('register',alice);
  call.properties.set('NEXORA_AI_GRANT_KEY','a'.repeat(64));
  let checked=false;
  options.onGoogleVerify=locked=>{
    assert.equal(locked,false);checked=true;
    const users=call.context.SpreadsheetApp.openById('private-test-id').getSheetByName('Users');
    users.getRange(2,5,1,1).setValue('sha256:'+createHash('sha256').update(bob.secret).digest('hex'));
  };
  const result=call('ai_grant',{...alice,owner,body_hash:'b'.repeat(64),google_token:googleToken});
  assert.equal(checked,true);
  assert.equal(result.error,'unauthorized');
});

test('an interrupted commit can be retried without posting twice', () => {
  const options = {};
  const call = fixture(options);
  call('register', alice);
  const batch = { ...alice, batch: randomUUID(), changes: [
    { entity: 'transactions', id: randomUUID(), base: 0, deleted: false, data: { amount: '500' } }
  ] };
  options.failFlush = true;
  assert.equal(call('push', batch).error, 'temporarily_unavailable');
  assert.equal(call('push', batch).revision, 1);
  assert.equal(call('pull', { ...alice, after: 0 }).batches.length, 1);
});

test('lock contention does not write, and authenticated rate limits are scoped to an owner', () => {
  const options = { locked: true, now: 1_700_000_000_000 };
  const call = fixture(options);
  assert.equal(call('register', alice).error, 'busy');
  options.locked = false;
  assert.ok(call('register', alice).ok);
  assert.ok(call('register', bob).ok);
  for (let i = 0; i < 120; i++) assert.ok(call('authenticate', alice).ok);
  assert.equal(call('authenticate', alice).error, 'quota');
  assert.ok(call('authenticate', bob).ok);
});

test('public goals reveal only selected data and require consent for the specific photo', () => {
  const call = fixture();
  const owner = call('register', alice).owner;
  call('register', bob);
  const goal = randomUUID();
  const media = randomUUID();
  const replacement = randomUUID();
  const jpeg = Buffer.from([255, 216, 255, 217]).toString('base64');
  for (const id of [media, replacement]) assert.ok(call('image_put', { ...alice, id, data: jpeg }).ok);
  const change = (entity, id, data, base = 0) => ({ entity, id, base, deleted: false, data: { server: 'Alpha', ...data } });
  const privateGoal = change('goals', goal, {
    name: 'Закрытая цель', price: '100', is_public: false,
    public_photo: true, public_media: media, description: 'приватный комментарий'
  });
  const photo = change('images', goal, { entity: 'goal', media_id: media });
  const push = changes => call('push', { ...alice, batch: randomUUID(), changes });
  const directory = () => call('players', bob).players.find(player => player.nickname === alice.nickname);
  const view = () => call('public_goal_image', { ...bob, player: 'Alice', goal });
  assert.equal(call('public_goal_image',{...bob,player:'Alice',goal,owner}).error,'unauthorized');
  const first = push([privateGoal, photo]).revision;
  assert.deepEqual(directory().goals, []);
  assert.equal(view().error, 'missing_image');
  const publicGoal = { ...privateGoal, base: first, data: { ...privateGoal.data, is_public: true } };
  const second = push([publicGoal]).revision;
  const summary = directory().goals[0];
  assert.deepEqual(summary, { id: goal, title: 'Закрытая цель', main: false, photo: true, target:'100' });
  assert.equal(view().data, jpeg);
  assert.equal(call('image_get', { ...bob, id: media }).error, 'missing_image');
  assert.ok(push([{ ...photo, base: first, data: { ...photo.data, media_id: replacement } }]).ok);
  assert.equal(view().error, 'missing_image');
  assert.ok(push([{ ...publicGoal, base: second, data: { ...publicGoal.data, is_public: false } }]).ok);
  assert.deepEqual(directory().goals, []);
});

test('case-insensitive nickname and retry with the same key', () => {
  const call = fixture();
  const result = call('register', alice);
  assert.equal(result.ok, true);
  assert.equal(call('register', alice).owner, result.owner);
  assert.equal(call('register', { ...bob, nickname: 'aLiCe' }).error, 'nickname_unavailable');
  assert.equal(call('authenticate', { ...alice, secret: bob.secret }).error, 'unauthorized');
});

test('private rows remain scoped to the authenticated account', () => {
  const call = fixture();
  const first = call('register', alice);
  call('register', bob);
  const change = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false, data: { amount: '500' } };
  assert.equal(call('push', { ...alice, batch: randomUUID(), changes: [change] }).ok, true);
  assert.equal(call('pull', { ...bob, owner: first.owner, after: 0 }).error, 'unauthorized');
  assert.equal(call('pull',{...bob,after:0}).batches.length,0);
  assert.equal(call('pull', { ...alice, after: 0 }).batches[0].changes[0].data.amount, '500');
});

test('account deletion authenticates owner, erases private data and preserves other revision cursors', () => {
  const call = fixture();
  const {owner} = call('register', alice);
  const second = call('register', bob);
  for (const [person, amount] of [[alice, '100'], [bob, '200'], [alice, '300']]) {
    const change = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false, data: {amount} };
    assert.ok(call('push', {...person, batch: randomUUID(), changes: [change]}).ok);
  }
  const photo = randomUUID(), otherPhoto = randomUUID();
  assert.ok(call('image_put', {...alice, id: photo, data: '/9j/2Q=='}).ok);
  assert.ok(call('image_put', {...bob, id: otherPhoto, data: '/9j/2Q=='}).ok);
  assert.ok(call('privacy_set', {...alice, options:{capital:true}}).ok);
  assert.equal(call('delete_account', {...bob, owner, confirm:true}).error, 'unauthorized');
  assert.equal(call('delete_account', {...alice, owner, confirm:false}).error, 'invalid_request');
  assert.deepEqual(call('delete_account', {...alice, owner, confirm:true}), {ok:true, owner});
  assert.deepEqual(call('delete_account', {...alice, owner, confirm:true}), {ok:true, owner});
  assert.equal(call('authenticate', {...alice, owner}).error, 'unauthorized');
  assert.equal(call('authenticate', {...bob, owner:second.owner}).owner, second.owner);
  const pull = call('pull', {...bob, after:0});
  assert.equal(pull.cursor, 3);
  assert.equal(pull.batches.length, 1);
  assert.equal(pull.batches[0].revision, 2);
  assert.equal(pull.batches[0].changes[0].data.amount, '200');
  assert.ok(![...call.files.values()].find(file=>file.name.startsWith(owner)));
  assert.ok(![...call.files.values()].find(file=>file.name.startsWith(second.owner)).isTrashed());
  assert.equal(call('image_get', {...bob, id:otherPhoto}).ok, true);
  assert.notEqual(call('register', {...alice,secret:'c'.repeat(64)}).owner, owner);
});

test('shared goal requests require the right recipient, contributions stay exact, and QA data is isolated', () => {
  const call=fixture();
  const {owner}=call('register',alice);
  const bobId=call('register',bob).owner;
  const carol={nickname:'Carol Smith',server:'Alpha',secret:'c'.repeat(64)};
  const carolId=call('register',carol).owner;
  const qa={nickname:'NEXORA_QA_One',server:'Alpha',secret:'d'.repeat(64)};
  call('register',qa);
  const id=randomUUID();
  const create={...alice,id,title:'Совместная машина',target:'9007199254740993'};
  assert.ok(call('shared_goal_create',create).ok);
  assert.ok(call('shared_goal_create',create).ok);
  assert.equal(call('shared_goal_list',qa).goals.length,0);
  assert.equal(call('shared_goal_contribute',{...bob,goal:id,amount:'100'}).error,'invalid_request');
  assert.equal(call('shared_goal_invite',{...bob,goal:id,invitee:carol.nickname}).error,'unauthorized');
  assert.ok(call('shared_goal_invite',{...alice,goal:id,invitee:carol.nickname}).ok);
  const invite=call('shared_goal_notifications',carol).pending[0];
  assert.equal(call('shared_goal_respond',{...bob,goal:id,id:invite.id,accept:true}).error,'unauthorized');
  assert.ok(call('shared_goal_respond',{...carol,goal:id,id:invite.id,accept:true}).ok);
  assert.ok(call('shared_goal_join',{...bob,goal:id}).ok);
  const join=call('shared_goal_notifications',alice).pending[0];
  assert.ok(call('shared_goal_respond',{...alice,goal:id,id:join.id,accept:true}).ok);
  for(const [player,amount] of [[alice,'9007199254740993'],[bob,'5'],[carol,'10']])
    assert.ok(call('shared_goal_contribute',{...player,goal:id,amount}).ok);
  assert.equal(call('shared_goal_contribute',{...bob,goal:id,amount:'9223372036854775808'}).error,'invalid_request');
  const shared=call('shared_goal_list',bob).goals[0];
  assert.equal(shared.total,'9007199254741008');
  assert.equal(shared.contributions.length,3);
  assert.equal(shared.contributions.find(entry=>entry.mine).amount,'5');
  assert.ok(call('delete_account',{...bob,owner:bobId,confirm:true}).ok);
  assert.equal(call('shared_goal_list',carol).goals[0].total,'9007199254741003');
  assert.ok(call('delete_account',{...alice,owner,confirm:true}).ok);
  assert.equal(call('shared_goal_list',carol).goals.length,0);
  assert.equal(call('authenticate',{...carol,owner:carolId}).owner,carolId);
});

test('mandatory Google authentication binds the profile and rejects reuse or mismatched identities', () => {
  const token='a'.repeat(40)+'.b.c',other='d'.repeat(40)+'.e.f';
  const call=fixture({googleSubjects:{[token]:'1'.repeat(64),[other]:'2'.repeat(64)}});
  call.properties.set('NEXORA_GOOGLE_REQUIRED','1');
  call.properties.set('NEXORA_AI_GRANT_KEY','a'.repeat(64));
  assert.equal(call('register',alice).error,'google_required');
  const {owner}=call('register',{...alice,google_token:token});
  assert.ok(owner);
  assert.equal(call('register',{...bob,google_token:token}).error,'google_already_linked');
  assert.equal(call('authenticate',{...alice,owner,google_token:other}).error,'google_mismatch');
  assert.equal(call('pull',{...alice,after:0}).error,'google_required');
  assert.ok(call('pull',{...alice,after:0,google_token:token}).ok);
  assert.equal(call('ai_grant',{...alice,owner,body_hash:'b'.repeat(64)}).error,'google_required');
  assert.ok(call('ai_grant',{...alice,owner,body_hash:'b'.repeat(64),google_token:token}).ok);
  const recoveredSecret='e'.repeat(64);
  assert.equal(call('google_recover',{nickname:'google-recovery',secret:recoveredSecret,google_token:other}).error,'google_profile_missing');
  const recovered=call('google_recover',{nickname:'google-recovery',secret:recoveredSecret,google_token:token});
  assert.equal(recovered.owner,owner);
  assert.equal(recovered.nickname,alice.nickname);
  assert.equal(call('authenticate',{...alice,owner,google_token:token}).error,'unauthorized');
  assert.ok(call('authenticate',{...alice,owner,secret:recoveredSecret,google_token:token}).ok);
  assert.ok(call('delete_account',{...alice,owner,secret:recoveredSecret,confirm:true}).ok);
  assert.ok(call('register',{...bob,google_token:token}).ok);
});

test('farm trip records retain exact payout and are hidden from older sync clients',()=>{
  const call=fixture();
  call('register',alice);
  const session=randomUUID();
  const farm={entity:'farmSessions',id:session,deleted:false,base:0,data:{server:'Alpha',title:'Дальнобойщик'}};
  assert.ok(call('push',{...alice,batch:randomUUID(),changes:[farm]}).ok);
  const trip={entity:'farmTrips',id:randomUUID(),base:0,deleted:false,data:{
    server:'Alpha',session,observed_at:100,distance_m:8000,duration_s:476,fuel_ml:18000,payout:'16914',cargo:'Мешки пшеницы'
  }};
  assert.ok(call('push',{...alice,batch:randomUUID(),changes:[trip]}).ok);
  const legacy=call('pull',{...alice,after:0,rental_sync:true});
  assert.equal(legacy.cursor,2);
  assert.equal(legacy.batches.length,1);
  const modern=call('pull',{...alice,after:0,rental_sync:true,farm_trip_sync:true});
  assert.equal(modern.batches[1].changes[0].data.payout,'16914');
  assert.equal(call('push',{...alice,batch:randomUUID(),changes:[{...trip,id:randomUUID(),data:{...trip.data,payout:'9223372036854775808'}}]}).error,'invalid_change');
});

test('retry keeps the revision and conflicting versions are returned', () => {
  const call = fixture();
  call('register', alice);
  const change = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false, data: { amount: '500' } };
  const push = { ...alice, batch: randomUUID(), changes: [change] };
  const first = call('push', push);
  assert.equal(first.revision, 1);
  assert.deepEqual(call('push', push), first);
  assert.equal(call('pull', { ...alice, after: 0 }).batches.length, 1);
  const conflict = call('push', { ...push, batch: randomUUID() });
  assert.equal(conflict.error, 'conflict');
  assert.equal(conflict.conflicts[0].existing.revision, 1);
});

test('directory and rankings apply opt-in privacy and exclude opening balances from earnings', () => {
  const call = fixture();
  call('register', alice);
  call('register', bob);
  const account = randomUUID();
  const accountChange = { entity: 'accounts', id: account, base: 0, deleted: false,
    data: { server: 'Alpha', available: true, name: 'private-account' } };
  const income = (kind, amount) => ({ entity: 'transactions', id: randomUUID(), base: 0, deleted: false,
    data: { server: 'Alpha', kind, amount, credit: account, date: 1, comment: 'private-detail' } });
  assert.equal(call('push', { ...alice, batch: randomUUID(), changes: [accountChange, income(1, '700'), income(2, '300')] }).ok, true);
  const before = call('players', bob).players.find(player => player.nickname === 'Alice');
  assert.deepEqual(before.stats, {});
  assert.equal(call('privacy_set', { ...alice, options: { capital: true, earnings: true } }).ok, true);
  const ranked = call('rankings', { ...bob, metric: 'earnings' }).players;
  assert.equal(ranked.length, 1);
  assert.deepEqual(ranked[0].stats, { capital: '1000', earnings: '300' });
  assert.doesNotMatch(JSON.stringify(ranked), /private-account|private-detail/);
  assert.equal(call('privacy_set', { ...alice, options: { capital: false } }).ok, true);
  assert.deepEqual(call('rankings', { ...bob, metric: 'capital' }).players, []);
});

test('published character number is opt-in, scoped to the active server and independent of privacy toggles', () => {
  const call = fixture();
  call('register', alice);
  call('register', bob);
  const summary = () => call('players', { ...bob, server: '' }).players.find(player => player.nickname === alice.nickname);
  assert.equal(summary().static_id, undefined);
  assert.equal(call('public_static', { ...alice, server: 'Other', static_id: '4321' }).error, 'invalid_server');
  assert.equal(call('public_static', { ...alice, static_id: '=4321' }).error, 'invalid_static_id');
  assert.equal(call('public_static', { ...alice, static_id: '004321' }).static_id, '004321');
  assert.equal(call('public_static', {...bob,static_id:'4321'}).error,'static_id_unavailable');
  assert.ok(call('privacy_set', { ...alice, options: { lastSync: true } }).ok);
  assert.deepEqual(call('privacy_get', alice).options, { lastSync: true });
  assert.equal(summary().static_id, '004321');
  assert.ok(call('profile_server', { ...alice, server: 'Other' }).ok);
  assert.equal(summary().static_id, undefined);
  assert.ok(call('profile_server', alice).ok);
  assert.equal(summary().static_id, '004321');
  assert.equal(call('public_static', { ...alice, static_id: null }).static_id, null);
  assert.equal(summary().static_id, undefined);
});

test('private image upload is idempotent and cannot be read by another account', () => {
  const call = fixture();
  call('register', alice);
  call('register', bob);
  const id = randomUUID();
  const data = Buffer.from([255,216,1,255,217]).toString('base64');
  assert.equal(call('image_put', { ...alice, id, data }).ok, true);
  assert.equal(call('image_put', { ...alice, id, data }).ok, true);
  assert.equal(call.files.size, 1);
  const different = Buffer.from([255,216,2,255,217]).toString('base64');
  assert.equal(call('image_put', { ...alice, id, data: different }).error, 'image_id_reused');
  assert.deepEqual(call('image_get', { ...alice, id }), { ok: true, data });
  assert.equal(call('image_get', { ...bob, id }).error, 'missing_image');
  assert.equal(call('image_put', { ...bob, id, data: 'dGVzdA==' }).error, 'invalid_image');
});

test('QA accounts stay out of public routes even with opt-in and explicit photo consent', () => {
  const call = fixture();
  const qa = { ...alice, nickname: 'NeXoRa_QA_Photo' };
  const goal = randomUUID();
  const media = randomUUID();
  assert.equal(call('register', qa).rental_sync, true);
  assert.ok(call('register', bob).ok);
  assert.ok(call('privacy_set', { ...qa, options: { achievements: true, capital: true } }).ok);
  assert.ok(call('image_put', { ...qa, id: media, data: '/9j/2Q==' }).ok);
  assert.ok(call('push', { ...qa, batch: randomUUID(), changes: [
    { entity: 'goals', id: goal, base: 0, deleted: false, data: {
      server: qa.server, name: 'QA', is_public: true, public_photo: true, public_media: media,
    } },
    { entity: 'images', id: goal, base: 0, deleted: false, data: {
      server: qa.server, entity: 'goal', media_id: media,
    } },
  ] }).ok);
  assert.deepEqual(call('players', bob).players.map(player => player.nickname), [bob.nickname]);
  for (const metric of ['achievements', 'capital']) {
    assert.deepEqual(call('rankings', { ...bob, metric }).players, []);
  }
  assert.equal(call('public_goal_image', { ...bob, player: qa.nickname, goal }).error, 'missing_image');
  assert.equal(call('image_get', { ...qa, id: media }).data, '/9j/2Q==');
});

test('legacy clients advance past rental records without receiving unsupported entities', () => {
  const call = fixture();
  assert.ok(call('register', alice).ok);
  const id = randomUUID();
  const asset = { entity: 'rentalAssets', id, base: 0, deleted: false, data: { server: 'Alpha', title: 'QA' } };
  const photo = { entity: 'rentalPhotos', id, base: 0, deleted: false, data: { server: 'Alpha', media_id: randomUUID() } };
  const account = { entity: 'accounts', id: randomUUID(), base: 0, deleted: false, data: { server: 'Alpha' } };
  assert.ok(call('push', { ...alice, batch: randomUUID(), changes: [asset, account] }).ok);
  assert.ok(call('push', { ...alice, batch: randomUUID(), changes: [photo] }).ok);
  const legacy = call('pull', { ...alice, after: 0 });
  assert.equal(legacy.cursor, 2);
  assert.deepEqual(legacy.batches.map(batch => batch.changes), [[account]]);
  const current = call('pull', { ...alice, after: 0, rental_sync: true });
  assert.equal(current.cursor, legacy.cursor);
  assert.deepEqual(current.batches.map(batch => batch.changes), [[asset, account], [photo]]);
});

test('changing the key revokes the old credential and preserves ownership', () => {
  const call = fixture();
  const registration = call('register', alice);
  call('register', bob);
  const next = 'c'.repeat(64);
  assert.equal(call('rotate_key', { ...alice, secret: bob.secret, next_secret: next }).error, 'unauthorized');
  assert.equal(call('rotate_key', { ...alice, next_secret: next }).owner, registration.owner);
  assert.equal(call('authenticate', alice).error, 'unauthorized');
  const auth = call('authenticate', { ...alice, secret: next });
  assert.equal(auth.owner, registration.owner);
  const moved = call('profile_server', { ...alice, secret: next, server: 'Beta' });
  assert.equal(moved.server, 'Beta');
  assert.equal(call('authenticate', { ...alice, secret: next }).server, 'Beta');
});

test('stock accepts FIFO partial sales and rejects a competing sale atomically', () => {
  const call = fixture();
  call('register', alice);
  call('register', bob);
  const product = randomUUID();
  const purchase = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false,
    data: { category: 'Товарная партия', server: 'Alpha', kind: 4, date: 100, amount: '100',
      comment: JSON.stringify({ product, units: '3', name: 'Тест' }) } };
  const sale = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false,
    data: { category: 'Продажа из партии', server: 'Alpha', kind: 5, date: 101, amount: '97',
      comment: JSON.stringify({ product, units: '2', price: '50', commission_bps: 300, cost: '66' }) } };
  const send = (owner, changes) => call('push', { ...owner, batch: randomUUID(), changes });
  assert.ok(send(alice, [purchase, sale]).ok);
  const unrelated = { entity: 'transactions', id: randomUUID(), base: 0, deleted: false,
    data: { amount: '1' } };
  const competing = { ...sale, id: randomUUID(), data: { ...sale.data, date: 102 } };
  assert.equal(send(alice, [unrelated, competing]).error, 'invalid_stock');
  assert.equal(send(bob, [sale]).error, 'invalid_stock');
  const finalSale = { ...competing, id: randomUUID(), data: { ...competing.data, amount: '49',
    comment: JSON.stringify({ product, units: '1', price: '50', commission_bps: 300, cost: '34' }) } };
  const retry = { ...alice, batch: randomUUID(), changes: [unrelated] };
  const independent = call('push', retry);
  assert.ok(independent.ok);
  assert.equal(call('push', retry).revision, independent.revision);
  assert.ok(send(alice, [finalSale]).ok);
  const pull = call('pull', { ...alice, after: 0 });
  const changes = pull.batches.flatMap(batch => batch.changes);
  assert.equal(pull.batches.length, 3);
  assert.equal(changes.length, 4);
  assert.equal(changes.filter(change => change.id === unrelated.id).length, 1);
  assert.ok(changes.every(change => change.id !== competing.id));
});

test('editor smoke function runs with the integer constructor unavailable', () => {
  const call = fixture();
  assert.doesNotThrow(() => call.context.verifyV8Compatibility());
});

test('decimal operations match exact signed arithmetic and i64 input limits', () => {
  const { addInt_, subtractInt_, compareInt_, multiplyDivide_, readI64_ } = fixture().context;
  assert.equal(readI64_('-9223372036854775808'), '-9223372036854775808');
  assert.equal(readI64_('-9223372036854775809'), null);
  assert.equal(readI64_('9223372036854775808'), null);
  assert.equal(readI64_('-000'), '0');
  assert.equal(readI64_('1e19'), null);
  assert.equal(readI64_(9007199254740992), null);
  assert.equal(multiplyDivide_('-1', '1', '2'), '0');
  let seed = 0xad746241;
  const next = () => {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return BigInt(seed >>> 0);
  };
  const wide = () => (next() << 64n) + (next() << 32n) + next();
  for (let i = 0; i < 180; i++) {
    const a = wide() * (i % 2 ? -1n : 1n);
    const b = wide() * (i % 3 ? -1n : 1n);
    const c = wide() + 1n;
    assert.equal(addInt_(String(a), String(b)), String(a + b));
    assert.equal(subtractInt_(String(a), String(b)), String(a - b));
    assert.equal(Math.sign(compareInt_(String(a), String(b))), a < b ? -1 : a > b ? 1 : 0);
    const unsigned = b < 0n ? -b : b;
    assert.equal(multiplyDivide_(String(a), String(unsigned), String(c)), String(a * unsigned / c));
  }
});

test('stock keeps wide FIFO costs and commissions exact and rejects i64 overflow', () => {
  const call = fixture();
  call('register', alice);
  const max = '9223372036854775807';
  const product = randomUUID();
  const stock = (kind, date, amount, details, id = randomUUID()) => ({
    entity: 'transactions', id, base: 0, deleted: false,
    data: { server: 'Alpha', kind, date, amount,
      category: kind === 4 ? 'Товарная партия' : 'Продажа из партии',
      comment: JSON.stringify({ product, ...details }) }
  });
  const send = (...changes) => call('push', { ...alice, batch: randomUUID(), changes });
  assert.ok(send(stock(4, 1, max, { units: '3' })).ok);
  assert.equal(send(stock(4, 2, '1', { units: '1' })).error, 'invalid_stock');
  const sale = { units: '2', price: '4500000000000000001', commission_bps: 333, cost: '6148914691236517204' };
  assert.equal(send(stock(5, 2, '8700300000000000003', sale)).error, 'invalid_stock');
  assert.equal(send(stock(5, 2, '8700300000000000002', { ...sale, cost: '6148914691236517205' })).error, 'invalid_stock');
  assert.equal(send(stock(5, 2, '1844674407370956', { ...sale, price: max, commission_bps: 9999 })).error, 'invalid_stock');
  assert.ok(send(stock(5, 2, '8700300000000000002', sale)).ok);
  assert.ok(send(stock(5, 3, '5', { units: '1', price: '5', commission_bps: 0, cost: '3074457345618258603' })).ok);
  assert.equal(send(stock(5, 4, '5', { units: '1', price: '5', commission_bps: 0, cost: '0' })).error, 'invalid_stock');
  assert.equal(send(stock(4, 4, '1', { units: '9223372036854775808' })).error, 'invalid_stock');
  assert.ok(send(stock(4, 4, '2', { units: max })).ok);
  assert.equal(send(stock(4, 5, '1', { units: '1' })).error, 'invalid_stock');
  assert.equal(send(stock(5, 5, '1', { units: '1', price: '1', commission_bps: 0 })).error, 'invalid_stock');
  assert.ok(send(stock(5, 5, '1', { units: '1', price: '1', commission_bps: 0, cost: '0' })).ok);
});

test('rankings, percentages and negative hourly totals remain exact beyond safe JS integers', () => {
  const call = fixture();
  const change = (entity, data, id = randomUUID()) => ({
    id, entity, base: 0, deleted: false, data: { server: 'Alpha', date: 1, ...data }
  });
  for (const [player, extra] of [[alice, '9007199254740993'], [bob, '9007199254740994']]) {
    assert.ok(call('register', player).ok);
    assert.ok(call('privacy_set', { ...player, options: { capital: true, goalProgress: true, hourly: true } }).ok);
    const account = change('accounts', { available: true });
    const expense = change('transactions', { kind: 3, amount: '5' });
    assert.ok(call('push', { ...player, batch: randomUUID(), changes: [
      account, change('transactions', { kind: 1, amount: '9223372036854775807', credit: account.id }),
      change('transactions', { kind: 1, amount: extra, credit: account.id }), expense,
      change('farmSessions', { state: 2, ended: 1, active_seconds: 7, entries: [expense.id] }),
    ] }).ok);
  }
  const ranked = call('rankings', { ...alice, metric: 'capital' });
  assert.deepEqual(ranked.players.map(row => [row.nickname, row.stats.capital, row.stats.hourly]), [
    ['Bob', '9232379236109516801', '-2571'], ['Alice', '9232379236109516800', '-2571']
  ]);
  const goal = change('goals', { name: 'Точный процент', is_public: true, price: '9007199254741000' });
  const initial = change('accounts', { available: true });
  const newcomer = { ...alice, nickname: 'Charlie' };
  assert.ok(call('register', newcomer).ok);
  assert.ok(call('privacy_set', { ...newcomer, options: { goalProgress: true } }).ok);
  assert.ok(call('push', { ...newcomer, batch: randomUUID(), changes: [
    initial, goal, change('transactions', { kind: 1, amount: '9007199254740999', credit: initial.id })
  ] }).ok);
  assert.equal(call('players', alice).players.find(row => row.nickname === 'Charlie').goals[0].percent, 99);
});


test('directory cosmetic owner is exact verified linked identity and optional signed support bridge never leaks owner UUIDs', () => {
  const tokenA='aaa.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbb';
  const tokenB='bbb.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.ccc';
  const subjectA='1'.repeat(64),subjectB='2'.repeat(64);
  let received=[];
  const options={googleSubjects:{[tokenA]:subjectA,[tokenB]:subjectB}};
  const call=fixture(options);
  call.properties.set('NEXORA_AI_GRANT_KEY','f'.repeat(64));
  const a=call('register',{...alice,google_token:tokenA});
  const b=call('register',{...bob,google_token:tokenB});
  const auth={...alice,owner:a.owner,google_token:tokenA};
  assert.ok(a.ok&&b.ok);
  const unlinked=call('register',{nickname:'Unlinked',server:'Alpha',secret:'e'.repeat(64)});
  const qa=call('register',{nickname:'NEXORA_QA_badges',server:'Alpha',secret:'c'.repeat(64)});
  assert.ok(unlinked.ok&&qa.ok);
  const get=()=>call('players',{...auth,period:'all'});
  assert.ok(get().players.every(player=>!player.cosmetics));
  call.properties.set('NEXORA_OWNER_PROFILE_ID',a.owner);
  assert.ok(get().players.every(player=>!player.cosmetics)); // UUID alone is not sufficient.
  call.properties.set('NEXORA_OWNER_GOOGLE_SUBJECT_HASH',subjectB);
  assert.ok(get().players.every(player=>!player.cosmetics)); // wrong Google subject.
  call.properties.set('NEXORA_OWNER_GOOGLE_SUBJECT_HASH',subjectA);
  assert.deepEqual(get().players.find(player=>player.nickname==='Alice').cosmetics,{owner:true});
  assert.equal(get().players.find(player=>player.nickname==='Bob').cosmetics,undefined);
  call.properties.set('NEXORA_SUPPORTER_BADGES','1');
  call.properties.set('NEXORA_SUPPORTER_BADGES_ENDPOINT','https://nexora-ai-qa.nexora-shikami.workers.dev/supporters/profile-badges');
  options.badgeReply=owners=>{received=owners; return {badges:[{owner:b.owner,tier:'diamond'}]};};
  let page=get();
  assert.deepEqual(new Set(received),new Set([a.owner,b.owner]));
  assert.ok(!received.includes(unlinked.owner)&&!received.includes(qa.owner));
  assert.deepEqual(page.players.find(player=>player.nickname==='Bob').cosmetics,{supporter:'diamond'});
  assert.deepEqual(page.players.find(player=>player.nickname==='Alice').cosmetics,{owner:true});
  assert.ok(![a.owner,b.owner,subjectA,subjectB].some(value=>JSON.stringify(page).includes(value)));
  assert.equal(call('players',{...auth,secret:'d'.repeat(64),cosmetics:{owner:true}}).ok,false);
  assert.ok(call('profile_nickname',{...auth,next_nickname:'Renamed'}).ok);
  page=get();
  assert.deepEqual(page.players.find(player=>player.nickname==='Renamed').cosmetics,{owner:true});
  options.badgeReply=()=>({badges:[{owner:b.owner,tier:'owner'}]});
  assert.equal(get().players.find(player=>player.nickname==='Bob').cosmetics,undefined);
  options.badgeReply=()=>({badges:[{owner:b.owner,tier:'gold'},{owner:unlinked.owner,tier:'gold'}]});
  assert.equal(get().players.find(player=>player.nickname==='Bob').cosmetics,undefined);
  call.properties.set('NEXORA_SUPPORTER_BADGES_ENDPOINT','https://untrusted.example/supporters/profile-badges');
  assert.equal(get().players.find(player=>player.nickname==='Bob').cosmetics,undefined);
  call.properties.set('NEXORA_SUPPORTER_BADGES_ENDPOINT','https://nexora-ai-qa.nexora-shikami.workers.dev/supporters/profile-badges');
  options.badgeReply=()=>null; // backend unavailable, normal directory and owner label remain.
  assert.ok(get().ok);
  assert.deepEqual(get().players.find(player=>player.nickname==='Renamed').cosmetics,{owner:true});
});


test('registration static confirmation is atomic, normalized and unique across canonical server names',()=>{
  const call=fixture();
  call.properties.set('NEXORA_STATIC_REQUIRED','1');
  assert.equal(call('register',alice).error,'static_id_required');
  assert.equal(call('register',{...alice,static_id:'00042'}).error,'static_id_required');
  assert.equal(call('register',{...alice,static_id:'000',static_confirmed:true}).error,'static_id_required');
  assert.equal(call('register',{...alice,static_id:'42.5',static_confirmed:true}).error,'static_id_required');
  const first=call('register',{...alice,static_id:' 00042 ',static_confirmed:true});
  assert.ok(first.ok);assert.deepEqual(first.static_identity,{server:'Alpha',static_id:'42',locked:true,legacy_static_id:null,legacy_ambiguous:false});
  assert.equal(call('register',{...bob,server:'aLpHa',static_id:'42',static_confirmed:true}).error,'static_id_unavailable');
  assert.ok(call('register',{...bob,server:'Other',static_id:'42',static_confirmed:true}).ok);
  const retry=call('register',{...alice,static_id:'42',static_confirmed:true});
  assert.equal(retry.owner,first.owner);assert.equal(retry.static_identity.static_id,'42');
  assert.equal(call('register',{...alice,static_id:'43',static_confirmed:true}).error,'static_id_locked');
  assert.ok(call('authenticate',alice).ok);
  assert.ok(call('register',alice).ok); // old-client retry remains compatible
});

test('locked static cannot be erased or changed through legacy routes, nickname or case/server switching; owner access only',()=>{
  const call=fixture();
  const identity=call('register',{...alice,static_id:'00120',static_confirmed:true});
  const auth={...alice,owner:identity.owner};
  call('register',bob);
  for(const replacement of [null,'121','000','abc'])assert.equal(call('public_static',{...auth,static_id:replacement}).error,'static_id_locked');
  assert.equal(call('public_static',{...auth,static_id:'000120'}).static_id,'120');
  assert.equal(call('profile_static',{...auth,static_id:'121',static_confirmed:true}).error,'static_id_locked');
  assert.equal(call('profile_static',{...auth,secret:bob.secret,static_id:'121',static_confirmed:true}).error,'unauthorized');
  assert.equal(call('static_support_change',{...auth,admin:true,static_id:'121',confirm:true}).error,'unknown_action');
  assert.ok(call('profile_nickname',{...auth,next_nickname:'Renamed'}).ok);
  assert.ok(call('profile_server',{...auth,server:'alpha'}).ok);
  assert.equal(call('profile_static',{...auth,server:'ALPHA'}).static_identity.static_id,'120');
  assert.equal(call('public_static',{...auth,server:'alpha',static_id:'121'}).error,'static_id_locked');
  assert.ok(call('profile_server',{...auth,server:'Other',static_id:'888',static_confirmed:true}).ok);
  assert.equal(call('profile_static',{...auth,server:'Other'}).static_identity.static_id,'888');
  assert.equal(call('profile_server',{...auth,server:'Alpha',static_id:'777',static_confirmed:true}).error,'static_id_locked');
  assert.ok(call('profile_server',{...auth,server:'Alpha'}).ok);
  assert.equal(call('profile_static',{...auth}).static_identity.static_id,'120');
  assert.ok(call('privacy_set',{...auth,options:{capital:false}}).ok);
  const visible=call('players',bob).players.find(player=>player.nickname==='Renamed');
  assert.equal(visible.static_id,'120');assert.equal(visible.stats.capital,undefined);
  assert.ok(!JSON.stringify(visible).includes(identity.owner));
  assert.equal(call('profile_static',{...bob,static_id:'120',static_confirmed:true}).error,'static_id_unavailable');
});

test('legacy display remains unconfirmed until explicit review; existing records and old sync survive phased enforcement',()=>{
  const call=fixture();
  const original=call('register',alice);
  assert.ok(call('public_static',{...alice,static_id:'00421'}).ok);
  assert.equal(call('profile_static',alice).static_identity.legacy_static_id,'421');
  assert.equal(call('profile_static',alice).static_identity.locked,false);
  assert.equal(call('players',alice).players[0].static_id,'00421');
  call.properties.set('NEXORA_STATIC_REQUIRED','1');
  assert.ok(call('authenticate',alice).ok);
  assert.ok(call('pull',{...alice,after:0}).ok);
  assert.equal(call('register',{...bob,static_id:'421',static_confirmed:true}).error,'static_id_unavailable');
  assert.equal(call('profile_static',{...alice,static_id:'422',static_confirmed:true}).error,'static_legacy_changed');
  assert.equal(call('public_static',alice).static_id,'00421');
  assert.equal(call('profile_static',{...alice,static_id:'422',static_confirmed:true,previous_static_id:'421'}).static_identity.static_id,'422');
  assert.equal(call('profile_static',alice).static_identity.locked,true);
  assert.equal(call('public_static',alice).static_id,'422');
  assert.ok(call('register',{...bob,static_id:'421',static_confirmed:true}).ok); // superseded legacy no longer reserves it
  assert.ok(call('authenticate',{...alice,owner:original.owner}).ok);
  assert.equal(call('profile_static',{...alice,static_id:'421',static_confirmed:true,previous_static_id:'422'}).error,'static_id_locked');
  const qa={nickname:'NEXORA_QA_static',server:'Alpha',secret:'d'.repeat(64),static_id:'422',static_confirmed:true};
  assert.ok(call('register',qa).ok); // QA namespace separate, never public
  assert.equal(call('players',alice).players.some(player=>player.nickname===qa.nickname),false);
});

test('uninitialized static migration fails closed on claims, not existing normal authentication',()=>{
  const call=fixture();call('register',alice);
  call.properties.delete('NEXORA_STATIC_SCHEMA');
  assert.ok(call('authenticate',alice).ok);
  assert.equal(call('profile_static',alice).static_locking,false);
  assert.equal(call('profile_static',{...alice,static_id:'111',static_confirmed:true}).error,'static_not_initialized');
});


test('nickname style uses exact verified creator identity, strict presets and private profile options',()=>{
  const token='styleheader.stylepayloadlong.stylesignature',subject='7'.repeat(64);
  const call=fixture({googleSubjects:{[token]:subject}});
  call.properties.set('NEXORA_AI_GRANT_KEY','f'.repeat(64));
  const registered=call('register',{...alice,google_token:token,static_id:'001234',static_confirmed:true});
  assert.ok(registered.ok);
  const auth={...alice,owner:registered.owner,google_token:token};
  const style={gradient:'aurora',glow:'soft',shimmer:'subtle',font:'inter'};
  const get=()=>call('identity_style_get',auth);
  const set=style=>call('identity_style_set',{...auth,style});
  assert.deepEqual(get(),{ok:true,entitled:false,style:null});
  assert.equal(call('identity_style_set',{...auth,style,cosmetics:{owner:true},tier:'legendary'}).error,'not_entitled');
  call.properties.set('NEXORA_OWNER_PROFILE_ID',registered.owner);
  call.properties.set('NEXORA_OWNER_GOOGLE_SUBJECT_HASH','8'.repeat(64));
  assert.equal(set(style).error,'not_entitled');
  call.properties.set('NEXORA_OWNER_GOOGLE_SUBJECT_HASH',subject);
  assert.equal(call('identity_style_set',{...auth,owner:randomUUID(),style}).error,'unauthorized');
  assert.equal(call('identity_style_set',{...auth,secret:'d'.repeat(64),style}).error,'unauthorized');
  assert.equal(call('identity_style_set',{...auth,google_token:'different.invalid.token',style}).error,'google_required');
  for(const invalid of [{},[],{...style,shader:'foo'},{...style,gradient:'url(https://bad.test)'},
    {...style,font:'<img src=x>'},{...style,glow:3},{...style,shimmer:'rapid'}])
    assert.equal(set(invalid).error,'invalid_style');
  assert.equal(call('identity_style_set',auth).error,'invalid_style');
  assert.deepEqual(set(style),{ok:true,entitled:true,style});
  assert.deepEqual(get(),{ok:true,entitled:true,style});
  assert.equal(call('public_static',{...auth,server:'Alpha'}).static_id,'1234');
  assert.ok(call('privacy_set',{...auth,options:{capital:true,lastSync:false}}).ok);
  assert.deepEqual(call('privacy_get',auth).options,{capital:true,lastSync:false});
  assert.deepEqual(get(),{ok:true,entitled:true,style});
  const players=()=>call('players',{...auth,period:'all'});
  let page=players();
  const publicAlice=page.players.find(player=>player.nickname==='Alice');
  assert.deepEqual(publicAlice.cosmetics,{owner:true,style});
  assert.equal(publicAlice.static_id,'1234');
  assert.ok(!JSON.stringify(page).includes(registered.owner));
  assert.ok(!JSON.stringify(page).includes(subject));
  call.properties.set('NEXORA_OWNER_PROFILE_ID',randomUUID());
  assert.deepEqual(get(),{ok:true,entitled:false,style:null});
  assert.equal(players().players[0].cosmetics,undefined);
  assert.equal(set({gradient:'mint',glow:'none',shimmer:'none',font:'default'}).error,'not_entitled');
  assert.deepEqual(set(null),{ok:true,entitled:false,style:null});
  call.properties.set('NEXORA_OWNER_PROFILE_ID',registered.owner);
  assert.deepEqual(get(),{ok:true,entitled:true,style:null});
  assert.equal(players().players[0].static_id,'1234');
});

test('supporter style requires current HMAC Worker entitlement, degrades on revocation and bridge outage',()=>{
  const tokenA='styleheader.stylepayloadAlice.stylesignature';
  const tokenB='styleheader.stylepayloadBob.stylesignature';
  const subjectA='1'.repeat(64),subjectB='2'.repeat(64);
  const options={googleSubjects:{[tokenA]:subjectA,[tokenB]:subjectB}};
  const call=fixture(options);
  call.properties.set('NEXORA_AI_GRANT_KEY','f'.repeat(64));
  const a=call('register',{...alice,google_token:tokenA});
  const b=call('register',{...bob,google_token:tokenB});
  assert.ok(a.ok&&b.ok);
  const authA={...alice,owner:a.owner,google_token:tokenA},authB={...bob,owner:b.owner,google_token:tokenB};
  const style={gradient:'ember',glow:'bright',shimmer:'none',font:'display'};
  const getAccounts=()=>call('players',{...authA,period:'all'});
  call.properties.set('NEXORA_SUPPORTER_BADGES','1');
  call.properties.set('NEXORA_SUPPORTER_BADGES_ENDPOINT','https://nexora-ai-qa.nexora-shikami.workers.dev/supporters/profile-badges');
  options.badgeReply=owners=>({badges:owners.includes(b.owner)?[{owner:b.owner,tier:'gold'}]:[]});
  assert.deepEqual(call('identity_style_get',authB),{ok:true,entitled:true,style:null});
  assert.deepEqual(call('identity_style_set',{...authB,style}),{ok:true,entitled:true,style});
  assert.equal(call('identity_style_set',{...authA,style,rank:'legendary'}).error,'not_entitled');
  let page=getAccounts();
  assert.deepEqual(page.players.find(player=>player.nickname==='Bob').cosmetics,{supporter:'gold',style});
  assert.equal(page.players.find(player=>player.nickname==='Alice').cosmetics,undefined);
  assert.ok(![a.owner,b.owner,subjectA,subjectB].some(value=>JSON.stringify(page).includes(value)));
  assert.ok(call('privacy_set',{...authB,options:{capital:true}}).ok);
  const ranked=call('rankings',{...authA,metric:'capital',period:'all'});
  assert.deepEqual(ranked.players[0].cosmetics,{supporter:'gold',style});
  options.badgeReply=()=>({badges:[]}); // actual full refund / unlink / moderation
  assert.deepEqual(call('identity_style_get',authB),{ok:true,entitled:false,style:null});
  assert.equal(call('identity_style_set',{...authB,style}).error,'not_entitled');
  assert.equal(getAccounts().players.find(player=>player.nickname==='Bob').cosmetics,undefined);
  options.badgeReply=()=>null; // unavailable
  assert.deepEqual(call('identity_style_get',authB),{ok:true,entitled:false,style:null});
  assert.equal(getAccounts().players.find(player=>player.nickname==='Bob').cosmetics,undefined);
  options.badgeReply=()=>({badges:[{owner:b.owner,tier:'owner'}]});
  assert.equal(call('identity_style_get',authB).entitled,false);
  options.badgeReply=()=>({badges:[{owner:b.owner,tier:'gold'},{owner:b.owner,tier:'gold'}]});
  assert.equal(call('identity_style_get',authB).entitled,false);
  options.badgeReply=()=>({badges:[{owner:randomUUID(),tier:'gold'}]});
  assert.equal(call('identity_style_get',authB).entitled,false);
  options.badgeReply=owners=>({badges:owners.includes(b.owner)?[{owner:b.owner,tier:'silver'}]:[]});
  assert.deepEqual(call('identity_style_get',authB),{ok:true,entitled:true,style});
  call.properties.set('NEXORA_SUPPORTER_BADGES_ENDPOINT','https://untrusted.test/supporters/profile-badges');
  assert.equal(call('identity_style_get',authB).entitled,false);
  assert.equal(getAccounts().players.find(player=>player.nickname==='Bob').cosmetics,undefined);
});

test('identity style verifies Google and support bridge outside lock and rechecks concurrent secret/bridge changes',()=>{
  const token='styleheader.stylepayloadCarol.stylesignature',fresh='styleheader.stylefreshCarol.stylesignature';
  const subject='4'.repeat(64);
  const options={googleSubjects:{[token]:subject,[fresh]:subject}};
  const call=fixture(options);
  call.properties.set('NEXORA_AI_GRANT_KEY','f'.repeat(64));
  const registered=call('register',{...alice,google_token:token});
  const auth={...alice,owner:registered.owner,google_token:fresh};
  let verifiedOutside=false;
  options.onGoogleVerify=locked=>{assert.equal(locked,false);verifiedOutside=true;};
  call.properties.set('NEXORA_SUPPORTER_BADGES','1');
  call.properties.set('NEXORA_SUPPORTER_BADGES_ENDPOINT','https://nexora-ai-qa.nexora-shikami.workers.dev/supporters/profile-badges');
  const style={gradient:'ice',glow:'soft',shimmer:'none',font:'noto'};
  assert.equal(call('identity_style_set',{...auth,style}).error,'invalid_style');
  const valid={...style,gradient:'ocean'};
  options.badgeReply=owners=>{
    assert.deepEqual(owners,[registered.owner]);
    call.properties.set('NEXORA_SUPPORTER_BADGES','0');
    return {badges:[{owner:registered.owner,tier:'gold'}]};
  };
  assert.equal(call('identity_style_set',{...auth,style:valid}).error,'not_entitled');
  assert.equal(verifiedOutside,true);
  call.properties.set('NEXORA_SUPPORTER_BADGES','1');
  options.badgeReply=()=>{
    assert.ok(call('rotate_key',{...auth,next_secret:'9'.repeat(64)}).ok);
    return {badges:[{owner:registered.owner,tier:'gold'}]};
  };
  assert.equal(call('identity_style_set',{...auth,style:valid}).error,'unauthorized');
  options.badgeReply=()=>({badges:[{owner:registered.owner,tier:'gold'}]});
  assert.deepEqual(call('identity_style_get',{...auth,secret:'9'.repeat(64)}),{ok:true,entitled:true,style:null});
});

test('unlinked legacy and hidden QA profiles cannot self-award styles or bypass owner validation',()=>{
  const token='styleheader.stylepayloadQA.stylesignature',subject='6'.repeat(64);
  const call=fixture({googleSubjects:{[token]:subject}});
  call.properties.set('NEXORA_AI_GRANT_KEY','f'.repeat(64));
  const legacy=call('register',alice);
  const qaInput={nickname:'NEXORA_QA_style',server:'Alpha',secret:'d'.repeat(64),google_token:token};
  const qa=call('register',qaInput);
  assert.ok(legacy.ok&&qa.ok);
  const style={gradient:'mint',glow:'none',shimmer:'none',font:'noto'};
  for(const auth of [{...alice,owner:legacy.owner},{...qaInput,owner:qa.owner}]){
    call.properties.set('NEXORA_OWNER_PROFILE_ID',auth.owner);
    call.properties.set('NEXORA_OWNER_GOOGLE_SUBJECT_HASH',subject);
    assert.deepEqual(call('identity_style_get',auth),{ok:true,entitled:false,style:null});
    assert.equal(call('identity_style_set',{...auth,style,ownerVerified:true,rank:'legendary'}).error,'not_entitled');
  }
});


test('Google profile discovery is authenticated, minimal, read-only and does not rotate keys',()=>{
  const known='lookupheader.lookuppayloadknown.lookupsig',unknown='lookupheader.lookuppayloadnew.lookupsig';
  const options={googleSubjects:{[known]:'1'.repeat(64),[unknown]:'2'.repeat(64)}};
  const call=fixture(options);call.properties.set('NEXORA_AI_GRANT_KEY','e'.repeat(64));
  const registered=call('register',{...alice,google_token:known,static_id:'321',static_confirmed:true});
  assert.ok(registered.ok);
  let held=[];options.onGoogleVerify=locked=>held.push(locked);
  // Verification may use the cache for a registered token, and the unknown
  // token requires a fresh verification with no application lock held.
  assert.deepEqual(call('google_profile_status',{google_token:unknown}),{ok:true,existing:false});
  assert.deepEqual(call('google_profile_status',{google_token:known}),{ok:true,existing:true});
  assert.equal(call('google_profile_status',{google_token:'invalid'}).error,'google_required');
  assert.ok(held.every(value=>value===false));
  assert.equal(call('authenticate',{...alice,google_token:known}).owner,registered.owner);
  assert.equal(call('authenticate',{...alice,google_token:known}).static_identity.static_id,'321');
});


test('turning off new static claims does not unlock a previously confirmed ID',()=>{
  const call=fixture();call('register',{...alice,static_id:'55',static_confirmed:true});
  call.properties.delete('NEXORA_STATIC_SCHEMA');
  assert.equal(call('authenticate',alice).static_identity.static_id,'55');
  assert.equal(call('public_static',{...alice,static_id:null}).error,'static_id_locked');
  assert.equal(call('public_static',{...alice,static_id:'56'}).error,'static_id_locked');
});


test('verified Google can recover a revoked backup key without changing owner, static claim or private records',()=>{
  const token='recoveryheader.recoverypayloadvalid.recoverysig',other='recoveryheader.recoverypayloadother.recoverysig';
  const call=fixture({googleSubjects:{[token]:'1'.repeat(64),[other]:'2'.repeat(64)}});
  call.properties.set('NEXORA_AI_GRANT_KEY','f'.repeat(64));
  const owner=call('register',{...alice,google_token:token,static_id:'9876',static_confirmed:true}).owner;
  const current='c'.repeat(64),recovered='d'.repeat(64);
  const previous={...alice,owner,google_token:token};
  const batch=randomUUID(),account=randomUUID();
  assert.ok(call('push',{...previous,batch,changes:[{entity:'accounts',id:account,base:0,deleted:false,data:{server:'Alpha',name:'QA synthetic',available:true}}]}).ok);
  assert.ok(call('rotate_key',{...previous,next_secret:current}).ok);
  assert.equal(call('authenticate',previous).error,'unauthorized'); // stale saved backup key
  assert.equal(call('google_recover',{nickname:'google-recovery',secret:recovered,google_token:other}).error,'google_profile_missing');
  assert.equal(call('google_recover',{nickname:'google-recovery',secret:recovered}).error,'google_required');
  assert.equal(call('authenticate',{...previous,secret:current}).owner,owner); // wrong Google never rotated it
  const identity=call('google_recover',{nickname:'google-recovery',secret:recovered,google_token:token});
  assert.ok(identity.ok);assert.equal(identity.owner,owner);assert.equal(identity.static_identity.static_id,'9876');
  assert.equal(call('authenticate',{...previous,secret:current}).error,'unauthorized');
  const pulled=call('pull',{...previous,secret:recovered,after:0});assert.ok(pulled.ok);
  assert.ok(JSON.stringify(pulled).includes(account));
});

// Synthetic owner configuration only; never use a real profile or Google token.
test('admin launch status is independent of cosmetics and requires current exact verified linked profile',()=>{
  const tokenA='adminheader.ownerpayload.adminsignature',tokenB='adminheader.otherpayload.adminsignature';
  const subjectA='1'.repeat(64),subjectB='2'.repeat(64);
  const options={googleSubjects:{[tokenA]:subjectA,[tokenB]:subjectB}};
  const call=fixture(options),denied={ok:true,authorized:false};
  call.properties.set('NEXORA_AI_GRANT_KEY','f'.repeat(64));
  const a=call('register',{...alice,google_token:tokenA}),b=call('register',{...bob,google_token:tokenB});
  const auth={...alice,owner:a.owner,google_token:tokenA};
  call.properties.set('NEXORA_OWNER_PROFILE_ID',a.owner);
  call.properties.set('NEXORA_OWNER_GOOGLE_SUBJECT_HASH',subjectA);
  assert.deepEqual(call('admin_panel_status',{...auth,cosmetics:{owner:true},admin:true}),denied);
  call.properties.set('NEXORA_ADMIN_PANEL_ENABLED','1');
  call.properties.set('NEXORA_ADMIN_PROFILE_ID',a.owner);
  call.properties.set('NEXORA_ADMIN_GOOGLE_SUBJECT_HASH',subjectB);
  assert.deepEqual(call('admin_panel_status',auth),denied);
  call.properties.set('NEXORA_ADMIN_GOOGLE_SUBJECT_HASH',subjectA);
  assert.deepEqual(call('admin_panel_status',{...bob,owner:b.owner,google_token:tokenB,ownerVerified:true}),denied);
  assert.deepEqual(call('admin_panel_status',{...auth,google_token:tokenB}),denied);
  assert.deepEqual(call('admin_panel_status',{...auth,secret:bob.secret}),denied);
  let fresh=0;
  options.onGoogleVerify=(locked,input)=>{assert.equal(locked,false);assert.equal(input.strict,true);fresh++;};
  assert.deepEqual(call('admin_panel_status',auth),{ok:true,authorized:true});
  assert.equal(fresh,1); // registration cached the token, admin bypassed cache.
  delete options.googleSubjects[tokenA];
  assert.deepEqual(call('admin_panel_status',auth),denied);
  assert.equal(fresh,2);
  options.googleSubjects[tokenA]=subjectA;
  options.oldGoogleVerifier=true;
  assert.deepEqual(call('admin_panel_status',auth),denied);
  options.oldGoogleVerifier=false;
  options.googleExpires=Math.floor(Date.now()/1000)-1;
  assert.deepEqual(call('admin_panel_status',auth),denied);
});

test('admin status and issuance recheck owner configuration, google key, profile secret and subject after verification',()=>{
  const token='adminheader.ownerpayload.adminsignature',subject='3'.repeat(64);
  const options={googleSubjects:{[token]:subject}};
  const call=fixture(options);
  call.properties.set('NEXORA_AI_GRANT_KEY','f'.repeat(64));
  const owner=call('register',{...alice,google_token:token}).owner;
  const auth={...alice,owner,google_token:token};
  call.properties.set('NEXORA_ADMIN_PANEL_ENABLED','1');
  call.properties.set('NEXORA_ADMIN_PROFILE_ID',owner);
  call.properties.set('NEXORA_ADMIN_GOOGLE_SUBJECT_HASH',subject);
  const users=call.context.SpreadsheetApp.openById('private-test-id').getSheetByName('Users');
  const denied={ok:true,authorized:false};
  const changes=[
    [()=>call.properties.set('NEXORA_ADMIN_PANEL_ENABLED','0'),()=>call.properties.set('NEXORA_ADMIN_PANEL_ENABLED','1')],
    [()=>call.properties.set('NEXORA_ADMIN_GOOGLE_SUBJECT_HASH','4'.repeat(64)),()=>call.properties.set('NEXORA_ADMIN_GOOGLE_SUBJECT_HASH',subject)],
    [()=>call.properties.set('NEXORA_AI_GRANT_KEY','5'.repeat(64)),()=>call.properties.set('NEXORA_AI_GRANT_KEY','f'.repeat(64))],
    [()=>users.getRange(2,5,1,1).setValue('sha256:'+createHash('sha256').update(bob.secret).digest('hex')),
     ()=>users.getRange(2,5,1,1).setValue('sha256:'+createHash('sha256').update(alice.secret).digest('hex'))],
    [()=>users.getRange(2,6,1,1).setValue('4'.repeat(64)),()=>users.getRange(2,6,1,1).setValue(subject)]
  ];
  for(const [change,restore] of changes){
    options.onGoogleVerify=locked=>{assert.equal(locked,false);change();};
    assert.deepEqual(call('admin_panel_status',auth),denied);
    restore();
  }
  options.onGoogleVerify=undefined;
  assert.deepEqual(call('admin_panel_status',auth),{ok:true,authorized:true});
  users.appendRow(users.getRange(2,1,1,8).getValues()[0]);
  assert.deepEqual(call('admin_panel_status',auth),denied); // duplicate DB identity is a failure
});

test('private console session is separately opted in, exact signed scope, bounded by Google expiry, and never leaks identities',async()=>{
  const token='adminheader.privateconsolepayload.adminsignature',subject='6'.repeat(64);
  const options={now:Date.now(),googleSubjects:{[token]:subject}};
  const call=fixture(options),key='e'.repeat(64),aiKey='f'.repeat(64);
  call.properties.set('NEXORA_AI_GRANT_KEY',aiKey);
  const owner=call('register',{...alice,google_token:token}).owner;
  const auth={...alice,owner,google_token:token};
  call.properties.set('NEXORA_ADMIN_PANEL_ENABLED','1');
  call.properties.set('NEXORA_ADMIN_PROFILE_ID',owner);
  call.properties.set('NEXORA_ADMIN_GOOGLE_SUBJECT_HASH',subject);
  assert.deepEqual(call('admin_panel_status',auth),{ok:true,authorized:true});
  assert.deepEqual(call('admin_panel_session',auth),{ok:false,error:'unauthorized'});
  call.properties.set('NEXORA_ADMIN_SESSION_ENABLED','1');
  for(const reused of [aiKey,alice.secret]){
    call.properties.set('NEXORA_ADMIN_SESSION_KEY',reused);
    assert.deepEqual(call('admin_panel_session',auth),{ok:false,error:'unauthorized'});
  }
  call.properties.set('NEXORA_ADMIN_SESSION_KEY',key);
  options.googleExpires=Math.floor(options.now/1000)+45;
  const session=call('admin_panel_session',{...auth,scope:'admin-all',admin:true});
  assert.equal(session.ok,true);
  assert.equal(session.scope,'supporters-read');
  const [domain,scope,iat,exp,id,mac]=session.token.split('.');
  assert.equal(domain,'nexora-admin-v1');assert.equal(scope,'supporters-read');
  assert.equal(+iat,Math.floor(options.now/1000));assert.equal(+exp,options.googleExpires);
  assert.equal(mac,createHmac('sha256',key).update([domain,scope,iat,exp,id,owner,subject].join('.')).digest('hex'));
  assert.equal(session.expires,+exp);
  const {verifyAdminSession}=await import('../worker/admin-sessions.mjs');
  assert.deepEqual(await verifyAdminSession(session.token,{
    NEXORA_ADMIN_PANEL_ENABLED:'1',NEXORA_ADMIN_SESSION_ENABLED:'1',NEXORA_ADMIN_PROFILE_ID:owner,
    NEXORA_ADMIN_GOOGLE_SUBJECT_HASH:subject,NEXORA_ADMIN_SESSION_KEY:key,NEXORA_AI_GRANT_KEY:aiKey
  },+iat),{id,scope:'supporters-read',issued:+iat,expires:+exp});
  for(const secret of [key,aiKey,alice.secret,owner,subject,token])assert.ok(!JSON.stringify(session).includes(secret));
  assert.deepEqual(call('admin_panel_status',auth),{ok:true,authorized:true});
  options.onGoogleVerify=()=>call.properties.set('NEXORA_ADMIN_SESSION_ENABLED','0');
  assert.deepEqual(call('admin_panel_session',auth),{ok:false,error:'unauthorized'});
});

test('unlinked and hidden QA profiles cannot authorize admin launch even with exact-looking admin allowlist',()=>{
  const token='adminheader.hiddenqaprofile.adminsignature',subject='9'.repeat(64);
  const call=fixture({googleSubjects:{[token]:subject}});
  call.properties.set('NEXORA_AI_GRANT_KEY','f'.repeat(64));
  const legacy=call('register',alice);
  const qaAuth={nickname:'NEXORA_QA_admin',server:'Alpha',secret:'c'.repeat(64),google_token:token};
  const qa=call('register',qaAuth);
  call.properties.set('NEXORA_ADMIN_PANEL_ENABLED','1');
  call.properties.set('NEXORA_ADMIN_GOOGLE_SUBJECT_HASH',subject);
  for(const auth of [{...alice,owner:legacy.owner,google_token:token},{...qaAuth,owner:qa.owner}]){
    call.properties.set('NEXORA_ADMIN_PROFILE_ID',auth.owner);
    assert.deepEqual(call('admin_panel_status',auth),{ok:true,authorized:false});
  }
});
