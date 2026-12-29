"""Inactive stage5 source: authenticate exact signed+rehearsal artifacts only."""
import hashlib,json,os,re,stat,subprocess,sys,types,zipfile
from pathlib import Path
ROOT=Path(__file__).absolute().parents[1]
REPO='Sh1kami/NEXORA';REPO_ID=1493284579
PARENT='28f2cd9f49d1d63ce8d3f04994fe4ee284639030';TREE='6f54f4f8bc51e823cc52962ed9d0dc2fb11e4653'
WORKFLOW='.github/workflows/rc5-preview-publication.yml'
MARKER='packaging/rc5-preview-publication-review.json';PIN='packaging/rc5-preview-publication-pins.json'
MARKER_SHA='c5707b12ee22a306e73caa6adfd3ea92a4a4e2322eddc198e9e1e6137fa680d2'
PIN_SHA='8ee918757202b796be36577c21589b536a50a437ece619823720d09b2c3369ff'
PATHS={WORKFLOW,MARKER,PIN,'packaging/rc5-stage5-fetch.py','packaging/rc5-preview-publish.mjs'}
def need(v,msg):
    if not v:raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def strict(b):
    def pairs(xs):
        d={}
        for k,v in xs:need(k not in d,'Duplicate JSON key');d[k]=v
        return d
    need(0<len(b)<=1000000,'JSON bound')
    return json.loads(b.decode('utf-8-sig'),object_pairs_hook=pairs,parse_constant=lambda v:(_ for _ in ()).throw(ValueError('Nonfinite')))
def equal(a,b):return json.dumps(a,sort_keys=True,separators=(',',':'),allow_nan=False)==json.dumps(b,sort_keys=True,separators=(',',':'),allow_nan=False)
def git(root,*a):return subprocess.check_output(['git','-C',str(root),*a],timeout=30)
def ordinary(p,folder=False):
    st=p.lstat();need(not stat.S_ISLNK(st.st_mode) and not getattr(st,'st_file_attributes',0)&0x400 and (stat.S_ISDIR(st.st_mode) if folder else stat.S_ISREG(st.st_mode)),'Unsafe path')
def canonical(root,head,path,blob=None):
    target=root/path;ordinary(target)
    for p in target.parents:
        ordinary(p,True)
        if p==root:break
    need(target.resolve(strict=True).is_relative_to(root),'Escaped controller path')
    raw=git(root,'show',head+':'+path);work=target.read_bytes()
    need(0<len(raw)<=65536 and (work==raw or (b'\r' not in raw and work==raw.replace(b'\n',b'\r\n'))),'Canonical controller differs')
    if blob:need(hashlib.sha1(b'blob '+str(len(raw)).encode()+b'\0'+raw).hexdigest()==blob,'Trusted helper changed')
    return raw
def module(root,head,path,blob):
    raw=canonical(root,head,path,blob);m=types.ModuleType('trusted_'+Path(path).stem);m.__file__=str(root/path);sys.modules[m.__name__]=m;exec(compile(raw,m.__file__,'exec'),m.__dict__);return m
def validate_marker(raw,pin):
    need(sha(raw)==MARKER_SHA and sha(pin)==PIN_SHA,'Exact approved marker/pin required')
    m,p=strict(raw),strict(pin)
    expected={'schema':1,'purpose':'RC5_EXACT_PREVIEW_PUBLICATION_ONLY','candidate_version':p['candidate_version'],'candidate_source':p['candidate_source_sha'],'candidate_tree':p['candidate_source_tree'],'candidate_tag':p['candidate_tag'],'stage4':p['stage4'],'stage3':p['stage3'],'stage2':p['stage2'],'signed_candidate':p['signed_candidate'],'pins_sha256':PIN_SHA,'environment':'rc3-publication','publish_approved':True,'stable_release_authorized':False,'production_release_authorized':False,'sign_approved':False,'oauth_build_approved':False,'rehearsal_approved':False,'native_test_approved':False}
    need(equal(m,expected),'Publication scope differs')
    return p
def validate_controller(head,parents,tree,delta):
    need(re.fullmatch('[a-f0-9]{40}',head) and head!=PARENT and parents==[head,PARENT] and tree==TREE and sorted(delta)==sorted('A\t'+p for p in PATHS),'Only exact additive preview controller above approved stage4 permitted')
def validate_main_ref(ref,head):
    need(ref.get('ref')=='refs/heads/main' and ref.get('object',{}).get('type')=='commit' and ref['object'].get('sha')==head,'Current main moved')
