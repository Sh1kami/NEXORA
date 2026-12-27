"""Inactive stage-2 proposal: authenticate exact stage-1 build and prior RC2
archives on the controller only. No candidate checkout/code, binaries, OAuth,
signing, publication, or deployment. Token is restricted to this fetch step.
"""
from __future__ import annotations
import hashlib, os, re, stat, subprocess, sys, tempfile, types, zipfile
from pathlib import Path
ROOT=Path(__file__).absolute().parents[1]
REPO='Sh1kami/NEXORA'
REPO_ID=1493284579
STAGE1='b1708850fc5232a81ae179d0afea141586142d35'
STAGE1_TREE='2a1a8715d083c5fdb4e6049bb9f58fd83e2660f3'
WORKFLOW='.github/workflows/rc4-protected-native-test.yml'
BUILD_RUN=52033211291
BUILD_JOB=160884383450
BUILD_ART=17945277633
BUILD_SIZE=292864226
BUILD_SHA='40ae6960610e85d266c012431598758ae95c9b15967c384b2eaf0696187a73c7'
PRIOR_CONTROLLER='859ac3930ed49381b14eed7da3ba3f368864db77'
PRIOR_RUN=51963183034
PRIOR_JOB=160660897163
PRIOR_ART=17917916635
PRIOR_SIZE=213474024
PRIOR_SHA='7cc426686a9b79cdb6ddeb524384fa408b7196f3a6793c37be5c72424dd3bc2e'
QA_PATH='packaging/rc4-native-overlays/rc4_main_qa_binding.py'
MARKER='packaging/rc4-protected-native-test-review.json'
OLD_MARKER='packaging/rc4-protected-build-review.json'
OLD_MARKER_SHA='9312b7c5696211d57c8a276ee03536748618a30904aed63d5f0f9b6b45cb1177'
BUILD_STEPS=((1, 'Set up job'), (2, 'Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'), (3, 'Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020'), (4, 'Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065'), (5, 'Authenticate exact RC4 source check and original source-built sidecar'), (6, 'Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'), (7, 'Verify exact source checkout and reviewed toolchain'), (8, 'Install locked reviewed dependencies without OAuth'), (9, 'Build OAuth-configured exact RC4 unsigned package'), (10, 'Freeze exact provisional unsigned build bytes (not native QA)'), (11, 'Reverify exact frozen package and receipt before private upload'), (12, 'Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02'), (21, 'Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'), (22, 'Post Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065'), (23, 'Post Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020'), (24, 'Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'), (25, 'Complete job'))
PRIOR_STEPS=((1, 'Set up job'), (2, 'Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'), (3, 'Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065'), (4, 'Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020'), (5, 'Authenticate independently approved successful exact QA artifact'), (6, 'Reverify exact frozen unsigned bytes without credentials'), (7, 'Sign detached metadata only for exact approved bytes'), (8, 'Verify frozen signed bytes and signatures without signing key'), (9, 'Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02'), (16, 'Post Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020'), (17, 'Post Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065'), (18, 'Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'), (19, 'Complete job'))
PRIOR_RELEASE={'id': 498561221, 'tag': 'v1.0.0-rc.3', 'target_commitish': '7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf', 'prerelease': True, 'draft': False, 'assets': {'Nexora.exe': {'id': 947165715, 'bytes': 80753152, 'sha256': '10aaecf1b034d9a92e003a4d558088aae95baf0e3c73c9481569a743b6c0687e'}, 'Nexora-Setup.exe': {'id': 947166247, 'bytes': 134321215, 'sha256': '8b1d510864853c9c1cd84e066a73a3b0125a2101910ef4739de915649cf67962'}, 'update.exe': {'id': 947166011, 'bytes': 15457280, 'sha256': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f'}, 'update-recovery.exe': {'id': 947166118, 'bytes': 15457280, 'sha256': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f'}, 'update-manifest.json': {'id': 947166662, 'bytes': 605, 'sha256': 'f14c0ce4182247710feddcd8a402f025d1e0a2f464ac622f8d01860c15dffbc8'}, 'update-manifest.sig': {'id': 947166708, 'bytes': 89, 'sha256': '7092d3c33e2ae197d7a15ebf46bbc387c82aa9f7e4901e5592f523648340c087'}, 'SHA256SUMS.txt': {'id': 947166758, 'bytes': 496, 'sha256': '7f7c6cf7fb651d9419abb9a6c0e12990d982336e42fcac5aa7cf911fa31fc0fc'}, 'SHA256SUMS.sig': {'id': 947166797, 'bytes': 89, 'sha256': 'ef352851b05a1f7f65d5cfb16d73f1524e6227ddd5c9ffa0da166c7c0a0a4910'}}}
def need(v,m):
    if not v:raise ValueError(m)
