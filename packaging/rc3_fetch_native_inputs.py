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
STAGE1='cf35d74b0ee05a853a6cf3e5acab5175c54858ee'
STAGE1_TREE='c7d8ceb1d4f931bd648e03263d1faa023b83cbd4'
WORKFLOW='.github/workflows/rc3-protected-native-test.yml'
BUILD_RUN=51927300514
BUILD_JOB=160548128850
BUILD_ART=17910475210
BUILD_SIZE=293166152
BUILD_SHA='a28cc972baa5afd10185b36148250f9d6afd4923fa354aaac220e07f362f70af'
PRIOR_CONTROLLER='ce9ec0513315a765e356da51534282f9e5a9420b'
PRIOR_RUN=51856221766
PRIOR_JOB=160320401957
PRIOR_ART=17878245484
PRIOR_SIZE=213417748
PRIOR_SHA='7dfc0a1a827a6aa673a8f59ddcc8ba82362ae190e3b7863dfff5aecb767527ca'
QA_PATH='packaging/rc3-native-overlays/rc3_main_qa_binding.py'
MARKER='packaging/rc3-protected-native-test-review.json'
OLD_MARKER='packaging/rc3-protected-oauth-build-review.json'
OLD_MARKER_SHA='08306f62043d368539a0bcc9874aa6d1d7f2daf5ed004c7a29443f3c48a18a81'
BUILD_STEPS=((1,'Set up job'),(2,'Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'),(3,'Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020'),(4,'Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065'),(5,'Authenticate exact stage-1 approval and both reviewed source inputs'),(6,'Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'),(7,'Verify exact source checkout and reviewed toolchain'),(8,'Install locked reviewed dependencies without OAuth'),(9,'Build OAuth-configured exact RC3 unsigned package'),(10,'Freeze exact provisional unsigned build bytes (not native QA)'),(11,'Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02'),(19,'Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'),(20,'Post Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065'),(21,'Post Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020'),(22,'Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'),(23,'Complete job'))
PRIOR_STEPS=((1,'Set up job'),(2,'Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'),(3,'Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020'),(4,'Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065'),(5,'Authenticate independently approved successful exact QA artifact'),(6,'Sign detached metadata only for exact approved bytes'),(7,'Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02'),(12,'Post Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065'),(13,'Post Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020'),(14,'Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262'),(15,'Complete job'))
SKIPPED={'publish':160320403673,'build':160320404051,'rehearse':160320404234,'test':160320404264}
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
        (PRIOR_RUN,PRIOR_JOB,PRIOR_ART,PRIOR_CONTROLLER,'.github/workflows/rc2-signed-candidate.yml',468317353,'nexora-rc2-signed-candidate-not-a-release',PRIOR_SIZE,PRIOR_SHA,PRIOR_STEPS,'sign')
        if prior else (BUILD_RUN,BUILD_JOB,BUILD_ART,STAGE1,'.github/workflows/rc3-protected-oauth-build.yml',468987418,'nexora-rc3-unsigned-build-not-a-release',BUILD_SIZE,BUILD_SHA,BUILD_STEPS,'build'))
    required={'id':rid,'head_sha':source,'head_branch':'main','path':workflow,'workflow_id':workflow_id,'event':'workflow_dispatch','run_attempt':1,'status':'completed','conclusion':'success'}
    need(all(type(run.get(k)) is type(v) and run[k]==v for k,v in required.items()),'Exact input run identity differs')
    for r in ('repository','head_repository'):
        need(run.get(r,{}).get('id')==REPO_ID and run[r].get('full_name')==REPO,'Unexpected repository or fork')
    listing=jobs.get('jobs')
    expected_count=5 if prior else 1
    need(type(jobs.get('total_count')) is int and type(listing) is list and jobs['total_count']==len(listing)==expected_count,'Incomplete job inventory')
    need(set(j.get('name') for j in listing)==({job_name}|set(SKIPPED) if prior else {job_name}),'Unexpected job names')
    for j in listing:
        n=j['name']; expected={'id':jid if n==job_name else SKIPPED[n],'run_id':rid,'head_sha':source,'head_branch':'main','run_attempt':1,'status':'completed','conclusion':'success' if n==job_name else 'skipped'}
        need(all(type(j.get(k)) is type(v) and j[k]==v for k,v in expected.items()),'Exact input job identity differs')
        ss=j.get('steps')
        need(type(ss) is list,'Missing step inventory')
        if n==job_name:
            need(len(ss)==len(steps) and [(t.get('number'),t.get('name')) for t in ss]==list(steps) and all(type(t.get('number')) is int and t.get('status')=='completed' and t.get('conclusion')=='success' for t in ss),'Exact ordered input steps differ')
        else:need(not ss,'Unexpected steps on skipped job')
    expected={'id':aid,'name':artifact_name,'size_in_bytes':size,'digest':'sha256:'+digest,'expired':False}
    need(all(type(art.get(k)) is type(v) and art[k]==v for k,v in expected.items()),'Exact artifact metadata differs')
    wr=art.get('workflow_run',{});expected={'id':rid,'head_sha':source,'head_branch':'main','repository_id':REPO_ID,'head_repository_id':REPO_ID}
    need(all(type(wr.get(k)) is type(v) and wr[k]==v for k,v in expected.items()),'Exact artifact provenance differs')