def context(root):
    expected={'GITHUB_REPOSITORY':REPO,'GITHUB_REPOSITORY_ID':str(REPO_ID),'GITHUB_REF':'refs/heads/main','GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_ACTIONS':'true','RUNNER_ENVIRONMENT':'github-hosted','GITHUB_RUN_ATTEMPT':'1','GITHUB_WORKFLOW_REF':REPO+'/'+WORKFLOW+'@refs/heads/main','PYTHONDONTWRITEBYTECODE':'1'}
    need(os.name=='nt' and __debug__ and sys.dont_write_bytecode and all(os.environ.get(k)==v for k,v in expected.items()) and os.environ.get('GITHUB_JOB') in ('preflight','publish'),'Exact hosted publication controller only')
    need(bool(os.environ.get('GH_TOKEN')) and os.environ.get('GH_HOST')=='github.com' and not any(os.environ.get(k) for k in ('NEXORA_UPDATE_SIGNING_KEY','NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','GITHUB_TOKEN','QA_ARTIFACT_TOKEN')),'Unexpected credential')
    ordinary(root,True);need(root.resolve(strict=True)==root,'Aliased controller root')
    head=os.environ.get('GITHUB_SHA','');need(head==os.environ.get('GITHUB_WORKFLOW_SHA')==os.environ.get('RC5_APPROVED_CONTROLLER_SHA')==git(root,'rev-parse','HEAD').decode().strip(),'Exact approved controller differs')
    validate_controller(head,git(root,'rev-list','--parents','-n','1','HEAD').decode().split(),git(root,'rev-parse',PARENT+'^{tree}').decode().strip(),git(root,'diff','--name-status',PARENT,head).decode().splitlines())
    need(not git(root,'status','--porcelain','--untracked-files=all').strip(),'Controller not clean')
    marker=canonical(root,head,MARKER);need(sha(marker)==os.environ.get('RC5_APPROVED_MARKER_SHA256'),'Approved marker digest differs')
    pins=validate_marker(marker,canonical(root,head,PIN))
    need(sha(git(root,'show',PARENT+':packaging/rc5-approved-signed-rehearsal.json'))==pins['stage4']['marker_sha256'] and sha(git(root,'show',PARENT+':packaging/rc5-signed-rehearsal-pins.json'))==pins['stage4']['pin_sha256'],'Approved prior rehearsal controller marker/pin changed')
    for path in PATHS:canonical(root,head,path)
    return head,pins
def stage_pin(pins,phase):
    if phase==3:
        p=pins['stage3'];return {'run':p['sign_run'],'job':p['sign_job_id'],'workflow':p['sign_workflow_id'],'controller':p['signer_controller_sha'],'artifact':p['sign_artifact_id'],'name':p['sign_artifact_name'],'size':p['sign_artifact_size'],'sha256':p['sign_artifact_sha256'],'steps':p['sign_steps'],'path':'.github/workflows/rc5-signed-candidate.yml','job_name':'sign'}
    p=pins['stage4'];return {'run':p['run'],'job':p['job'],'workflow':p['workflow'],'controller':p['controller'],'artifact':p['artifact'],'name':p['artifact_name'],'size':p['size'],'sha256':p['sha256'],'steps':p['steps'],'path':'.github/workflows/rc5-signed-rehearsal.yml','job_name':'rehearse'}
def validate_meta(run,listing,art,p):
    def fields(obj,expected):
        need(all(type(obj.get(k)) is type(v) and obj[k]==v for k,v in expected.items()),'Exact stage3/4 metadata differs')
    fields(run,{'id':p['run'],'run_attempt':1,'head_sha':p['controller'],'head_branch':'main','workflow_id':p['workflow'],'event':'workflow_dispatch','path':p['path'],'status':'completed','conclusion':'success'})
    for k in ('repository','head_repository'):fields(run[k],{'id':REPO_ID,'full_name':REPO})
    need(type(listing.get('total_count')) is int and listing['total_count']==1 and type(listing.get('jobs')) is list and len(listing['jobs'])==1,'Incomplete job inventory')
    j=listing['jobs'][0];fields(j,{'id':p['job'],'run_id':p['run'],'run_attempt':1,'head_sha':p['controller'],'head_branch':'main','name':p['job_name'],'status':'completed','conclusion':'success'})
    need([{'number':s['number'],'name':s['name']} for s in j['steps']]==p['steps'] and all(type(s['number']) is int and s['status']=='completed' and s['conclusion']=='success' for s in j['steps']),'Exact ordered successful step proof differs')
    fields(art,{'id':p['artifact'],'name':p['name'],'size_in_bytes':p['size'],'digest':'sha256:'+p['sha256'],'expired':False})
    fields(art['workflow_run'],{'id':p['run'],'head_sha':p['controller'],'head_branch':'main','repository_id':REPO_ID,'head_repository_id':REPO_ID})