def sha(v):return hashlib.sha256(v).hexdigest()
def blob(v):return hashlib.sha1(b'blob '+str(len(v)).encode('ascii')+b'\0'+v).hexdigest()
def hx(v,n):return isinstance(v,str) and re.fullmatch(f'[0-9a-f]{{{n}}}',v)
def git(root,*args):return subprocess.check_output(['git','-C',str(root),*args],timeout=30)
def ordinary(path,folder=False):
    t=path.lstat()
    need(not stat.S_ISLNK(t.st_mode) and not getattr(t,'st_file_attributes',0)&0x400 and
        (stat.S_ISDIR(t.st_mode) if folder else stat.S_ISREG(t.st_mode)),'Unsafe native input path')
def committed(root,head,path,expected_blob=None):
    ordinary(root,True);ordinary(root/path)
    target=root/path
    for parent in target.parent.parents:
        if parent==root: break
        need(parent.is_relative_to(root),'Committed path escaped root')
        ordinary(parent,True)
    ordinary(target.parent,True)
    need(target.resolve(strict=True).is_relative_to(root.resolve(strict=True)) and target.stat().st_size<=131072,'Unexpected committed input path')
    raw=git(root,'cat-file','blob',f'{head}:{path}')
    work=target.read_bytes()
    need(0<len(raw)<=65536 and (work==raw or (b'\r' not in raw and work==raw.replace(b'\n',b'\r\n'))),'Tracked input differs')
    need(expected_blob is None or blob(raw)==expected_blob,'Trusted helper blob changed')
    return raw
def module(root,head,path,expected_blob=None):
    raw=committed(root,head,path,expected_blob)
    name='controller_'+Path(path).stem
    m=types.ModuleType(name);m.__file__=str(root/path);sys.modules[name]=m
    exec(compile(raw,m.__file__,'exec'),m.__dict__);return m
def validate_meta(run,jobs,art,prior=False):
    rid,jid,aid,source,workflow,workflow_id,artifact_name,size,digest,steps,job_name=(
        (PRIOR_RUN,PRIOR_JOB,PRIOR_ART,PRIOR_CONTROLLER,'.github/workflows/rc3-signed-candidate.yml',469265099,'nexora-rc3-signed-candidate-not-a-release',PRIOR_SIZE,PRIOR_SHA,PRIOR_STEPS,'sign')
        if prior else (BUILD_RUN,BUILD_JOB,BUILD_ART,STAGE1,'.github/workflows/rc4-protected-oauth-build.yml',469755019,'nexora-rc4-unsigned-build-not-a-release',BUILD_SIZE,BUILD_SHA,BUILD_STEPS,'build'))
    required={'id':rid,'head_sha':source,'head_branch':'main','path':workflow,'workflow_id':workflow_id,'event':'workflow_dispatch','run_attempt':1,'status':'completed','conclusion':'success'}
    need(all(type(run.get(k)) is type(v) and run[k]==v for k,v in required.items()),'Exact input run identity differs')
    for r in ('repository','head_repository'):
        need(run.get(r,{}).get('id')==REPO_ID and run[r].get('full_name')==REPO,'Unexpected repository or fork')
    listing=jobs.get('jobs')
    need(type(jobs.get('total_count')) is int and type(listing) is list and jobs['total_count']==len(listing)==1,'Incomplete exact job inventory')
    j=listing[0]
    expected={'id':jid,'name':job_name,'run_id':rid,'head_sha':source,'head_branch':'main','run_attempt':1,'status':'completed','conclusion':'success'}
    need(all(type(j.get(k)) is type(v) and j[k]==v for k,v in expected.items()),'Exact input job identity differs')
    ss=j.get('steps')
    need(type(ss) is list and len(ss)==len(steps) and [(t.get('number'),t.get('name')) for t in ss]==list(steps) and all(type(t.get('number')) is int and t.get('status')=='completed' and t.get('conclusion')=='success' for t in ss),'Exact ordered input steps differ')
    expected={'id':aid,'name':artifact_name,'size_in_bytes':size,'digest':'sha256:'+digest,'expired':False}
    need(all(type(art.get(k)) is type(v) and art[k]==v for k,v in expected.items()),'Exact artifact metadata differs')
    wr=art.get('workflow_run',{});expected={'id':rid,'head_sha':source,'head_branch':'main','repository_id':REPO_ID,'head_repository_id':REPO_ID}
    need(all(type(wr.get(k)) is type(v) and wr[k]==v for k,v in expected.items()),'Exact artifact provenance differs')