def context(root):
    expected={'GITHUB_REPOSITORY':REPO,'GITHUB_REPOSITORY_ID':str(REPO_ID),'GITHUB_REF':'refs/heads/main','GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_ACTIONS':'true','RUNNER_ENVIRONMENT':'github-hosted','GITHUB_RUN_ATTEMPT':'1','GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@refs/heads/main','PYTHONDONTWRITEBYTECODE':'1'}
    need(os.name=='nt' and __debug__ and sys.dont_write_bytecode and all(os.environ.get(k)==v for k,v in expected.items()),'Exact hosted stage-2 context required')
    forbidden=('NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_UPDATE_SIGNING_KEY','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','GITHUB_TOKEN','QA_ARTIFACT_TOKEN')
    need(bool(os.environ.get('GH_TOKEN')) and os.environ.get('GH_HOST','github.com')=='github.com' and not any(os.environ.get(k) for k in forbidden),'Only read-only Actions fetch credential permitted')
    ordinary(root,True);need(root.resolve(strict=True)==root and git(root,'rev-parse','--show-toplevel').decode().strip().replace('\\','/').casefold()==root.as_posix().casefold(),'Unexpected controller root')
    head=os.environ.get('GITHUB_SHA');need(hx(head,40) and head==os.environ.get('RC3_APPROVED_CONTROLLER_SHA') and git(root,'rev-parse','HEAD').decode().strip()==head and git(root,'rev-list','--parents','-n','1','HEAD').decode().split()==[head,"20b891636b27a56ae4f8e4770f139430e763af98"] and git(root,'rev-list','--parents','-n','1',"20b891636b27a56ae4f8e4770f139430e763af98").decode().split()==["20b891636b27a56ae4f8e4770f139430e763af98",STAGE1] and git(root,'rev-parse',STAGE1+'^{tree}').decode().strip()==STAGE1_TREE,'Unexpected exact reviewed controller ancestry')
    expected_paths=['.github/workflows/rc3-protected-native-test.yml', 'packaging/rc3-native-overlays/origin-pins.json', 'packaging/rc3-native-overlays/rc3-main-achievement-native-case.mjs', 'packaging/rc3-native-overlays/rc3-main-installer-smoke.py', 'packaging/rc3-native-overlays/rc3-main-native-user-cases.mjs', 'packaging/rc3-native-overlays/rc3-main-native-user-smoke.py', 'packaging/rc3-native-overlays/rc3-main-public-safe-qa.py', 'packaging/rc3-native-overlays/rc3_main_qa_binding.py', 'packaging/rc3-native-source-gates.ps1', 'packaging/rc3-native-test-stage.ps1', 'packaging/rc3-protected-native-test-review.json', 'packaging/rc3_fetch_native_inputs.py']
    need(sorted(git(root,'diff','--name-status',STAGE1,head).decode().splitlines())==sorted('A\t'+x for x in expected_paths),'Only exact reviewed stage-2 additions permitted')
    retry_paths=['packaging/rc3-native-overlays/origin-pins.json', 'packaging/rc3-native-overlays/rc3-main-installer-smoke.py', 'packaging/rc3-native-overlays/rc3_main_qa_binding.py', 'packaging/rc3-protected-native-test-review.json', 'packaging/rc3_fetch_native_inputs.py']
    need(sorted(git(root,'diff','--name-status',"20b891636b27a56ae4f8e4770f139430e763af98",head).decode().splitlines())==sorted('M\t'+x for x in retry_paths) and sha(git(root,"cat-file","blob","20b891636b27a56ae4f8e4770f139430e763af98:"+MARKER))=="e4dd64c6e3266d79b1e778a3a70f87bb0410a0cf06d3c87ef853add942becd93",'Only exact reviewed stage-2 diagnostic changes permitted')
    need(not git(root,'status','--porcelain','--untracked-files=all').strip(),'Controller not clean before fetch')
    committed(root,head,'packaging/rc3_fetch_native_inputs.py')
    need(sha(committed(root,head,OLD_MARKER))==OLD_MARKER_SHA,'Prior approved stage-1 marker modified')
    raw=committed(root,head,MARKER)
    need(sha(raw)==os.environ.get('RC3_APPROVED_MARKER_SHA256'),'Owner-reviewed marker digest differs')
    b=module(root,head,QA_PATH);b.review_marker(b.load_json(raw))
    return head,b
