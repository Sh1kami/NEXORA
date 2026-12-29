"""Future stage4 only. Cannot run without a separately reviewed actual signer marker."""
import sys,os,json,stat,hashlib,subprocess,zipfile,re,types
from pathlib import Path
ROOT=Path(__file__).absolute().parents[1]
INACTIVE=False
PARENT_STAGE2='31226d70060134a44b7136134cebdb816374c078'
TREE_STAGE2='2308932b700698f9b7edfaaa6b8a7a35b1a6bf5a'
SIGN_MARKER='c3a84cfd18388a44024977caee948fe523becf2c85b41f6a4334cfef1d4f8bcc'
UNSIGNED='7b3b7d1dd2b5285d154dfdbfe92374e2387cc7f12d550a3bc86e0e1c02e013c0'
MARKER='packaging/rc5-approved-signed-rehearsal.json'
MARKER_SHA='1d88c3da7fbffc28bba3917e2532c4885b86a2d0840f95c28fc9b7b6c84d2f2f'
PIN_SHA='4928af1a6937c7fc634c88b11a1bc4043fffad35491eba1c132b5d2b5910e093'
PATHS={'.github/workflows/rc5-signed-rehearsal.yml',MARKER,'packaging/rc5-stage4-fetch.py','packaging/verify-rc5-signed-upgrade.mjs','packaging/rc5_signed_upgrade_rehearsal.py','packaging/rc5-signed-rehearsal-pins.json'}
SIGNED={'Nexora.exe','update.exe','update-recovery.exe','Nexora-Setup.exe','update-manifest.json','update-manifest.sig','SHA256SUMS.txt','SHA256SUMS.sig'}
def need(v,msg):
    if not v:raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def strict(b):
    def pairs(xs):
        d={}
        for k,v in xs:need(k not in d,'Duplicate JSON key');d[k]=v
        return d
    need(0<len(b)<=1000000,'JSON outside bound')
    return json.loads(b.decode('utf-8-sig'),object_pairs_hook=pairs)
def git(*a):return subprocess.check_output(['git','-C',str(ROOT),*a],timeout=30)
def ordinary(p,folder=False):
    st=p.lstat();need(not stat.S_ISLNK(st.st_mode) and not getattr(st,'st_file_attributes',0)&0x400 and (stat.S_ISDIR(st.st_mode) if folder else stat.S_ISREG(st.st_mode)),'Unsafe path')
def exact(head,path,blob=None):
    p=ROOT/path;ordinary(p)
    for q in p.parents:
        ordinary(q,True)
        if q==ROOT:break
    raw=git('show',head+':'+path);work=p.read_bytes()
    need(0<len(raw)<=65536 and (work==raw or (b'\r' not in raw and work==raw.replace(b'\n',b'\r\n'))),'Controller source changed')
    if blob:need(hashlib.sha1(b'blob '+str(len(raw)).encode()+b'\0'+raw).hexdigest()==blob,'Pinned helper differs')
    return raw
def module(head,path,blob):
    raw=exact(head,path,blob);m=types.ModuleType('trusted_'+Path(path).stem);m.__file__=str(ROOT/path);sys.modules[m.__name__]=m;exec(compile(raw,m.__file__,'exec'),m.__dict__);return m
def validate_marker(raw,pin):
    need(sha(raw)==MARKER_SHA and sha(pin)==PIN_SHA,'Exact reviewed active marker and pin required')
    m,p=strict(raw),strict(pin)
    need(m['approved'] is True and m['reset_native_qa'] is True and p['reset_native_qa'] is True and all(m[k] is False for k in ('publish_authorized','production_release_authorized','sign_approved','oauth_build_approved')) and all(m.get(k)==v for k,v in p['actual_signer'].items()),'Exact actual signer marker scope differs')
    return m,p
def validate_controller(head,signer,parents,signerparents,signertree,stage2tree,delta):
    need(re.fullmatch('[a-f0-9]{40}',head) and signer=='ff6ead77db493d4a3f094a080fb8a76080a833f4' and parents==[head,signer] and signerparents==[signer,PARENT_STAGE2] and signertree=='39ed5e80866d8ce26d353655709e83685ec427f4' and stage2tree==TREE_STAGE2 and sorted(delta)==sorted('A\t'+p for p in PATHS),'Only reviewed additive rehearsal controller permitted')
def validate_main_ref(ref,head):
    need(ref.get('ref')=='refs/heads/main' and ref.get('object',{}).get('type')=='commit' and ref['object'].get('sha')==head,'Current main moved before rehearsal fetch')