def verify_public_prior(release):
    required={'id':PRIOR_RELEASE['id'],'tag_name':PRIOR_RELEASE['tag'],'target_commitish':PRIOR_RELEASE['target_commitish'],'prerelease':True,'draft':False}
    need(all(type(release.get(k)) is type(v) and release[k]==v for k,v in required.items()),'Previously published RC3 release identity differs')
    assets=release.get('assets');need(type(assets) is list and len(assets)==len(PRIOR_RELEASE['assets']) and {x.get('name') for x in assets}==set(PRIOR_RELEASE['assets']),'Published RC3 asset inventory differs')
    for x in assets:
        q=PRIOR_RELEASE['assets'][x['name']]
        need(x.get('id')==q['id'] and x.get('size')==q['bytes'] and x.get('digest')=='sha256:'+q['sha256'] and x.get('state')=='uploaded','Published RC3 asset differs')

FAILED_NATIVE={"controller_sha":"e39e9b93235f2f7542374c0a023fd253bc16b351","controller_tree":"f190d0e1378e1b80355fe163e8986826160fbbc0","workflow_id":469780169,"run":52037866326,"job":160899450388,"attempt":1,"gate":"paired-app-owned-widget-windows-missing"}
FAILED_STEPS=[[1,"Set up job","completed","success"],[2,"Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262","completed","success"],[3,"Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065","completed","success"],[4,"Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020","completed","success"],[5,"Authenticate exact approved stage-2 inputs on trusted controller only","completed","success"],[6,"Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262","completed","success"],[7,"Exact credential-free source contract browser and synthetic lease gates","completed","success"],[8,"Actual exact protected unsigned RC4 package native QA","completed","failure"],[9,"Freeze exact validated unsigned package and native evidence","completed","skipped"],[10,"Reverify frozen package and every evidence byte immediately before upload","completed","skipped"],[11,"Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02","completed","skipped"],[19,"Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262","completed","success"],[20,"Post Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020","completed","skipped"],[21,"Post Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065","completed","skipped"],[22,"Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262","completed","success"],[23,"Complete job","completed","success"]]
FAILED_MARKER_SHA='d0c1981daef2bc0a13e85ae82b29db343bcde03f6a313c640e5a80d15a32dc1c'
DIAGNOSTIC_PATHS=[".github/workflows/rc4-protected-native-test.yml","packaging/rc4-native-overlays/origin-pins.json","packaging/rc4-native-overlays/rc4-main-installer-smoke.py","packaging/rc4-native-overlays/rc4_main_qa_binding.py","packaging/rc4-protected-native-test-review.json","packaging/rc4_fetch_native_inputs.py"]

CRC_FAILURE={"controller_sha":"ea6c02653ba8dae72d2d498ad11691e1edc1cb7d","controller_tree":"9a7968fe977142cfba60130b138dd2e1667b3fcb","workflow_id":469780169,"run":52040431295,"job":160907632925,"attempt":1,"gate":"png-header-crc32-function-typo"}
CRC_FAILURE_STEPS=[[1,"Set up job","completed","success"],[2,"Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262","completed","success"],[3,"Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065","completed","success"],[4,"Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020","completed","success"],[5,"Authenticate exact approved stage-2 inputs on trusted controller only","completed","success"],[6,"Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262","completed","success"],[7,"Exact credential-free source contract browser and synthetic lease gates","completed","success"],[8,"Actual exact protected unsigned RC4 package native QA","completed","failure"],[9,"Validate bounded synthetic paired-window failure diagnostic only","completed","success"],[10,"Upload only verified paired-window failure diagnostic","completed","success"],[11,"Freeze exact validated unsigned package and native evidence","completed","skipped"],[12,"Reverify frozen package and every evidence byte immediately before upload","completed","skipped"],[13,"Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02","completed","skipped"],[23,"Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262","completed","success"],[24,"Post Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020","completed","skipped"],[25,"Post Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065","completed","skipped"],[26,"Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262","completed","success"],[27,"Complete job","completed","success"]]
CRC_FAILURE_MARKER_SHA='57893d5218562dde90d1000c38b58ee76a37fd6d39287919f0bde22083fba25e'
CRC_CORRECTION_PATHS=['packaging/rc4-native-overlays/rc4_main_qa_binding.py','packaging/rc4_fetch_native_inputs.py','packaging/rc4-protected-native-test-review.json']