def inventory(path,b):
    names={'package/'+name for name in b.NAMES}|{'build-attestation.json','verified-source-sidecar.json'}
    with zipfile.ZipFile(path) as z:
        ii=z.infolist()
        need(len(ii)==len(names) and {i.filename for i in ii}==names,'Exact stage-1 archive members differ')
        need(all(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.flag_bits&1 and 0<i.file_size<=250_000_000 for i in ii),'Unsafe stage-1 member')
        ar=z.read('build-attestation.json');sr=z.read('verified-source-sidecar.json')
        need(sha(ar)==b.EXPECTED_BUILD['attestation_sha256'] and sha(sr)==b.EXPECTED_BUILD['sidecar_proof_sha256'],'Approved receipt or side proof bytes differ')
        b.receipt_fields(b.load_json(ar));b.side_fields(b.load_json(sr))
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
    temp=Path(os.environ['RUNNER_TEMP']);ordinary(temp,True);need(temp.is_absolute() and temp.resolve(strict=True)==temp,'Unsafe runner temp')
    transfer=root/'build-transfer';stage=temp/'nexora-rc3-exact-prior'
    need(not transfer.exists() and not transfer.is_symlink() and not stage.exists() and not stage.is_symlink(),'Input destinations must be fresh')
    with tempfile.TemporaryDirectory(prefix='rc3-native-fetch-',dir=temp) as tmp:
        build=Path(tmp)/'build.zip';prior=Path(tmp)/'prior.zip'
        downloader.download_archive(build,BUILD_ART,BUILD_SHA,BUILD_SIZE)
        downloader.download_archive(prior,PRIOR_ART,PRIOR_SHA,PRIOR_SIZE)
        need(build.stat().st_size==BUILD_SIZE and b.file_sha(build)==BUILD_SHA,'Exact stage-1 raw archive differs before extraction')
        inventory(build,b)
        actions.unzip(build,transfer,['package','build-attestation.json','verified-source-sidecar.json'],['package/'+n for n in b.NAMES]+['build-attestation.json','verified-source-sidecar.json'])
        need(build.stat().st_size==BUILD_SIZE and b.file_sha(build)==BUILD_SHA,'Exact stage-1 raw archive changed during extraction')
        # Recheck extracted bytes; no source or candidate executable is run.
        for n in b.NAMES:
            p=transfer/'package'/n;ordinary(p);need(p.stat().st_size==b.EXPECTED_BUILD['file_sizes'][n] and b.file_sha(p)==b.EXPECTED_BUILD['files'][n],'Frozen input differs')
        for n,expected in (('build-attestation.json',b.EXPECTED_BUILD['attestation_sha256']),('verified-source-sidecar.json',b.EXPECTED_BUILD['sidecar_proof_sha256'])):
            p=transfer/n;ordinary(p);need(b.file_sha(p)==expected,'Frozen input report differs')
        stage.mkdir(exist_ok=False)
        with (stage/'prior.zip').open('xb') as out,prior.open('rb') as inp:
            for chunk in iter(lambda:inp.read(1048576),b''):out.write(chunk)
        need((stage/'prior.zip').stat().st_size==PRIOR_SIZE and b.file_sha(stage/'prior.zip')==PRIOR_SHA,'Exact frozen prior archive differs')
    print('Exact stage-1 archive and separately authenticated prior signed RC2 archive verified. No candidate execution.')
if __name__=='__main__':fetch(ROOT)