def validate_prior(ver,pin,tag,release):
    need(tag.get('ref')=='refs/tags/v'+ver and tag.get('object',{}).get('type')==pin['ref_type'] and tag['object'].get('sha')==pin['ref_sha']==pin['source_sha'],'Published prior ref differs')
    need(release.get('id')==pin['release_id'] and release.get('tag_name')=='v'+ver and release.get('draft') is False and release.get('prerelease') is True,'Published prior identity differs')
    expected={**pin['assets'],'Nexora-Setup.exe':pin['installer']};assets=release.get('assets')
    need(type(assets) is list and len(assets)==len(expected)==8 and {a.get('name') for a in assets}==set(expected),'Prior release assets differ')
    for a in assets:
        name=a['name'];ident,size,digest=expected[name]
        need(type(a.get('id')) is int and a['id']==ident and type(a.get('size')) is int and a['size']==size and a.get('digest')=='sha256:'+digest and a.get('browser_download_url')=='https://github.com/Sh1kami/NEXORA/releases/download/v'+ver+'/'+name,'Prior asset metadata differs')
def public_asset(url,path,size,digest):
    # Raw public release download, no GH token propagated to curl.
    need(re.fullmatch(r'https://github.com/Sh1kami/NEXORA/releases/download/v(?:0\.6\.0-rc\.14|1\.0\.0-rc\.[1234])/[A-Za-z0-9_.-]+',url) and type(size) is int and 0<size<=120000000 and re.fullmatch('[a-f0-9]{64}',digest),'Unreviewed prior asset')
    env={k:v for k,v in os.environ.items() if k.upper() not in ('GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','QA_ARTIFACT_TOKEN','NEXORA_UPDATE_SIGNING_KEY','NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET')}
    with path.open('xb') as out:
        with subprocess.Popen(['curl.exe','--disable','--fail','--silent','--show-error','--location','--proto','=https','--proto-redir','=https','--max-redirs','4','--max-time','180',url],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,env=env) as proc:
            count=0;h=hashlib.sha256()
            try:
                for chunk in iter(lambda:proc.stdout.read(1048576),b''):
                    count+=len(chunk);need(count<=size,'Oversized public prior asset');h.update(chunk);out.write(chunk)
                need(proc.wait(timeout=15)==0 and count==size and h.hexdigest()==digest,'Exact prior public bytes differ')
            finally:
                if proc.poll() is None:proc.kill();proc.wait()
def fetch_priors(api,folder,pins):
    root=folder/'priors';root.mkdir()
    for ver,pin in pins['priors'].items():
        prior=root/ver;prior.mkdir();assets=prior/'assets';assets.mkdir()
        tag=api('repos/Sh1kami/NEXORA/git/ref/tags/v'+ver);release=api('repos/Sh1kami/NEXORA/releases/tags/v'+ver)
        validate_prior(ver,pin,tag,release)
        (prior/'tag.json').write_text(json.dumps(tag,ensure_ascii=False)+'\n',encoding='utf-8')
        (prior/'release.json').write_text(json.dumps(release,ensure_ascii=False)+'\n',encoding='utf-8')
        for name,(_,size,digest) in pin['assets'].items():
            public_asset('https://github.com/Sh1kami/NEXORA/releases/download/v'+ver+'/'+name,assets/name,size,digest)