def validate_failed_native(run,jobs,artifacts,f=FAILED_NATIVE,expected_steps=FAILED_STEPS):
    expected={'id':f['run'],'head_sha':f['controller_sha'],'head_branch':'main','path':WORKFLOW,'workflow_id':f['workflow_id'],'event':'workflow_dispatch','run_attempt':1,'status':'completed','conclusion':'failure'}
    need(all(type(run.get(k)) is type(v) and run[k]==v for k,v in expected.items()),'Exact failed native run identity differs')
    for name in ('repository','head_repository'):
        need(run.get(name,{}).get('id')==REPO_ID and run[name].get('full_name')==REPO,'Unexpected failed run repository')
    listing=jobs.get('jobs')
    need(type(jobs.get('total_count')) is int and type(listing) is list and jobs['total_count']==len(listing)==1,'Exact failed native job inventory differs')
    job=listing[0]
    expected={'id':f['job'],'run_id':f['run'],'head_sha':f['controller_sha'],'head_branch':'main','run_attempt':1,'name':'native-test','status':'completed','conclusion':'failure'}
    need(all(type(job.get(k)) is type(v) and job[k]==v for k,v in expected.items()),'Exact failed native job identity differs')
    ss=job.get('steps')
    need(type(ss) is list and [ [x.get('number'),x.get('name'),x.get('status'),x.get('conclusion')] for x in ss]==expected_steps and all(type(x.get('number')) is int for x in ss),'Exact failed native ordered step outcomes differ')
    need(type(artifacts.get('total_count')) is int and artifacts['total_count']==0 and artifacts.get('artifacts')==[],'Unexpected artifact from failed native run')

