"""Inactive local proposal. Authenticated main-controller protected RC3 native test only.
Upstream exact Actions attempt/job/artifact authentication is a separate mandatory gate.
No network/signing/release. No activation marker supplied here.
"""
from __future__ import annotations
import argparse,base64,hashlib,io,json,math,os,re,stat,struct,subprocess,sys,types,zipfile,zlib
from dataclasses import dataclass
from pathlib import Path

SOURCE='7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf'
TREE='c4cc1868642b58714f6478b0fd4c55e48a771880'
QA='0731aa50fd51bef9eb686bdc508ef9b3181cecea'
VERSION='1.0.0-rc.3'
KEY='33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86'
SIDE_SHA='4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c'
SIDE_PROOF='b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692'
SIDE_SIZE=52503275
SIDE_SOURCE='ef1ce3a6f2b80ae143b82ca0564634da61b2a807'
SIDE_TREE='1d61be6198355a778ebc47c190ca5e6be2fb8ec7'
SIDE_LOCK='b61d2585fd56094b60176d8fac85fbff552847edd9591964071146d0c8f6805c'
SIDE_QA='595f272bbced8b30e4cf7046819112831e5b2815'
EXES=('Nexora.exe','update.exe','update-recovery.exe')
SETUP='Nexora-Setup.exe'; PORTABLE=f'NEXORA-Portable-{VERSION}.zip'; NAMES=(*EXES,SETUP,PORTABLE)
OVERLAYS=('rc3-main-achievement-native-case.mjs','rc3-main-installer-smoke.py','rc3-main-native-user-cases.mjs','rc3-main-native-user-smoke.py','rc3-main-public-safe-qa.py','rc3_main_qa_binding.py')
EVIDENCE_NAMES={'installer-smoke.json','installer-diagnostics.json','installer-pe-version.json','rc2-copy-probe.json','stable-user-native-report.json','native-navigation-alpha.json','vexora-denial.json','achievement-native.json','exact-prior-proof.json','visual/metrics.json'}
EVIDENCE_NAMES|={f'visual/{profile}-{pattern}-{n}.png' for profile,pattern in (('opaque','uniform'),('clear','uniform'),('clear','fine'),('blurred','uniform'),('blurred','fine'),('perimeter-clear','uniform'),('perimeter-blurred','uniform')) for n in (0,1)}
TEXT_EXT={'.py','.mjs','.ps1','.json','.iss','.rc','.txt','.md','.yml','.yaml'}

def need(ok,msg):
    if not ok: raise RuntimeError(msg)