def main():
    need(not INACTIVE,'Inactive review-only proposal')
    expected={'GITHUB_REPOSITORY':'Sh1kami/NEXORA','GITHUB_REPOSITORY_ID':'1493284579','GITHUB_REF':'refs/heads/main','GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_ACTIONS':'true','RUNNER_ENVIRONMENT':'github-hosted','GITHUB_RUN_ATTEMPT':'1','GITHUB_WORKFLOW_REF':'Sh1kami/NEXORA/.github/workflows/rc5-signed-rehearsal.yml@refs/heads/main'}
    need(os.name=='nt' and __debug__ and sys.dont_write_bytecode and all(os.environ.get(k)==v for k,v in expected.items()),'Hosted rehearsal fetch only')
    need(bool(os.environ.get('GH_TOKEN')) and os.environ.get('GH_HOST')=='github.com' and not any(os.environ.get(k) for k in ('NEXORA_UPDATE_SIGNING_KEY','NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','GITHUB_TOKEN','QA_ARTIFACT_TOKEN')),'Unexpected credential')
    head=os.environ.get('GITHUB_SHA','');need(re.fullmatch('[a-f0-9]{40}',head) and head==os.environ.get('RC5_APPROVED_CONTROLLER_SHA')==os.environ.get('GITHUB_WORKFLOW_SHA')==git('rev-parse','HEAD').decode().strip(),'Approved controller differs')
    raw=exact(head,MARKER);need(sha(raw)==os.environ.get('RC5_APPROVED_MARKER_SHA256'),'Approved marker digest differs')
    m,pins=validate_marker(raw,exact(head,'packaging/rc5-signed-rehearsal-pins.json'))
    need(m['schema']==1 and m['phase']=='signed-updater-rehearsal' and m['approved'] is True and all(m[k] is False for k in ('publish_authorized','production_release_authorized','sign_approved','oauth_build_approved')),'Rehearsal only')
    for k in ('sign_run','sign_job_id','sign_workflow_id','sign_artifact_id','sign_artifact_size'):need(type(m[k]) is int and m[k]>0,'Actual reviewed signer IDs required')
    need(m['sign_attempt']==1 and m['sign_artifact_size']<=300000000 and all(type(m[k]) is str and re.fullmatch('[a-f0-9]{64}',m[k]) for k in ('sign_artifact_sha256','signed_proof_sha256')),'Exact future sign pins required')
    signer=m['signer_controller_sha'];need(re.fullmatch('[a-f0-9]{40}',signer) and signer!=PARENT_STAGE2 and git('rev-list','--parents','-n','1','HEAD').decode().split()==[head,signer] and git('rev-list','--parents','-n','1',signer).decode().split()==[signer,PARENT_STAGE2],'Controller ancestry differs')
    need(git('rev-parse',signer+'^{tree}').decode().strip()==m['signer_controller_tree'] and git('rev-parse',PARENT_STAGE2+'^{tree}').decode().strip()==TREE_STAGE2,'Exact signer parent tree differs')
    validate_controller(head,signer,git('rev-list','--parents','-n','1','HEAD').decode().split(),git('rev-list','--parents','-n','1',signer).decode().split(),git('rev-parse',signer+'^{tree}').decode().strip(),git('rev-parse',PARENT_STAGE2+'^{tree}').decode().strip(),git('diff','--name-status',signer,head).decode().splitlines())
    need(not git('status','--porcelain','--untracked-files=all').strip(),'Controller not clean')
    need(sha(git('show',signer+':packaging/rc5-stage3-sign-review.json'))==SIGN_MARKER,'Prior sign approval differs')
    unsigned=exact(head,'packaging/rc5-stage3-unsigned-proof-pin.json');need(sha(unsigned)==UNSIGNED==m['unsigned_proof_sha256'],'Exact stage2 unsigned proof differs')
    prior_unsigned=strict(unsigned);need(type(prior_unsigned) is dict and prior_unsigned['reset_native_qa'] is True and prior_unsigned['native_qa'] is True and prior_unsigned['native_proof_sha256']==pins['stage2_native_proof_sha256'],'RC5 reset/native proof required')
    a=module(head,'packaging/rc2_actions_artifact.py','b1eca145f3c256b99501fc02f5797f8df8403312')
    d=module(head,'packaging/rc3_fetch_build_inputs.py','30bdf4d581d561ea47ae0f4dd16f9cbd039957d9')
    api=a.api;base='repos/Sh1kami/NEXORA/actions';rid=m['sign_run'];aid=m['sign_artifact_id']
    validate_main_ref(api('repos/Sh1kami/NEXORA/git/ref/heads/main'),head)
    run=api(f'{base}/runs/{rid}');listing=api(f'{base}/runs/{rid}/attempts/1/jobs?per_page=100');art=api(f'{base}/artifacts/{aid}')
    for k,v in {'id':rid,'run_attempt':1,'head_sha':signer,'head_branch':'main','workflow_id':m['sign_workflow_id'],'event':'workflow_dispatch','path':'.github/workflows/rc5-signed-candidate.yml','status':'completed','conclusion':'success'}.items():need(type(run.get(k)) is type(v) and run[k]==v,'Signer run differs')
    for k in ('repository','head_repository'):need(run[k]['id']==1493284579 and run[k]['full_name']=='Sh1kami/NEXORA','Signer repo differs')
    jobs=listing['jobs'];need(type(listing['total_count']) is int and listing['total_count']==len(jobs)==1,'Unexpected signer jobs')
    j=jobs[0]
    for k,v in {'id':m['sign_job_id'],'run_id':rid,'run_attempt':1,'head_sha':signer,'head_branch':'main','status':'completed','conclusion':'success','name':'sign'}.items():need(type(j.get(k)) is type(v) and j[k]==v,'Signer job differs')
    steps=j['steps'];need([{'number':s['number'],'name':s['name']} for s in steps]==m['sign_steps'] and all(s['status']=='completed' and s['conclusion']=='success' for s in steps),'Signer step inventory differs')
    for k,v in {'id':aid,'name':'nexora-rc5-signed-candidate-not-a-release','size_in_bytes':m['sign_artifact_size'],'digest':'sha256:'+m['sign_artifact_sha256'],'expired':False}.items():need(type(art.get(k)) is type(v) and art[k]==v,'Signer artifact differs')
    for k,v in {'id':rid,'head_sha':signer,'head_branch':'main','repository_id':1493284579,'head_repository_id':1493284579}.items():need(type(art['workflow_run'].get(k)) is type(v) and art['workflow_run'][k]==v,'Signer artifact origin differs')
    runner=Path(os.environ['RUNNER_TEMP']);ordinary(runner,True);need(runner.resolve(strict=True)==runner,'Unsafe runner temp')
    folder=runner/'nexora-rc5-stage4';need(not folder.exists() and not folder.is_symlink(),'Fresh rehearsal folder required');folder.mkdir()
    archive=folder/'signed-artifact.zip';d.download_archive(archive,aid,m['sign_artifact_sha256'],m['sign_artifact_size'])
    expected_paths={'signed/'+x for x in SIGNED}|{'signed-proof.json'}
    with zipfile.ZipFile(archive) as z:
        ii=z.infolist();need(len(ii)==len(expected_paths)==9 and {i.filename for i in ii}==expected_paths,'Unexpected signed ZIP')
        for i in ii:need(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.flag_bits&1 and 0<i.file_size<= (250000000 if i.filename=='signed/Nexora-Setup.exe' else 120000000),'Unsafe signed member')
        proof=z.read('signed-proof.json');need(sha(proof)==m['signed_proof_sha256'],'Exact approved signer proof differs')
        p=strict(proof);need(type(p) is dict and set(p)=={"schema","version","source_sha","source_tree","build_run","test_run","test_attempt","test_controller_sha","test_controller_tree","test_artifact_id","test_artifact_sha256","native_proof_sha256","vexora_source_run","source_check","source_sidecar_proof_sha256","unsigned_proof_sha256","controller_sha","sign_run","sign_attempt","candidate","reset_native_qa","published","production_deployed","real_google","physical_game","hardware_blur"} and p['version']=='1.0.0-rc.5' and p['reset_native_qa'] is True and p['source_sha']==pins['candidate_source_sha'] and p['source_tree']==pins['candidate_source_tree'] and p['native_proof_sha256']==pins['stage2_native_proof_sha256'] and all(p[k] is False for k in ('published','production_deployed','real_google','physical_game','hardware_blur')) and p['candidate']==pins['signed_candidate'] and set(p['candidate'])==SIGNED and p['test_run']==m['test_run'] and p['sign_run']==rid and p['sign_attempt']==1 and p['controller_sha']==signer and p['unsigned_proof_sha256']==UNSIGNED and p['published'] is False and p['production_deployed'] is False,'Signer proof scope differs')
        (folder/'signed').mkdir()
        for name in SIGNED:
            target=folder/'signed'/name
            with z.open('signed/'+name) as f,target.open('xb') as out:
                h=hashlib.sha256()
                for chunk in iter(lambda:f.read(1048576),b''):h.update(chunk);out.write(chunk)
                need(h.hexdigest()==p['candidate'][name],'Signed extraction hash differs')
        (folder/'signed-proof.json').write_bytes(proof)
    with archive.open('rb') as f:need(archive.stat().st_size==m['sign_artifact_size'] and hashlib.file_digest(f,'sha256').hexdigest()==m['sign_artifact_sha256'],'Exact signed archive changed during extraction')
    (folder/'unsigned-proof.json').write_bytes(unsigned)
    (folder/'signed-artifact-metadata.json').write_text(json.dumps({'run':run,'jobs':jobs,'artifact':art},ensure_ascii=False)+'\n',encoding='utf-8')
    fetch_priors(api,folder,pins)
    print('Exact archived signer and public prior inputs materialized; no key or candidate execution.')
if __name__=='__main__':main()