def context(root):
    expected={'GITHUB_REPOSITORY':REPO,'GITHUB_REPOSITORY_ID':str(REPO_ID),'GITHUB_REF':'refs/heads/main','GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_ACTIONS':'true','RUNNER_ENVIRONMENT':'github-hosted','GITHUB_RUN_ATTEMPT':'1','GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@refs/heads/main','PYTHONDONTWRITEBYTECODE':'1'}
    need(os.name=='nt' and __debug__ and sys.dont_write_bytecode and all(os.environ.get(k)==v for k,v in expected.items()),'Exact hosted stage-2 context required')
    forbidden=('NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_UPDATE_SIGNING_KEY','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','GITHUB_TOKEN','QA_ARTIFACT_TOKEN')
    need(bool(os.environ.get('GH_TOKEN')) and os.environ.get('GH_HOST','github.com')=='github.com' and not any(os.environ.get(k) for k in forbidden),'Only read-only Actions fetch credential permitted')
    ordinary(root,True);need(root.resolve(strict=True)==root and git(root,'rev-parse','--show-toplevel').decode().strip().replace('\\','/').casefold()==root.as_posix().casefold(),'Unexpected controller root')
    head=os.environ.get('GITHUB_SHA');need(hx(head,40) and head==os.environ.get('RC4_APPROVED_CONTROLLER_SHA')==os.environ.get('GITHUB_WORKFLOW_SHA') and git(root,'rev-parse','HEAD').decode().strip()==head and git(root,'rev-list','--parents','-n','1','HEAD').decode().split()==[head,CRC_FAILURE['controller_sha']] and git(root,'rev-list','--parents','-n','1',CRC_FAILURE['controller_sha']).decode().split()==[CRC_FAILURE['controller_sha'],FAILED_NATIVE['controller_sha']] and git(root,'rev-parse',CRC_FAILURE['controller_sha']+'^{tree}').decode().strip()==CRC_FAILURE['controller_tree'] and git(root,'rev-list','--parents','-n','1',FAILED_NATIVE['controller_sha']).decode().split()==[FAILED_NATIVE['controller_sha'],STAGE1] and git(root,'rev-parse',FAILED_NATIVE['controller_sha']+'^{tree}').decode().strip()==FAILED_NATIVE['controller_tree'] and git(root,'rev-parse',STAGE1+'^{tree}').decode().strip()==STAGE1_TREE,'Unexpected exact diagnostic child controller ancestry')
    need(sorted(git(root,'diff','--name-status',FAILED_NATIVE['controller_sha'],CRC_FAILURE['controller_sha']).decode().splitlines())==sorted('M\t'+x for x in DIAGNOSTIC_PATHS) and sha(git(root,'cat-file','blob',FAILED_NATIVE['controller_sha']+':'+MARKER))==FAILED_MARKER_SHA,'Only exact reviewed failure-diagnostic controller changes allowed')
    need(sorted(git(root,'diff','--name-status',CRC_FAILURE['controller_sha'],head).decode().splitlines())==sorted('M\t'+x for x in CRC_CORRECTION_PATHS) and sha(git(root,'cat-file','blob',CRC_FAILURE['controller_sha']+':'+MARKER))==CRC_FAILURE_MARKER_SHA,'Only exact reviewed CRC32 correction lineage changes allowed')
    expected_paths=['.github/workflows/rc4-protected-native-test.yml', 'packaging/rc4-native-overlays/origin-pins.json', 'packaging/rc4-native-overlays/rc4-main-achievement-native-case.mjs', 'packaging/rc4-native-overlays/rc4-main-installer-smoke.py', 'packaging/rc4-native-overlays/rc4-main-native-user-cases.mjs', 'packaging/rc4-native-overlays/rc4-main-native-user-smoke.py', 'packaging/rc4-native-overlays/rc4-main-public-safe-qa.py', 'packaging/rc4-native-overlays/rc4_main_qa_binding.py', 'packaging/rc4-native-source-gates.ps1', 'packaging/rc4-native-test-stage.ps1', 'packaging/rc4-protected-native-test-review.json', 'packaging/rc4_fetch_native_inputs.py']
    need(sorted(git(root,'diff','--name-status',STAGE1,head).decode().splitlines())==sorted('A\t'+x for x in expected_paths),'Only exact reviewed stage-2 additions permitted')
    need(not git(root,'status','--porcelain','--untracked-files=all').strip(),'Controller not clean before fetch')
    committed(root,head,'packaging/rc4_fetch_native_inputs.py')
    need(sha(committed(root,head,OLD_MARKER))==OLD_MARKER_SHA,'Prior approved stage-1 marker modified')
    raw=committed(root,head,MARKER)
    need(sha(raw)==os.environ.get('RC4_APPROVED_MARKER_SHA256'),'Owner-reviewed marker digest differs')
    b=module(root,head,QA_PATH);b.review_marker(b.load_json(raw))
    return head,b
def inventory(path,b):
    names={'package/'+name for name in b.NAMES}|{'build-attestation.json','verified-source-sidecar.json','windows-source-check-proof.json'}
    with zipfile.ZipFile(path) as z:
        ii=z.infolist()
        need(len(ii)==len(names) and {i.filename for i in ii}==names,'Exact stage-1 archive members differ')
        need(all(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.flag_bits&1 and 0<i.file_size<=250_000_000 for i in ii),'Unsafe stage-1 member')
        ar=z.read('build-attestation.json');sr=z.read('verified-source-sidecar.json')
        need(sha(ar)==b.EXPECTED_BUILD['attestation_sha256'] and sha(sr)==b.EXPECTED_BUILD['sidecar_proof_sha256'],'Approved receipt or side proof bytes differ')
        cr=z.read('windows-source-check-proof.json')
        need(len(cr)==b.EXPECTED_BUILD['source_check_proof_size'] and sha(cr)==b.EXPECTED_BUILD['source_check_proof_sha256'],'Exact source check proof differs')
        b.receipt_fields(b.load_json(ar));b.side_fields(b.load_json(sr));b.source_check_fields(b.load_json(cr))
        for name in b.NAMES:
            info=z.getinfo('package/'+name)
            need(info.file_size==b.EXPECTED_BUILD['file_sizes'][name],'Exact stage-1 member length differs')
            with z.open(info) as f: need(hashlib.file_digest(f,'sha256').hexdigest()==b.EXPECTED_BUILD['files'][name],'Exact stage-1 member digest differs')