def sha(data):return hashlib.sha256(data).hexdigest()
def git_blob(data):return hashlib.sha1(b'blob '+str(len(data)).encode('ascii')+b'\0'+data).hexdigest()
def file_sha(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def hx(s,n):return isinstance(s,str) and re.fullmatch(r'[0-9a-f]{'+str(n)+'}',s) is not None
def clean_path(p):
    st=p.lstat();need(not stat.S_ISLNK(st.st_mode) and not getattr(st,'st_file_attributes',0)&getattr(stat,'FILE_ATTRIBUTE_REPARSE_POINT',0x400),'Unsafe symlink/reparse path')
    return p

def load_json(raw):
    def pairs(rows):
        d={}
        for k,v in rows:need(k not in d,'Duplicate JSON key');d[k]=v
        return d
    need(len(raw)<=1_000_000,'JSON exceeds bound')
    def nonfinite(value):
        raise RuntimeError('Nonfinite JSON number')
    return json.loads(raw.decode('utf-8-sig'),object_pairs_hook=pairs,parse_constant=nonfinite)

def disk(path,maximum):
    clean_path(path);need(path.is_file() and 0<path.stat().st_size<=maximum,'Missing or oversized input')
    raw=path.read_bytes();need(0<len(raw)<=maximum and path.stat().st_size==len(raw),'Input changed while reading');return raw

def git(repo,*args):return subprocess.check_output(['git','-C',str(repo),*args],timeout=30)
def canonical(repo,ref,name):return git(repo,'cat-file','blob',f'{ref}:{name}')
def matching_bytes(path,actual,raw):
    if actual==raw:return True
    if path.suffix.lower() not in TEXT_EXT or b'\r' in raw:return False
    try:raw.decode('utf-8')
    except UnicodeDecodeError:return False
    return actual==raw.replace(b'\n',b'\r\n')

def committed(repo,head,name):
    target=repo/name;clean_path(target)
    raw=canonical(repo,head,name)
    need(matching_bytes(target,target.read_bytes(),raw),'Tracked controller input differs: '+name)
    return raw

# Exact independently verified actual stage-1 receipt, not the QA-only binary.
# This local proposal includes only an inactive marker. Runtime activation is
# the one separately owner-approved boolean in the committed marker.
STAGE1_CONTROLLER='cf35d74b0ee05a853a6cf3e5acab5175c54858ee'
STAGE1_TREE='c7d8ceb1d4f931bd648e03263d1faa023b83cbd4'
MARKER_PATH='packaging/rc3-protected-native-test-review.json'
STAGE1_MARKER_PATH='packaging/rc3-protected-oauth-build-review.json'
STAGE1_MARKER_SHA='08306f62043d368539a0bcc9874aa6d1d7f2daf5ed004c7a29443f3c48a18a81'
EXPECTED_RECEIPT={'source_sha': '7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf', 'source_tree': 'c4cc1868642b58714f6478b0fd4c55e48a771880', 'version': '1.0.0-rc.3', 'build_revision': '7ba01cab9efe', 'controller_sha': 'cf35d74b0ee05a853a6cf3e5acab5175c54858ee', 'build_run': 51927300514, 'build_attempt': 1, 'cloud_desktop_oauth_configured': True, 'vexora_sha256': '4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c', 'controller_tree': 'c7d8ceb1d4f931bd648e03263d1faa023b83cbd4', 'source_qa_sha': '0731aa50fd51bef9eb686bdc508ef9b3181cecea', 'source_qa_run': 51921694998, 'source_qa_attempt': 1, 'source_qa_artifact_id': 17902142810, 'source_qa_archive_sha256': 'fb4f4fd0b199ac1a398dd7f9af7c2e198a829cc5764ead017f55efaad757a932', 'source_qa_unsigned_proof_sha256': '2a4d8a454321533cc4792e02e58eedc69a886aba80115b7d76e861e0d20c38f7', 'vexora_source_qa_sha': '595f272bbced8b30e4cf7046819112831e5b2815', 'vexora_source_run': 51820613020, 'vexora_size': 52503275, 'source_sidecar_proof_sha256': 'b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692', 'files': {'Nexora.exe': '10aaecf1b034d9a92e003a4d558088aae95baf0e3c73c9481569a743b6c0687e', 'update.exe': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f', 'update-recovery.exe': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f', 'Nexora-Setup.exe': '8b1d510864853c9c1cd84e066a73a3b0125a2101910ef4739de915649cf67962', 'NEXORA-Portable-1.0.0-rc.3.zip': 'dfdad2ff9d7e53b363d8477588d1ff0945f851a8a77dbf058aee582851c8211d'}, 'file_sizes': {'Nexora.exe': 80753152, 'update.exe': 15457280, 'update-recovery.exe': 15457280, 'Nexora-Setup.exe': 134321215, 'NEXORA-Portable-1.0.0-rc.3.zip': 79740036}, 'signed': False, 'published': False, 'real_google_authorized_packaged_lifecycle': False, 'physical_game_validation': False, 'production_deployed': False}
EXPECTED_BUILD={'controller_sha': 'cf35d74b0ee05a853a6cf3e5acab5175c54858ee', 'controller_tree': 'c7d8ceb1d4f931bd648e03263d1faa023b83cbd4', 'run': 51927300514, 'job': 160548128850, 'attempt': 1, 'artifact': {'id': 17910475210, 'sha256': 'a28cc972baa5afd10185b36148250f9d6afd4923fa354aaac220e07f362f70af', 'size_bytes': 293166152}, 'attestation_sha256': 'd4e5f2ef02ca4ac2b6938796c2877d5b1df14564888eed61745565f1abf43fc5', 'sidecar_proof_sha256': 'b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692', 'setup_size': 134321215, 'files': {'Nexora.exe': '10aaecf1b034d9a92e003a4d558088aae95baf0e3c73c9481569a743b6c0687e', 'update.exe': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f', 'update-recovery.exe': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f', 'Nexora-Setup.exe': '8b1d510864853c9c1cd84e066a73a3b0125a2101910ef4739de915649cf67962', 'NEXORA-Portable-1.0.0-rc.3.zip': 'dfdad2ff9d7e53b363d8477588d1ff0945f851a8a77dbf058aee582851c8211d'}, 'file_sizes': {'Nexora.exe': 80753152, 'update.exe': 15457280, 'update-recovery.exe': 15457280, 'Nexora-Setup.exe': 134321215, 'NEXORA-Portable-1.0.0-rc.3.zip': 79740036}}
EXPECTED_MARKER={'schema': 1, 'purpose': 'RC3_PROTECTED_EXACT_NATIVE_TEST_ONLY', 'candidate_source': '7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf', 'candidate_tree': 'c4cc1868642b58714f6478b0fd4c55e48a771880', 'source_qa_sha': '0731aa50fd51bef9eb686bdc508ef9b3181cecea', 'stage1_marker_sha256': '08306f62043d368539a0bcc9874aa6d1d7f2daf5ed004c7a29443f3c48a18a81', 'approved_build': {'controller_sha': 'cf35d74b0ee05a853a6cf3e5acab5175c54858ee', 'controller_tree': 'c7d8ceb1d4f931bd648e03263d1faa023b83cbd4', 'run': 51927300514, 'job': 160548128850, 'attempt': 1, 'artifact': {'id': 17910475210, 'sha256': 'a28cc972baa5afd10185b36148250f9d6afd4923fa354aaac220e07f362f70af', 'size_bytes': 293166152}, 'attestation_sha256': 'd4e5f2ef02ca4ac2b6938796c2877d5b1df14564888eed61745565f1abf43fc5', 'sidecar_proof_sha256': 'b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692', 'setup_size': 134321215, 'files': {'Nexora.exe': '10aaecf1b034d9a92e003a4d558088aae95baf0e3c73c9481569a743b6c0687e', 'update.exe': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f', 'update-recovery.exe': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f', 'Nexora-Setup.exe': '8b1d510864853c9c1cd84e066a73a3b0125a2101910ef4739de915649cf67962', 'NEXORA-Portable-1.0.0-rc.3.zip': 'dfdad2ff9d7e53b363d8477588d1ff0945f851a8a77dbf058aee582851c8211d'}, 'file_sizes': {'Nexora.exe': 80753152, 'update.exe': 15457280, 'update-recovery.exe': 15457280, 'Nexora-Setup.exe': 134321215, 'NEXORA-Portable-1.0.0-rc.3.zip': 79740036}}, 'oauth_build_approved': False, 'unsigned_test_approved': False, 'sign_approved': False, 'rehearsal_approved': False, 'publish_approved': False, 'production_release_authorized': False}

EXPECTED_MARKER["diagnostic_retry_of"]={'controller_sha': '20b891636b27a56ae4f8e4770f139430e763af98', 'run': 51950077810, 'job': 160619810170, 'attempt': 1, 'gate': 'external-sizing-equality'}

def review_marker(marker,active=True):
    expected=dict(EXPECTED_MARKER,unsigned_test_approved=active)
    need(equal(marker,expected),'Exact stage-2-only marker or actual approved-build scope differs')
    return EXPECTED_BUILD.copy()

def receipt_fields(receipt):
    need(equal(receipt,EXPECTED_RECEIPT),'Exact actual protected stage-1 receipt fields differ')
    return EXPECTED_RECEIPT['files'].copy()

def side_fields(p):
    need(p.get('sha256')==SIDE_SHA and p.get('size_bytes')==SIDE_SIZE and p.get('nexora_source')==SIDE_QA and p.get('source_commit')==SIDE_SOURCE and p.get('source_tree')==SIDE_TREE and p.get('dependency_lock_sha256')==SIDE_LOCK and p.get('artifact_source')=='vehicle-source-build-embedded-qa' and p.get('verified_build') is True and p.get('release_published') is False and p.get('physical_game_validation') is False,'Original independently pinned source-sidecar proof differs')

def setup_pe(data,expected_hash,expected_size):
    if len(data)!=expected_size or sha(data)!=expected_hash:return False
    try:
        pe=struct.unpack_from('<I',data,0x3c)[0]
        machine,sections=struct.unpack_from('<HH',data,pe+4)
        opt,chars=struct.unpack_from('<HH',data,pe+20)
        magic=struct.unpack_from('<H',data,pe+24)[0]
        return data[:2]==b'MZ' and pe>=0x40 and data[pe:pe+4]==b'PE\0\0' and (machine,sections,opt,chars,magic)==(0x14c,11,224,0x102,0x10b)
    except (ValueError,struct.error,IndexError):return False

def hosted(token=False):
    expected={'GITHUB_REPOSITORY':'Sh1kami/NEXORA','GITHUB_REF':'refs/heads/main','GITHUB_ACTIONS':'true','RUNNER_ENVIRONMENT':'github-hosted','GITHUB_WORKFLOW_REF':'Sh1kami/NEXORA/.github/workflows/rc3-protected-native-test.yml@refs/heads/main','GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_RUN_ATTEMPT':'1','PYTHONDONTWRITEBYTECODE':'1','GITHUB_REPOSITORY_ID':'1493284579'}
    need(os.name=='nt' and __debug__ and sys.dont_write_bytecode and all(os.environ.get(k)==v for k,v in expected.items()),'Disposable exact trusted main test only; Python -B required')
    forbidden=('NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_UPDATE_SIGNING_KEY','GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN')
    need(not any(os.environ.get(k) for k in forbidden),'Unexpected credential in native QA')
    need(not token and not os.environ.get('QA_ARTIFACT_TOKEN'),'No artifact token in native QA')
    key=base64.b64decode(os.environ.get('NEXORA_UPDATE_PUBLIC_KEY',''),validate=True)
    need(len(key)==32 and sha(key)==KEY,'Production verification key differs')
    head=os.environ.get('GITHUB_SHA','');need(hx(head,40) and head not in (SOURCE,QA,STAGE1_CONTROLLER) and head==os.environ.get('RC3_APPROVED_CONTROLLER_SHA'),'Missing separate actual approved controller identity');return head

@dataclass(frozen=True)
class Binding:
    controller:Path; controller_sha:str; candidate:Path; package:Path; evidence:Path; build:dict; files:dict
    def identity(self):return {'sourceSha':SOURCE,'sourceTree':TREE,'controllerSha':self.controller_sha}

def inspect_package(binding):
    # Reuse the exact trusted existing helper via explicit committed path, not candidate imports.
    helper=binding.controller/'packaging/rc2_build_proof.py';raw=committed(binding.controller,binding.controller_sha,'packaging/rc2_build_proof.py')
    need(git_blob(raw)=='d9ccea3a7ce8b39b27a991a6bdee23ebd51c6b55' and sha(raw)=='d425b47be51eee11b96273132864c1697e8ceaffc1abf2cdcee6a0f62cf76f40','Trusted RC2 PE helper differs')
    mod=types.ModuleType('trusted_rc2_read_only_pe');mod.__file__=str(helper)
    exec(compile(raw,str(helper),'exec'),mod.__dict__)
    pkg=clean_path(binding.package);need({p.name for p in pkg.iterdir()}==set(NAMES),'Unexpected protected package contents')
    files={name:disk(pkg/name,250_000_000 if name in (SETUP,PORTABLE) else 120_000_000) for name in NAMES}
    need(all(sha(data)==binding.files[name] and len(data)==binding.build['file_sizes'][name] for name,data in files.items()),'Protected package bytes or sizes differ from approved receipt')
    need(all(mod.is_pe(files[name]) for name in EXES) and files['update.exe']==files['update-recovery.exe'],'Unexpected app/updater PE or recovery bytes')
    need(setup_pe(files[SETUP],binding.files[SETUP],binding.build['setup_size']),'Exact approved setup PE/hash/size differs')
    mod.extract_sidecar(files['Nexora.exe'],SIDE_SHA,SIDE_SIZE)
    with zipfile.ZipFile(io.BytesIO(files[PORTABLE])) as z:
        entries=z.infolist();need(len(entries)==3 and {i.filename for i in entries}==set(EXES),'Unexpected/duplicate portable members')
        for i in entries:
            need(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.flag_bits&1 and i.file_size==len(files[i.filename]) and i.file_size<=120_000_000,'Unsafe portable member')
            need(z.read(i)==files[i.filename],'Portable executable differs')
    return {name:{'size':len(data),'sha256':sha(data)} for name,data in files.items()}

def guard(candidate,token=False,materialized=True,inspect=False):
    head=hosted(token);candidate=clean_path(candidate.absolute()).resolve(strict=True);controller=clean_path(candidate.parent).resolve(strict=True)
    need(candidate==controller/'candidate-src','Unexpected disposable candidate path')
    need(git(controller,'rev-parse','HEAD').decode().strip()==head,'Controller HEAD differs from actual GITHUB_SHA')
    need(git(candidate,'rev-parse','HEAD').decode().strip()==SOURCE and git(candidate,'rev-parse','HEAD^{tree}').decode().strip()==TREE,'Candidate source/tree differs')
    for repo in (controller,candidate):
        need(not git(repo,'diff','--name-only','HEAD'),'Tracked working tree differs')
    untracked=git(controller,'status','--porcelain','--untracked-files=normal').decode('utf-8').splitlines()
    need(set(untracked).issubset({'?? candidate-src/','?? build-transfer/','?? frozen-transfer/'}),'Unexpected controller untracked path')
    need(git(controller,'rev-list','--parents','-n','1','HEAD').decode().split()==[head,"20b891636b27a56ae4f8e4770f139430e763af98"]
         and git(controller,'rev-list','--parents','-n','1',"20b891636b27a56ae4f8e4770f139430e763af98").decode().split()==["20b891636b27a56ae4f8e4770f139430e763af98",STAGE1_CONTROLLER]
         and git(controller,'rev-parse',STAGE1_CONTROLLER+'^{tree}').decode().strip()==STAGE1_TREE,
         'Controller must be one reviewed diagnostic commit above exact failed stage 2')
    expected_paths=['.github/workflows/rc3-protected-native-test.yml', 'packaging/rc3-native-overlays/origin-pins.json', 'packaging/rc3-native-overlays/rc3-main-achievement-native-case.mjs', 'packaging/rc3-native-overlays/rc3-main-installer-smoke.py', 'packaging/rc3-native-overlays/rc3-main-native-user-cases.mjs', 'packaging/rc3-native-overlays/rc3-main-native-user-smoke.py', 'packaging/rc3-native-overlays/rc3-main-public-safe-qa.py', 'packaging/rc3-native-overlays/rc3_main_qa_binding.py', 'packaging/rc3-native-source-gates.ps1', 'packaging/rc3-native-test-stage.ps1', 'packaging/rc3-protected-native-test-review.json', 'packaging/rc3_fetch_native_inputs.py']
    need(sorted(git(controller,'diff','--name-status',STAGE1_CONTROLLER,head).decode().splitlines())==sorted('A\t'+x for x in expected_paths),'Only exact reviewed stage-2 additions permitted')
    retry_paths=['packaging/rc3-native-overlays/origin-pins.json', 'packaging/rc3-native-overlays/rc3-main-installer-smoke.py', 'packaging/rc3-native-overlays/rc3_main_qa_binding.py', 'packaging/rc3-protected-native-test-review.json', 'packaging/rc3_fetch_native_inputs.py']
    need(sorted(git(controller,'diff','--name-status',"20b891636b27a56ae4f8e4770f139430e763af98",head).decode().splitlines())==sorted('M\t'+x for x in retry_paths)
         and sha(git(controller,"cat-file","blob","20b891636b27a56ae4f8e4770f139430e763af98:"+MARKER_PATH))=="e4dd64c6e3266d79b1e778a3a70f87bb0410a0cf06d3c87ef853add942becd93",
         'Only exact reviewed stage-2 diagnostic changes permitted')
    approved_marker=committed(controller,head,MARKER_PATH)
    need(sha(approved_marker)==os.environ.get('RC3_APPROVED_MARKER_SHA256') and
         sha(committed(controller,head,STAGE1_MARKER_PATH))==STAGE1_MARKER_SHA,
         'Owner-reviewed stage 2 marker or prior stage 1 marker differs')
    b=review_marker(load_json(approved_marker))
    transfer=clean_path(controller/'build-transfer');need({p.name for p in transfer.iterdir()}=={'build-attestation.json','verified-source-sidecar.json','package'},'Unexpected protected transfer contents')
    rr=disk(transfer/'build-attestation.json',1_000_000);sr=disk(transfer/'verified-source-sidecar.json',1_000_000)
    need(sha(rr)==b['attestation_sha256'] and sha(sr)==b['sidecar_proof_sha256'],'Approved attestation/sidecar proof bytes differ')
    files=receipt_fields(load_json(rr));side_fields(load_json(sr))
    binding=Binding(controller,head,candidate,transfer/'package',controller/'frozen-transfer'/'evidence',b,files)
    validate_harness(binding,materialized)
    if inspect:inspect_package(binding)
    else:
        for name in NAMES:
            p=clean_path(binding.package/name);need(p.is_file() and p.stat().st_size==b['file_sizes'][name] and file_sha(p)==files[name],'Protected package hash or size changed: '+name)
    return binding

def validate_harness(binding,materialized):
    root=binding.controller/'packaging/rc3-native-overlays';manifest=load_json(committed(binding.controller,binding.controller_sha,'packaging/rc3-native-overlays/origin-pins.json'))
    need(manifest['source']==SOURCE and manifest['source_tree']==TREE and manifest['source_qa']==QA and set(manifest['origins'])==set(OVERLAYS)-{'rc3_main_qa_binding.py'},'Harness pins mismatch')
    p=binding.candidate/'packaging';clean_path(p)
    expected=set(manifest['candidate_packaging']);seen=set();inspected=[]
    for d,dirs,files in os.walk(p,followlinks=False):
        for x in dirs:
            dp=clean_path(Path(d)/x);need(dp.relative_to(p).as_posix() in {str(Path(q).parent).replace('\\','/') for q in expected},'Unexpected packing directory/import shadow')
        for x in files:
            fp=clean_path(Path(d)/x);relative=fp.relative_to(p).as_posix();seen.add(relative)
            need(relative in expected or (materialized and relative in OVERLAYS),'Untracked harness/import shadow: '+relative)
    need(seen==expected|(set(OVERLAYS) if materialized else set()),'Missing tracked packaging or unexpected overlays')
    for name,pin in manifest['candidate_packaging'].items():
        path=p/name;raw=canonical(binding.candidate,SOURCE,'packaging/'+name)
        need(sha(raw)==pin['sha256'] and git(binding.candidate,'rev-parse',SOURCE+':packaging/'+name).decode().strip()==pin['blob'],'Candidate harness pin differs')
        actual=path.read_bytes();need(matching_bytes(path,actual,raw),'Candidate file bytes differ: '+name)
        inspected.append((path,raw,actual))
    overlay=[]
    for name in OVERLAYS:
        raw=committed(binding.controller,binding.controller_sha,'packaging/rc3-native-overlays/'+name)
        if name in manifest['origins']:need(sha(raw)==manifest['origins'][name]['overlay_sha256'],'Derived native overlay bytes differ')
        out=p/name
        if materialized:need(out.read_bytes()==raw,'Materialized overlay differs: '+name)
        overlay.append((out,raw))
    return inspected,overlay

def evidence_path(b,name):
    need(name in EVIDENCE_NAMES,'Invalid native evidence filename');return b.evidence/name

# Independent parts of the public-safe native report contract. These are
# semantic gates, not evidence authentication; the exact protected build,
# controller identity, and actual runner must be independently verified.
PRIOR_APP='9a4190e98e68824d3726f8ad58eec27d981467ae8ea74799b48143b3d0b01744'
PRIOR_SETUP='14d4248d2d48e22398712c7abfdf5c3e048bcdbb3ede9e8e3a310de633edb4c5'
PRIOR_UPDATE='e6975e3bdf55293baad85aa71b22312e7b2de58d80e16b32291bc895ec9211f0'
PRIOR_PROOF={
    'run':51856221766,'artifact':17878245484,
    'archive_sha256':'7dfc0a1a827a6aa673a8f59ddcc8ba82362ae190e3b7863dfff5aecb767527ca',
    'signed_proof_sha256':'e3ee4d76604adc8141aba4b20cedbff3bcb7c3028e729b9ab7c461020ed3d4dc',
    'source':'658a4c51db11f997d76edd955da7e3b455ece03b',
    'sidecar_sha256':SIDE_SHA,'sidecar_size':SIDE_SIZE,'published':False,
    'source_binaries':{
        'Nexora.exe':PRIOR_APP,'update.exe':PRIOR_UPDATE,'update-recovery.exe':PRIOR_UPDATE,'Nexora-Setup.exe':PRIOR_SETUP,
        'update-manifest.json':'b53fa5120f3e1e85dbd8ed4b781225515152b1db5753958cc21cfa79c88e50f3',
        'update-manifest.sig':'06507255762ddf67bc5976eb6a968f550f49245c607b726364c5c2dbbeda9d5f',
        'SHA256SUMS.txt':'579cf141c402d951f79e38e08015534342a2685576b23b2b2d4ac4cf0f47124c',
        'SHA256SUMS.sig':'eeaf1ab4b7936e40fc0942f77e921d06bd0d1628537b56016320db796254e2a0'}}
INSTALL_GATES={'isolated_install_uninstall','corrupt_database_unmodified_on_startup','legacy_migration_and_backup','tray_game_start_exit','portable_upgrade','installed_upgrade'}
NATIVE_MEASUREMENTS={'single_window','tray_background','with_widgets','repeat_with_widgets'}
HOST_FIELDS={'desktopMode','explorerTrayPresent'}
INSTALL_SHARED={'widgetGeometryPair','installerVersionPair','priorOriginalSequence','priorOriginalExternalProbes','originalExternalProbes'}
GEOMETRY={'rect','size','dpi','monitor','workArea','monitorFlags','style','extendedStyle'}
MODES={
 'fresh':{'languageBeforeServer','startupReadable','recoveryView','localOnboarding','pendingStatic','financeForms','noDonationNavigation','mainWindowGeometry','mainWindowControls','desktopTransparencySettings','appearancePersisted','noGame','offline','nativeBlurVerifiedOrUnsupported','desktopComposition'},
 'upgrade':{'legacyProfile','legacyBalance','legacyStaticUnconfirmed','noGame','offline'},
 'offline':{'localOnboarding','pendingStatic','offlineSyncQueue','offlineMedia','goalStockRental','noGame','offline'},
 'farm-rules':{'localOnboarding','pendingStatic','perJobCalibration','manualCaptureRejected','hunterMethodsSeparate','offlineRules','exactArticleAndUncertainty','cloudAiRejected','noGame','offline'},
 'resources-admin':{'localOnboarding','pendingStatic','resourceUiCount','resourceReplayAndBounds','finishedReadOnly','noFinancialMutation','adminUnauthorized','noGame','offline'},
 'resources-reopen':{'resourceRestartPersistence','noFinancialMutation','noGame','offline'}}
DENIAL={'localProfileDenied','directLaunchDenied','noSidecarMaterialized','freshWebviewProfile','noSeparateNativeWindow','ledgerPreserved'}
ACHIEVEMENT={'actualLocalUnlock','separateTopmostNoActivateWindow','ownedForegroundUnchanged','nativeMouseActivateRejected','timeout','noDuplicateRecross','durableUnlock','sqliteIntegrity'}

def keys(value, expected, label):
    need(type(value) is dict and set(value)==set(expected),'Invalid '+label+' fields')
def equal(a,b):
    # JSON equality preserves exact primitive types (bool != int).
    return json.dumps(a,sort_keys=True,ensure_ascii=True,allow_nan=False,separators=(',',':')) == json.dumps(b,sort_keys=True,ensure_ascii=True,allow_nan=False,separators=(',',':'))
def integer(v,lo,hi):
    return type(v) is int and lo<=v<=hi
def number(v,lo,hi):
    return type(v) in (int,float) and math.isfinite(v) and lo<=v<=hi
def vector(v,n,fn):
    return type(v) is list and len(v)==n and all(fn(x) for x in v)
def all_true(v,expected,label):
    keys(v,expected,label)
    need(all(x is True for x in v.values()),'Failed '+label)
def rect(v):
    return vector(v,4,lambda x:integer(x,-100000,100000)) and v[0]<v[2] and v[1]<v[3]
def dimensions(g):
    need(rect(g['rect']) and vector(g['size'],2,lambda x:integer(x,1,100000)) and g['size']==[g['rect'][2]-g['rect'][0],g['rect'][3]-g['rect'][1]],'Invalid widget rect/size')
    need(rect(g['monitor']) and rect(g['workArea']) and integer(g['dpi'],1,960) and integer(g['monitorFlags'],0,0xffffffff) and integer(g['style'],0,0xffffffff) and not g['style']&0x40000 and integer(g['extendedStyle'],0,0xffffffff),'Invalid fixed widget monitor/DPI/styles')
def geometry(g,zoom=None):
    keys(g,GEOMETRY if zoom is None else GEOMETRY|{'elapsedMs'},'widget geometry')
    dimensions(g)
    if zoom is not None:
        expected=[round(340*zoom*g['dpi']/96),round(230*zoom*g['dpi']/96)]
        need(integer(g['elapsedMs'],0,120000) and all(abs(a-b)<=1 for a,b in zip(g['size'],expected)),'Fixed widget zoom differs')
def same_context(a,b,styles=True,origin=True):
    attrs=['dpi','monitor','workArea','monitorFlags']
    if styles:attrs+=['style','extendedStyle']
    return all(equal(a[k],b[k]) for k in attrs) and (not origin or a['rect'][:2]==b['rect'][:2])
def validate_external(p,original=False):
    expected={'before','requested','setWindowPosResult','flags','callElapsedMs','samples','after','outcome','elapsedMs','final','finalOutcome'}
    if original:expected.add('firstVisibleToCallMs')
    keys(p,expected,'external widget probe')
    before=p['before'];geometry(before)
    need(all(abs(a-b)<=1 for a,b in zip(before['size'],[round(340*before['dpi']/96),round(230*before['dpi']/96)])),'Prior fixed widget size differs')
    need(p['setWindowPosResult'] is True and integer(p['flags'],22,22) and integer(p['callElapsedMs'],0,120000) and vector(p['requested'],2,lambda x:integer(x,1,100000)) and p['requested']==[before['size'][0]+40,before['size'][1]+20],'External probe call differs')
    if original:need(integer(p['firstVisibleToCallMs'],0,120000),'Invalid original visibility time')
    samples=p['samples'];need(type(samples) is list and len(samples)==5,'Missing five external samples')
    elapsed=-1
    for sample,t in zip(samples,(0,100,400,1000,2000)):
        keys(sample,{'targetMs','elapsedMs','geometry'},'external sample')
        need(integer(sample['targetMs'],t,t) and integer(sample['elapsedMs'],max(0,t-2),2250) and sample['elapsedMs']>=elapsed,'External sample timing differs')
        if t in (400,2000):need(sample['elapsedMs']<=t+250,'External sample observation outside threshold')
        elapsed=sample['elapsedMs'];geometry(sample['geometry'])
        need(same_context(before,sample['geometry']),'External sample changed monitor/DPI/position/style')
    need(equal(p['after'],samples[2]['geometry']) and equal(p['final'],samples[4]['geometry']),'Probe results not linked to samples')
    for state,outcome in (('after','outcome'),('final','finalOutcome')):
        size=p[state]['size'];expected='retained' if size==before['size'] else 'enlarged' if size==p['requested'] else None
        need(expected is not None and p[outcome]==expected,'External probe outcome differs from dimensions')
    need(integer(p['elapsedMs'],max(0,samples[2]['elapsedMs']+p['callElapsedMs']-2),120000),'External aggregate timing differs')
def verify_pair(a,b):
    need(equal(a['before']['size'],b['before']['size']) and same_context(a['before'],b['before'],origin=False),'Same-host initial context differs')
    for state,outcome in (('after','outcome'),('final','finalOutcome')):
        need(a[outcome]==b[outcome] and equal(a[state]['size'],b[state]['size']) and equal(a[state]['style'],b[state]['style']) and equal(a[state]['extendedStyle'],b[state]['extendedStyle']),'Same-host outcome/styles differ')
def validate_fixture(v,context,phase):
    expected={'close_to_tray','cloud_disabled','game_hotkey','ui_fx_enabled','widgets','gameProcessKind','schema'}
    if context=='postGame':expected.add('game_widgets')
    if phase!='beforeProbe':expected.add('syntheticProbeAlive')
    keys(v,expected,'original fixture context')
    need(v['close_to_tray']=='0' and v['cloud_disabled']=='1' and v['game_hotkey']=='' and v['ui_fx_enabled']=='0' and integer(v['schema'],21,21),'Original synthetic fixture flags differ')
    need(v['gameProcessKind']==('synthetic-ping' if context=='postGame' else 'fixture-disabled'),'Original game context differs')
    if context=='postGame':need(v['game_widgets']=='1','Missing synthetic game widgets')
    if phase!='beforeProbe':need(v['syntheticProbeAlive'] is False,'Unexpected active synthetic process')
    widgets=v['widgets'];need(type(widgets) is list and len(widgets)==2,'Original fixture widget count differs')
    for i,w in enumerate(widgets):
        keys(w,{'enabled','pinned','passthrough','opacity','zoom','background','outline','blur','size','position'},'original fixture widget')
        need(all(w[k] is True for k in ('enabled','pinned','background','outline')) and w['passthrough'] is (i==0) and integer(w['opacity'],245,245) and number(w['zoom'],1,1) and w['blur'] is None,'Original fixture widget preference differs')
        expected_size=[340,180] if context=='postGame' and i==0 else [340,230]
        need(vector(w['size'],2,lambda x:number(x,1,10000)) and w['size']==expected_size,'Original fixture logical dimensions differ')
        need((w['position'] is None if context=='initial' else vector(w['position'],2,lambda x:number(x,-100000,100000))),'Original fixture position differs')
def native_measurements(v):
    for mode in NATIVE_MEASUREMENTS:
        item=v[mode];tray=mode=='tray_background'
        keys(item,{'working_set_mib','idle_cpu_total_percent'} if tray else {'working_set_mib','idle_cpu_total_percent','idle_cpu_one_core_percent','first_windows_ms','windows'},'native measurement '+mode)
        need(number(item['working_set_mib'],0,1e6) and number(item['idle_cpu_total_percent'],0,1e6),'Invalid native resource measurement')
        if not tray:
            windows=['NEXORA'] if mode=='single_window' else ['NEXORA','NEXORA · Баланс','NEXORA · Цели']
            need(type(item['windows']) is list and len(item['windows'])==len(windows) and set(item['windows'])==set(windows) and integer(item['first_windows_ms'],0,120000) and number(item['idle_cpu_one_core_percent'],0,1e6),'Native window/resource measurement differs')
def host_fields(r):
    need(r['desktopMode']=='hosted-interactive-default' and r['explorerTrayPresent'] is True,'Hosted interactive desktop proof missing')
def validate_reports(b,reports,composition_valid):
    need(hx(b.controller_sha,40) and b.controller_sha not in (SOURCE,QA),'Separate controller identity required')
    keys(reports,{x for x in EVIDENCE_NAMES if x.endswith('.json')},'native report set')
    identity=b.identity();ident=set(identity)
    for name in ('installer-smoke.json','rc2-copy-probe.json','stable-user-native-report.json','native-navigation-alpha.json','achievement-native.json'):
        need(all(reports[name].get(k)==v for k,v in identity.items()),'Source/tree/controller mismatch in '+name)
    candidate=b.files['Nexora.exe'];setup=b.files[SETUP]
    need(hx(candidate,64) and hx(setup,64),'Protected report binary identity missing')
    inst=reports['installer-smoke.json'];diag=reports['installer-diagnostics.json']
    keys(inst,INSTALL_GATES|NATIVE_MEASUREMENTS|{'sqlite_schema'}|HOST_FIELDS|INSTALL_SHARED|ident,'installer smoke')
    keys(diag,HOST_FIELDS|INSTALL_SHARED,'installer diagnostics')
    need(all(inst[k]=='passed' for k in INSTALL_GATES) and integer(inst['sqlite_schema'],21,21),'Missing installer/migration gate')
    host_fields(inst);host_fields(diag);native_measurements(inst)
    need(all(equal(inst[k],diag[k]) for k in HOST_FIELDS|INSTALL_SHARED),'Installer smoke/diagnostics crosslink differs')
    pair=inst['widgetGeometryPair'];keys(pair,{'seedSha256','cases','pairedExternalOutcome','allPassed'},'widget pair')
    need(pair['allPassed'] is True and hx(pair['seedSha256'],64),'Missing paired seed/success proof')
    cases=pair['cases'];keys(cases,{'prior','candidate'},'paired cases')
    for label,binary in (('prior',PRIOR_APP),('candidate',candidate)):
        case=cases[label];keys(case,{'binarySha256','firstWindowsMs','externalProbe','widget-zoom-130','widget-zoom-100','supportedZoomPassed'},'paired '+label)
        need(case['binarySha256']==binary and case['supportedZoomPassed'] is True and integer(case['firstWindowsMs'],0,120000),'Paired binary/zoom proof differs')
        validate_external(case['externalProbe'])
        for zoomname,scale in (('widget-zoom-130',1.3),('widget-zoom-100',1.0)):
            z=case[zoomname];geometry(z,scale)
            need(same_context(case['externalProbe']['before'],z,styles=False),'Supported zoom changed context')
    verify_pair(cases['prior']['externalProbe'],cases['candidate']['externalProbe'])
    need(pair['pairedExternalOutcome']==cases['prior']['externalProbe']['outcome'],'Paired result summary differs')
    seq=inst['priorOriginalSequence'];keys(seq,NATIVE_MEASUREMENTS|{'schema','binarySha256'},'prior original sequence')
    need(integer(seq['schema'],21,21) and seq['binarySha256']==PRIOR_APP,'Exact signed prior sequence differs');native_measurements(seq)
    p,c=inst['priorOriginalExternalProbes'],inst['originalExternalProbes']
    need(type(p) is list and type(c) is list and len(p)==len(c)==2,'Original probe pair missing')
    for prior,cur,ctx,measurement in zip(p,c,('initial','postGame'),('with_widgets','repeat_with_widgets')):
        for item,measurements in ((prior,seq),(cur,inst)):
            keys(item,{'context','firstWindowsMs','beforeLaunch','beforeProbe','afterProbe','probe'},'original probe')
            need(item['context']==ctx and integer(item['firstWindowsMs'],0,120000) and item['firstWindowsMs']==measurements[measurement]['first_windows_ms'],'Original context/startup crosslink differs')
            for phase in ('beforeLaunch','beforeProbe','afterProbe'):validate_fixture(item[phase],ctx,phase)
            validate_external(item['probe'],original=True)
        for phase in ('beforeLaunch','beforeProbe','afterProbe'):need(equal(prior[phase],cur[phase]),'Original synthetic context differs')
        verify_pair(prior['probe'],cur['probe'])
    version_pair=inst['installerVersionPair'];pe=reports['installer-pe-version.json']
    keys(version_pair,{'prior','candidate'},'installed versions');keys(pe,{'prior','candidate'},'installer PE versions')
    for label,version,setup_hash,app_hash in (('prior','1.0.0-rc.2',PRIOR_SETUP,PRIOR_APP),('candidate',VERSION,setup,candidate)):
        original=version_pair[label];entry=pe[label]
        keys(original,{'displayVersion','registryViews','setupSha256','installedBinarySha256'},'installed '+label)
        keys(entry,{'semantic','raw_length','trailing_ascii_spaces','numeric_file','numeric_product','setup_sha256','installed_display_version','installed_binary_sha256','registry_views'},'PE '+label)
        need(entry['semantic']==entry['installed_display_version']==original['displayVersion']==version and entry['numeric_file']==entry['numeric_product']=='1.0.0.0','Actual semantic/numeric installed version differs')
        need(integer(entry['trailing_ascii_spaces'],0,64-len(version)) and integer(entry['raw_length'],len(version),64) and entry['raw_length']==len(version)+entry['trailing_ascii_spaces'],'PE ASCII padding length differs')
        need(entry['setup_sha256']==original['setupSha256']==setup_hash and entry['installed_binary_sha256']==original['installedBinarySha256']==app_hash,'Installer binary hash differs')
        registry=entry['registry_views'];need(type(registry) is list and 1<=len(registry)<=2 and all(type(x) is int and x in (0x100,0x200) for x in registry) and len(set(registry))==len(registry) and equal(registry,original['registryViews']),'Installer registry views differ')
    mig=reports['rc2-copy-probe.json'];keys(mig,ident|{'schema','prior','candidate','prior_version','candidate_version','updater_versions','actual_prior_probe','actual_unsigned_candidate_probe','source_db_and_media_untouched','signed_apply_verified'},'migration')
    expected_updaters={label:{x:version for x in ('update.exe','update-recovery.exe')} for label,version in (('prior','1.0.0-rc.2'),('candidate',VERSION))}
    need(integer(mig['schema'],21,21) and mig['prior']==PRIOR_APP and mig['candidate']==candidate and mig['prior_version']=='1.0.0-rc.2' and mig['candidate_version']==VERSION and equal(mig['updater_versions'],expected_updaters),'Migration source/version identities differ')
    need(all(mig[x] is True for x in ('actual_prior_probe','actual_unsigned_candidate_probe','source_db_and_media_untouched')) and mig['signed_apply_verified'] is False,'Incomplete unsigned migration proof')
    native=reports['stable-user-native-report.json'];keys(native,ident|HOST_FIELDS|{'schema','binarySha256','checks','visualComposition','allPassed'},'stable native')
    host_fields(native);need(integer(native['schema'],1,1) and native['binarySha256']==candidate and native['allPassed'] is True,'Stable native source/success differs')
    keys(native['checks'],MODES,'stable modes')
    for mode,checks in MODES.items():
        proof=native['checks'][mode];keys(proof,{'scenario','cleanNativeExit','dbIntegrity','noCloudIdentity','freshWebviewProfile','legacyBackupVerified'},'stable mode '+mode)
        all_true(proof['scenario'],checks,'stable scenario '+mode)
        need(all(proof[k] is True for k in ('cleanNativeExit','dbIntegrity','noCloudIdentity','freshWebviewProfile')) and proof['legacyBackupVerified'] is (mode=='upgrade'),'Stable mode integrity/upgrade evidence differs')
    visual=reports['visual/metrics.json']
    need(equal(native['visualComposition'],visual) and composition_valid(visual) is True,'Visual composition report differs or fails pinned semantic gate')
    nav=reports['native-navigation-alpha.json'];keys(nav,ident|{'appVersion','buildRevision','windowAlpha','bottom','sidebar'},'navigation')
    need(nav['appVersion']==VERSION and nav['buildRevision']==SOURCE[:12] and number(nav['windowAlpha'],.65,.65),'Actual app revision/opacity differs')
    for label,selector in (('bottom','.bottom-nav'),('sidebar','.sidebar')):
        surf=nav[label];keys(surf,{'selector','alpha','dpr','opticalHost','backdropFilter'},'navigation '+label)
        need(surf['selector']==selector and vector(surf['alpha'],9,lambda x:integer(x,160,223)) and number(surf['dpr'],0.01,100) and surf['opticalHost'] is False and surf['backdropFilter']=='none','Native navigation alpha proof incomplete')
    denial=reports['vexora-denial.json'];keys(denial,HOST_FIELDS|{'bundled','standaloneHandoffRequested','checks'},'VEXORA denial')
    host_fields(denial);need(denial['bundled'] is True and denial['standaloneHandoffRequested'] is False,'VEXORA bundled/standalone scope differs')
    checks=denial['checks'];keys(checks,{'fresh-nexora-startup','entitlement-denied-local'},'VEXORA scopes')
    all_true(checks['fresh-nexora-startup'],{'normalWindowAndExit'},'VEXORA startup')
    all_true(checks['entitlement-denied-local'],DENIAL,'VEXORA local denial')
    achievement=reports['achievement-native.json'];keys(achievement,ident|HOST_FIELDS|{'binarySha256','physicalGame','hardwareBlur','checks'},'achievement')
    host_fields(achievement);need(achievement['binarySha256']==candidate and achievement['physicalGame'] is False and achievement['hardwareBlur'] is False,'Achievement binary/scope differs')
    all_true(achievement['checks'],ACHIEVEMENT,'achievement lifecycle')
    need(equal(reports['exact-prior-proof.json'],PRIOR_PROOF),'Frozen signed RC2 prior proof differs')

def png_header(raw):
    # Do not claim independent pixel-metric recomputation. Verify PNG member
    # identity shape, first IHDR length/magic/CRC and bounded dimensions.
    if len(raw)<33 or raw[:8]!=b'\x89PNG\r\n\x1a\n' or raw[8:16]!=b'\x00\x00\x00\rIHDR':return False
    width,height=struct.unpack_from('>II',raw,16)
    return 1<=width<=8192 and 1<=height<=8192 and zlib.crc32(raw[12:29])==struct.unpack_from('>I',raw,29)[0]

def exact_visual_validator(b):
    name='packaging/native_main_visual.py';path=b.candidate/name;raw=canonical(b.candidate,SOURCE,name)
    need(git_blob(raw)=='291c60c2cdb13667aa25bb68133301cf3e1a18fe' and sha(raw)=='33f7bdd76dd27bae951fbc4fcf34c9d43b91fb74b448df50a3fe1696b3acf745' and matching_bytes(path,disk(path,1_000_000),raw),'Exact visual proof helper differs')
    namespace={'__name__':'nexora_pinned_native_main_visual','__file__':str(path)}
    exec(compile(raw,str(path),'exec'),namespace)
    return namespace['composition_proof_valid']


def bounded_tree(root,expected):
    seen=set();clean_path(root);need(root.is_dir(),'Missing bounded result directory')
    for d,dirs,files in os.walk(root,followlinks=False):
        for name in dirs:
            p=clean_path(Path(d)/name)
            need(any(x.startswith(p.relative_to(root).as_posix()+'/') for x in expected),'Unexpected result directory')
        for name in files:
            p=clean_path(Path(d)/name);need(p.is_file(),'Nonregular result file')
            seen.add(p.relative_to(root).as_posix())
    need(seen==set(expected),'Missing or unexpected bounded result paths')
    return {name:disk(root/name,8_000_000 if name.endswith('.png') else 1_000_000) for name in sorted(seen)}

def native_proof(b,raw):
    reports={name:load_json(content) for name,content in raw.items() if name.endswith('.json')}
    validate_reports(b,reports,exact_visual_validator(b))
    need(all(png_header(content) for name,content in raw.items() if name.endswith('.png')),'Invalid bounded screenshot PNG header')
    data=inspect_package(b)
    return {**b.identity(),'version':VERSION,'source_qa_sha':QA,'hashes':data,'approved_build':b.build,'evidence_sha256':{name:sha(content) for name,content in raw.items()},'native_qa':True,'signed':False,'published':False,'production_deployed':False,'real_google':False,'physical_game':False,'hardware_blur':False}

def finalize(b):
    raw=bounded_tree(b.evidence,EVIDENCE_NAMES)
    proof=native_proof(b,raw)
    with (b.evidence/'native-rc3-proof.json').open('x',encoding='utf-8',newline='\n') as out:json.dump(proof,out,indent=2);out.write('\n')

BROWSER=['achievement-notice-smoke','main-window-status-smoke','navigation-glass-smoke','assistant-layout-smoke','manual-sync-ui-smoke','identity-cosmetics-smoke','owner-admin-smoke','vexora-entitlement-smoke','about-site-smoke','static-identity-smoke','farm-jobs-smoke','friendly-workspace-smoke']
EXTRA={'source-gates.json','native-lease-test.log','build-attestation.json','verified-source-sidecar.json'}
NATIVE_WITH_PROOF=EVIDENCE_NAMES|{'native-rc3-proof.json'}

def source_gates(b):
    folder=Path(os.environ['RUNNER_TEMP'])/'rc3-native-source-gates'
    raw=bounded_tree(folder,{'source-gates.json','native-lease-test.log'})
    expected={'schema':1,**b.identity(),'ui_and_rust':True,'apps_script_and_worker':True,'release_control_contracts':True,'browser_regressions':BROWSER,'native_test_only_accepted_lease_and_revocation':True,'real_google':False,'production_deployed':False}
    need(equal(load_json(raw['source-gates.json']),expected),'Actual source gate receipt differs')
    log=raw['native-lease-test.log'].decode('utf-8-sig')
    need(re.search(r'(?m)^running 1 test\s*$',log) is not None and '1 passed; 0 failed' in log,'Actual synthetic native lease log differs')
    return raw

def frozen_evidence(b,verify=False):
    expected=NATIVE_WITH_PROOF|EXTRA if verify else NATIVE_WITH_PROOF
    raw=bounded_tree(b.evidence,expected)
    native=load_json(raw['native-rc3-proof.json'])
    need(equal(native,native_proof(b,{name:raw[name] for name in EVIDENCE_NAMES})),'Native proof changed after semantic validation')
    extra=source_gates(b)
    for n,expected_hash in (('build-attestation.json',b.build['attestation_sha256']),('verified-source-sidecar.json',b.build['sidecar_proof_sha256'])):
        data=disk(b.package.parent/n,1_000_000);need(sha(data)==expected_hash,'Build receipt/side proof changed before freeze')
        (receipt_fields if n=='build-attestation.json' else side_fields)(load_json(data))
        extra[n]=data
    if verify:
        need(all(raw[n]==data for n,data in extra.items()),'Copied source evidence differs')
    else:
        for n,data in extra.items():
            with (b.evidence/n).open('xb') as f:f.write(data)
        raw.update(extra)
    return raw,native

def unsigned_summary(b,raw,native):
    runid=os.environ.get('GITHUB_RUN_ID','')
    need(re.fullmatch(r'[1-9][0-9]{0,15}',runid) is not None,'Missing actual native test run ID')
    tree=git(b.controller,'rev-parse','HEAD^{tree}').decode().strip()
    need(hx(tree,40),'Missing actual native test controller tree')
    return {'schema':1,'version':VERSION,'source_sha':SOURCE,'source_tree':TREE,
        'controller_sha':b.controller_sha,'controller_tree':tree,'test_run':int(runid),'test_attempt':1,
        'source_qa_sha':QA,'approved_build':b.build,'build_run':b.build['run'],
        'build_attestation_sha256':b.build['attestation_sha256'],'source_sidecar_proof_sha256':SIDE_PROOF,
        'vexora_source_run':51820613020,'vexora_sha256':SIDE_SHA,
        'candidate':native['hashes'],'native_proof_sha256':sha(raw['native-rc3-proof.json']),
        'evidence_sha256':{name:sha(data) for name,data in sorted(raw.items())},
        'ui_and_rust':True,'apps_script_and_worker':True,'browser_regressions':True,
        'native_test_only_accepted_lease_and_revocation':True,'native_qa':True,
        'cloud_desktop_oauth_configured':True,'real_google_authorized_packaged_lifecycle':False,
        'signed':False,'published':False,'production_deployed':False,'physical_game':False,'hardware_blur':False}

def freeze(b):
    root=clean_path(b.evidence.parent);need({x.name for x in root.iterdir()}=={'evidence'},'Unexpected freeze output root')
    raw,native=frozen_evidence(b);output=root/'unsigned';output.mkdir(exist_ok=False)
    for name in NAMES:
        data=disk(b.package/name,250_000_000);pin=native['hashes'][name]
        need(len(data)==pin['size'] and sha(data)==pin['sha256'],'Source distribution differs before copy')
        with (output/name).open('xb') as f:f.write(data)
    proof=unsigned_summary(b,raw,native)
    with (root/'unsigned-proof.json').open('x',encoding='utf-8',newline='\n') as f:json.dump(proof,f,indent=2);f.write('\n')
    verify_frozen(b)

def verify_frozen(b):
    root=clean_path(b.evidence.parent)
    need({p.name for p in root.iterdir()}=={'evidence','unsigned','unsigned-proof.json'},'Unexpected frozen result members')
    raw,native=frozen_evidence(b,verify=True)
    output=clean_path(root/'unsigned');need({p.name for p in output.iterdir()}==set(NAMES),'Unexpected copied package members')
    for name,pin in native['hashes'].items():
        data=disk(output/name,250_000_000)
        need(len(data)==pin['size'] and sha(data)==pin['sha256'],'Copied package changed before upload')
    proof=load_json(disk(root/'unsigned-proof.json',1_000_000))
    need(equal(proof,unsigned_summary(b,raw,native)),'Frozen unsigned summary or evidence changed')

def main():
    a=argparse.ArgumentParser();a.add_argument('command',choices=['materialize','verify','finalize','freeze','verify-frozen']);a.add_argument('--candidate',type=Path,required=True);x=a.parse_args()
    b=guard(x.candidate,materialized=x.command!='materialize',inspect=True)
    if x.command=='materialize':
        originals,overlay=validate_harness(b,False)
        for path,raw,actual in originals:
            if actual!=raw:path.write_bytes(raw)
        for path,raw in overlay:
            with path.open('xb') as f:f.write(raw)
        validate_harness(b,True)
    elif x.command=='finalize':finalize(b)
    elif x.command=='freeze':freeze(b)
    elif x.command=='verify-frozen':verify_frozen(b)
    print('Exact protected native QA inputs verified; no release action.')
if __name__=='__main__':main()