def check_archive(path,pins,phase):
    p=stage_pin(pins,phase);ordinary(path);need(path.stat().st_size==p['size'] and digest(path)==p['sha256'],'Exact ZIP differs')
    if phase==3:
        expected={f'signed/{n}':(pins['signed_asset_sizes'][n],h) for n,h in pins['signed_candidate'].items()}
        expected['signed-proof.json']=(None,pins['stage3']['signed_proof_sha256'])
    else:expected={'rc5-signed-upgrade-rehearsal.json':(pins['stage4']['proof_size'],pins['stage4']['proof_sha256'])}
    with zipfile.ZipFile(path) as z:
        ii=z.infolist();need(len(ii)==len(expected) and {i.filename for i in ii}==set(expected),'Missing/duplicate/extra archive member')
        for i in ii:
            size,h=expected[i.filename]
            need(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.flag_bits&1 and 0<i.file_size<=(250000000 if i.filename.endswith('.exe') else 1000000) and (size is None or size==i.file_size),'Unsafe archive member')
            with z.open(i) as f:need(hashlib.file_digest(f,'sha256').hexdigest()==h,'Frozen archive member differs')
        name='signed-proof.json' if phase==3 else 'rc5-signed-upgrade-rehearsal.json';raw=z.read(name)
        need(strict(raw).get('reset_native_qa') is True and equal(strict(raw),pins['signed_proof'] if phase==3 else pins['rehearsal_proof']),'Exact report object differs')
    need(digest(path)==p['sha256'],'Archive changed')
INACTIVE=False
def main():
    need(not INACTIVE,'Inactive publication proposal')
    head,pins=context(ROOT)
    a=module(ROOT,head,'packaging/rc2_actions_artifact.py','b1eca145f3c256b99501fc02f5797f8df8403312')
    d=module(ROOT,head,'packaging/rc3_fetch_build_inputs.py','30bdf4d581d561ea47ae0f4dd16f9cbd039957d9')
    api=a.api;base='repos/'+REPO+'/actions'
    validate_main_ref(api('repos/'+REPO+'/git/ref/heads/main'),head)
    source=api('repos/'+REPO+'/git/commits/'+pins['candidate_source_sha']);need(source['sha']==pins['candidate_source_sha'] and source['tree']['sha']==pins['candidate_source_tree'],'Exact public-safe source commit differs')
    runner=Path(os.environ['RUNNER_TEMP']);ordinary(runner,True);need(runner.resolve(strict=True)==runner,'Unsafe runner temp')
    folder=runner/'nexora-rc5-stage5';need(not folder.exists() and not folder.is_symlink(),'Fresh stage5 folder required');folder.mkdir()
    for phase in (3,4):
        p=stage_pin(pins,phase);rid=p['run'];aid=p['artifact']
        validate_meta(api(f'{base}/runs/{rid}'),api(f'{base}/runs/{rid}/attempts/1/jobs?per_page=100'),api(f'{base}/artifacts/{aid}'),p)
        archive=folder/f'stage{phase}.zip';d.download_archive(archive,aid,p['sha256'],p['size']);check_archive(archive,pins,phase)
        with zipfile.ZipFile(archive) as z:
            if phase==3:
                dest=folder/'signed';dest.mkdir()
                for n,h in pins['signed_candidate'].items():
                    target=dest/n
                    with z.open('signed/'+n) as f,target.open('xb') as o:
                        for chunk in iter(lambda:f.read(1048576),b''):o.write(chunk)
                    need(target.stat().st_size==pins['signed_asset_sizes'][n] and digest(target)==h,'Extracted asset differs')
                (folder/'signed-proof.json').write_bytes(z.read('signed-proof.json'))
            else:(folder/'rc5-signed-upgrade-rehearsal.json').write_bytes(z.read('rc5-signed-upgrade-rehearsal.json'))
        need(digest(archive)==p['sha256'],'Raw archive changed during materialization')
    print('Exact signed artifact and actual legacy rehearsal report verified. No publication or key access.')
if __name__=='__main__':main()