def fetch(root):
    head,b=context(root)
    actions=module(root,head,'packaging/rc2_actions_artifact.py','b1eca145f3c256b99501fc02f5797f8df8403312')
    downloader=module(root,head,'packaging/rc3_fetch_build_inputs.py','30bdf4d581d561ea47ae0f4dd16f9cbd039957d9')
    api=actions.api
    for prior,rid,aid in ((False,BUILD_RUN,BUILD_ART),(True,PRIOR_RUN,PRIOR_ART)):
        base=f'repos/{REPO}/actions'
        validate_meta(api(f'{base}/runs/{rid}'),api(f'{base}/runs/{rid}/attempts/1/jobs?per_page=100'),api(f'{base}/artifacts/{aid}'),prior)
    verify_public_prior(api(f'repos/{REPO}/releases/{PRIOR_RELEASE["id"]}'))
    failed=FAILED_NATIVE['run'];base=f'repos/{REPO}/actions'
    validate_failed_native(api(f'{base}/runs/{failed}'),api(f'{base}/runs/{failed}/attempts/1/jobs?per_page=100'),api(f'{base}/runs/{failed}/artifacts?per_page=100'))
    failed=CRC_FAILURE['run']
    validate_failed_native(api(f'{base}/runs/{failed}'),api(f'{base}/runs/{failed}/attempts/1/jobs?per_page=100'),api(f'{base}/runs/{failed}/artifacts?per_page=100'),CRC_FAILURE,CRC_FAILURE_STEPS)
    temp=Path(os.environ['RUNNER_TEMP']);ordinary(temp,True);need(temp.is_absolute() and temp.resolve(strict=True)==temp,'Unsafe runner temp')
    transfer=root/'build-transfer';stage=temp/'nexora-rc4-exact-prior'
    need(not transfer.exists() and not transfer.is_symlink() and not stage.exists() and not stage.is_symlink(),'Input destinations must be fresh')
    with tempfile.TemporaryDirectory(prefix='rc4-native-fetch-',dir=temp) as tmp:
        build=Path(tmp)/'build.zip';prior=Path(tmp)/'prior.zip'
        downloader.download_archive(build,BUILD_ART,BUILD_SHA,BUILD_SIZE)
        downloader.download_archive(prior,PRIOR_ART,PRIOR_SHA,PRIOR_SIZE)
        need(build.stat().st_size==BUILD_SIZE and b.file_sha(build)==BUILD_SHA,'Exact stage-1 raw archive differs before extraction')
        inventory(build,b)
        actions.unzip(build,transfer,['package','build-attestation.json','verified-source-sidecar.json','windows-source-check-proof.json'],['package/'+n for n in b.NAMES]+['build-attestation.json','verified-source-sidecar.json','windows-source-check-proof.json'])
        need(build.stat().st_size==BUILD_SIZE and b.file_sha(build)==BUILD_SHA,'Exact stage-1 raw archive changed during extraction')
        # Recheck extracted bytes; no source or candidate executable is run.
        for n in b.NAMES:
            p=transfer/'package'/n;ordinary(p);need(p.stat().st_size==b.EXPECTED_BUILD['file_sizes'][n] and b.file_sha(p)==b.EXPECTED_BUILD['files'][n],'Frozen input differs')
        for n,expected in (('build-attestation.json',b.EXPECTED_BUILD['attestation_sha256']),('verified-source-sidecar.json',b.EXPECTED_BUILD['sidecar_proof_sha256']),('windows-source-check-proof.json',b.EXPECTED_BUILD['source_check_proof_sha256'])):
            p=transfer/n;ordinary(p);need(b.file_sha(p)==expected,'Frozen input report differs')
        stage.mkdir(exist_ok=False)
        with (stage/'prior.zip').open('xb') as out,prior.open('rb') as inp:
            for chunk in iter(lambda:inp.read(1048576),b''):out.write(chunk)
        need((stage/'prior.zip').stat().st_size==PRIOR_SIZE and b.file_sha(stage/'prior.zip')==PRIOR_SHA,'Exact frozen prior archive differs')
    print('Exact stage-1 archive and separately authenticated prior signed RC2 archive verified. No candidate execution.')
if __name__=='__main__':fetch(ROOT)
