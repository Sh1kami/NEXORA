"""Inactive RC5 protected unsigned build-only proposal."""
from __future__ import annotations
import argparse,hashlib,io,json,os,re,stat,struct,subprocess,types,zipfile,tempfile,sys
from pathlib import Path
ROOT=Path(__file__).absolute().parents[1]
REPO="Sh1kami/NEXORA"
SOURCE='6699a99e25f2aacb98e293d3efe3298ba28c7ed4'
TREE='72fe591ac4178f3b4308270cb3d1be96ab87e1d1'
SOURCE_PARENT='47fa0a85dbcc084f2f77162e9a85317a3235899a'
SOURCE_GRANDPARENT='7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf'
PARENT='946456f222b4528b1b501381144bd083bf947ada'
PARENT_TREE='f175f012a0ab574f0cb949799774daa21b08d151'
WORKFLOW='.github/workflows/rc5-protected-oauth-build.yml'
MARKER='packaging/rc5-protected-build-review.json'
SELF='packaging/rc5_protected_build.py'
PATHS={WORKFLOW,MARKER,SELF}
VERSION="1.0.0-rc.5"
RAW=("Nexora.exe","update.exe","update-recovery.exe","Nexora-Setup.exe",f"NEXORA-Portable-{VERSION}.zip")
SIDE_SHA="4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c"
SIDE_PROOF="b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692"
SIDE_SIZE=52503275
EXPECTED_MARKER=json.loads('{"candidate_parent":"47fa0a85dbcc084f2f77162e9a85317a3235899a","candidate_source":"6699a99e25f2aacb98e293d3efe3298ba28c7ed4","candidate_tree":"72fe591ac4178f3b4308270cb3d1be96ab87e1d1","controller_parent":"946456f222b4528b1b501381144bd083bf947ada","controller_parent_tree":"f175f012a0ab574f0cb949799774daa21b08d151","environment":"rc2-oauth-build","environment_id":"32141185824","native_test_approved":false,"oauth_build_approved":false,"production_release_authorized":false,"publish_approved":false,"purpose":"RC5_PROTECTED_UNSIGNED_OAUTH_BUILD_ONLY","rehearsal_approved":false,"schema":1,"sidecar":{"run":51820613020,"sha256":"4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c","size":52503275,"source_proof_sha256":"b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692","source_qa":"595f272bbced8b30e4cf7046819112831e5b2815"},"sign_approved":false,"source_check":{"archive_bytes":1032,"archive_sha256":"431276af5071fcdf0c0acd45f89210dda6c5c9c3c1d78c122375522964e063ec","artifact_id":18002824719,"attempt":1,"controller_sha":"946456f222b4528b1b501381144bd083bf947ada","controller_tree":"f175f012a0ab574f0cb949799774daa21b08d151","job":161352900354,"report_sha256":"de7f92739bad462148f8a62cb4985a2a708b999a2f72418a6ea547b1f391a60d","run":52179375762,"workflow":470827544},"version":"1.0.0-rc.5"}')
ACTIVE_MARKER_SHA='d9590dc4ce26d8c194b932f7799f1ab69f8693d69eceba81b1f95cd5cd1f46fa'
CHECK_REPORT=json.loads('{"schema":1,"scope":"ordinary-windows-source-check-only","controller_sha":"946456f222b4528b1b501381144bd083bf947ada","run_id":52179375762,"run_attempt":1,"source_commit":"6699a99e25f2aacb98e293d3efe3298ba28c7ed4","source_tree":"72fe591ac4178f3b4308270cb3d1be96ab87e1d1","version":"1.0.0-rc.5","compiled_windows_debug":true,"frontend_check_and_build":true,"frontend_tests_passed":["cloud-session.test.mjs","friendly-actions.test.mjs","identity-cosmetics.test.mjs","manual-sync.test.mjs","service-monitor.test.mjs"],"all_targets_passed":true,"tests_passed":["desktop::google_drive::successful_initial_identity_does_not_depend_on_a_second_refresh","desktop::google_drive::refresh_failures_do_not_confuse_outage_with_revoked_grant","desktop::google_drive::google_callback_requires_the_same_state_and_expected_path","desktop::google_drive::cancelled_google_attempt_does_not_start_oauth_or_cancel_next_attempt","desktop::media::cloud_session_failures_do_not_claim_authentication","desktop::media::unverified_session_preserves_local_data_and_staged_profile","local_reset_restart::tests::restart_requires_regular_marker_at_expected_name","local_reset_restart::tests::ordinary_and_tray_launches_never_wait","local_reset_restart::tests::only_exact_valid_restart_arguments_are_accepted","cloud_profile::session_authenticates_exact_google_owner_before_discovery"],"binary_tests_passed":["desktop::google_drive::successful_initial_identity_does_not_depend_on_a_second_refresh","desktop::google_drive::refresh_failures_do_not_confuse_outage_with_revoked_grant","desktop::google_drive::google_callback_requires_the_same_state_and_expected_path","desktop::google_drive::cancelled_google_attempt_does_not_start_oauth_or_cancel_next_attempt","desktop::media::cloud_session_failures_do_not_claim_authentication","desktop::media::unverified_session_preserves_local_data_and_staged_profile","local_reset_restart::tests::restart_requires_regular_marker_at_expected_name","local_reset_restart::tests::ordinary_and_tray_launches_never_wait","local_reset_restart::tests::only_exact_valid_restart_arguments_are_accepted"],"library_tests_passed":["cloud_profile::session_authenticates_exact_google_owner_before_discovery"],"packaged_relaunch_verified":false,"real_google":false,"debug_exe_size":35121152,"debug_exe_sha256":"34f509809a73bec64ad6158ae7fea8440dc33a22e0f7bdadc3a258a21ab9c099","oauth_configured":false,"signing_performed":false,"distribution_package_created":false,"published":false}')
CHECK_STEPS=tuple(tuple(item) for item in json.loads('[[1,"Set up job"],[2,"Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262"],[3,"Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065"],[4,"Validate exact approved Windows-check-only main controller"],[5,"Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262"],[6,"Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020"],[7,"Verify immutable source, parent, metadata and locked toolchain"],[8,"Locked frontend check, unit tests and production UI build"],[9,"Windows compile, all-targets and exact synthetic auth/reset tests"],[10,"Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02"],[17,"Post Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020"],[18,"Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262"],[19,"Post Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065"],[20,"Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262"],[21,"Complete job"]]'))
def need(ok,msg):
    if not ok:raise ValueError(msg)
def sha(raw):return hashlib.sha256(raw).hexdigest()
def blob_sha(raw):return hashlib.sha1(b"blob "+str(len(raw)).encode("ascii")+b"\0"+raw).hexdigest()

def git(repo,*args):
    p=subprocess.run(["git","-C",str(repo),*args],stdout=subprocess.PIPE,
                     stderr=subprocess.DEVNULL,check=True,timeout=30)
    need(len(p.stdout)<2_000_000,"Unexpected Git output")
    return p.stdout

def canonical_module(root,head,path,blob=None):
    raw=git(root,"show",f"{head}:{path}")
    need(0<len(raw)<=65536,"Trusted module exceeds bound")
    target=root/path
    ordinary(target.parent,"dir")
    info=target.lstat()
    need(stat.S_ISREG(info.st_mode) and not stat.S_ISLNK(info.st_mode)
         and not getattr(info,"st_file_attributes",0)&0x400
         and target.resolve(strict=True).is_relative_to(root.resolve(strict=True))
         and 0<info.st_size<=131072,"Unsafe trusted module")
    work=target.read_bytes()
    need(work==raw or (b"\r" not in raw and work==raw.replace(b"\n",b"\r\n")),
         "Module differs from committed bytes")
    need(blob is None or blob_sha(raw)==blob,"Original trusted helper differs")
    module=types.ModuleType(path.rsplit("/",1)[-1][:-3]);module.__file__=str(target)
    exec(compile(raw,module.__file__,"exec"),module.__dict__)
    return module

def is_provisional_inno(data):
    # Same structural RC2 PE bootstrap predicate, WITHOUT claiming new
    # exact Setup bytes independently approved. Later phase pins hash+size.
    try:
        if data[:2]!=b"MZ":return False
        pe=struct.unpack_from("<I",data,0x3c)[0]
        if pe<0x40 or data[pe:pe+4]!=b"PE\0\0":return False
        machine,sections=struct.unpack_from("<HH",data,pe+4)
        opt,chars=struct.unpack_from("<HH",data,pe+20)
        magic=struct.unpack_from("<H",data,pe+24)[0]
        return (machine,sections,opt,chars,magic)==(0x14c,11,224,0x102,0x10b)
    except (struct.error,IndexError):return False

def ordinary(path, kind):
    info=path.lstat()
    need(not stat.S_ISLNK(info.st_mode) and not getattr(info,"st_file_attributes",0)&0x400
         and (stat.S_ISDIR(info.st_mode) if kind=="dir" else stat.S_ISREG(info.st_mode)),
         "Unsafe output file or directory")

def read(path,limit):
    ordinary(path,"file");size=path.stat().st_size
    need(0<size<=limit,"Raw package exceeds bounds")
    raw=path.read_bytes()
    need(len(raw)==size,"File length changed while reading")
    return raw

def verify_distribution(dist,old):
    ordinary(dist,"dir")
    need(set(path.name for path in dist.iterdir())==set(RAW)|{"SHA256SUMS.txt"},
         "Unexpected distribution members")
    files={name:read(dist/name,250_000_000 if name in RAW[-2:] else 120_000_000)
           for name in RAW}
    need(all(old.is_pe(files[name]) for name in RAW[:3]),"App/updater is not AMD64 PE32+")
    need(files["update.exe"]==files["update-recovery.exe"],"Recovery updater bytes differ")
    old.extract_sidecar(files["Nexora.exe"],SIDE_SHA,SIDE_SIZE)
    need(is_provisional_inno(files["Nexora-Setup.exe"]),"Unexpected Inno installer structure")
    with zipfile.ZipFile(io.BytesIO(files[RAW[-1]])) as z:
        entries=z.infolist()
        need(len(entries)==3 and set(i.filename for i in entries)==set(RAW[:3]),
             "Portable ZIP member set differs")
        for i in entries:
            need(not i.is_dir() and not i.flag_bits&1 and
                 stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and
                 i.file_size==len(files[i.filename]) and z.read(i)==files[i.filename],
                 "Portable ZIP member bytes differ")
    # Actual reviewed build script emits exact ordered five hash rows, ASCII
    # line endings may be LF or Windows CRLF.
    expected="".join(f"{sha(files[name])}  {name}\n" for name in RAW).encode("ascii")
    summary=read(dist/"SHA256SUMS.txt",4096)
    need(summary in (expected,expected.replace(b"\n",b"\r\n")),
         "Build checksum list differs from actual bytes")
    return files


def canonical(m):return (json.dumps(m,sort_keys=True,indent=2)+'\n').encode()
def validate_marker(raw,expected_hash):
    need(expected_hash==ACTIVE_MARKER_SHA and sha(raw)==expected_hash and raw==canonical(dict(EXPECTED_MARKER,oauth_build_approved=True)),"Exact active build-only scope differs")
def context(root,approved,marker_hash,phase):
    need(os.name=="nt" and __debug__ and sys.dont_write_bytecode,"Hosted Windows only")
    env={"GITHUB_ACTIONS":"true","RUNNER_ENVIRONMENT":"github-hosted","GITHUB_REPOSITORY":REPO,"GITHUB_REPOSITORY_ID":"1493284579","GITHUB_REF":"refs/heads/main","GITHUB_REF_TYPE":"branch","GITHUB_EVENT_NAME":"workflow_dispatch","GITHUB_WORKFLOW_REF":REPO+"/"+WORKFLOW+"@refs/heads/main","GITHUB_SHA":approved,"GITHUB_WORKFLOW_SHA":approved,"GITHUB_RUN_ATTEMPT":"1"}
    need(re.fullmatch("[a-f0-9]{40}",approved) and all(os.environ.get(k)==v for k,v in env.items()),"Exact reviewed execution context differs")
    need(not any(os.environ.get(k) for k in ("NEXORA_GOOGLE_CLIENT_ID","NEXORA_GOOGLE_DESKTOP_SECRET","NEXORA_UPDATE_SIGNING_KEY","GITHUB_TOKEN","ACTIONS_RUNTIME_TOKEN","ACTIONS_ID_TOKEN_REQUEST_TOKEN")) and bool(os.environ.get("GH_TOKEN"))==(phase=="fetch"),"Unexpected credential")
    ordinary(root,"dir");need(root.resolve(strict=True)==root and git(root,"rev-parse","HEAD").decode().strip()==approved,"Wrong controller checkout")
    need(git(root,"rev-list","--parents","-n","1","HEAD").decode().split()==[approved,PARENT] and git(root,"rev-parse",PARENT+"^{tree}").decode().strip()==PARENT_TREE,"Wrong reviewed parent")
    need(sorted(git(root,"diff","--name-status",PARENT,approved).decode().splitlines())==sorted("A\t"+p for p in PATHS),"Controller changes outside exact three-path scope")
    need(not git(root,"status","--porcelain","--untracked-files=no").strip(),"Tracked controller modified")
    untracked=set(git(root,"status","--porcelain","--untracked-files=normal").decode().splitlines())
    allowed=set() if phase=="fetch" else {"?? candidate-src/","?? oauth-build-completed.json"}|({"?? build-transfer/"} if phase=="verify" else set())
    need(untracked.issubset(allowed),"Unexpected controller worktree")
    for p in PATHS:
        raw=git(root,"show",approved+":"+p);work=read(root/p,131072)
        need(0<len(raw)<=65536 and (work==raw or (b"\r" not in raw and work==raw.replace(b"\n",b"\r\n"))),"Controller committed bytes differ")
    validate_marker(git(root,"show",approved+":"+MARKER),marker_hash)
    need(re.fullmatch("[1-9][0-9]{0,19}",os.environ.get("GITHUB_RUN_ID","")),"Invalid run")
    return {"controller_sha":approved,"controller_tree":git(root,"rev-parse","HEAD^{tree}").decode().strip(),"build_run":int(os.environ["GITHUB_RUN_ID"]),"build_attempt":1}
def exact_fields(actual,expected,label):
    need(type(actual) is dict and all(type(actual.get(k)) is type(v) and actual[k]==v for k,v in expected.items()),label)
def validate_metadata(run,jobs,art):
    c=EXPECTED_MARKER["source_check"]
    exact_fields(run,{"id":c["run"],"head_sha":PARENT,"head_branch":"main","path":".github/workflows/rc5-protected-windows-check.yml","workflow_id":c["workflow"],"event":"workflow_dispatch","run_attempt":1,"status":"completed","conclusion":"success"},"Exact Windows check run differs")
    for k in ("repository","head_repository"):exact_fields(run[k],{"id":1493284579,"full_name":REPO},"Wrong repo")
    need(type(jobs.get("total_count")) is int and jobs["total_count"]==1 and type(jobs["jobs"]) is list and len(jobs["jobs"])==1,"Wrong job inventory")
    j=jobs["jobs"][0];exact_fields(j,{"id":c["job"],"run_id":c["run"],"head_sha":PARENT,"head_branch":"main","run_attempt":1,"name":"windows-check","status":"completed","conclusion":"success"},"Wrong exact check job")
    ss=j["steps"];need(type(ss) is list and len(ss)==len(CHECK_STEPS) and [(x["number"],x["name"]) for x in ss]==list(CHECK_STEPS) and all(type(x["number"]) is int and x["status"]=="completed" and x["conclusion"]=="success" for x in ss),"Check step inventory differs")
    exact_fields(art,{"id":c["artifact_id"],"name":"nexora-rc5-windows-source-check-proof-only","size_in_bytes":c["archive_bytes"],"digest":"sha256:"+c["archive_sha256"],"expired":False},"Wrong check artifact")
    exact_fields(art["workflow_run"],{"id":c["run"],"head_sha":PARENT,"head_branch":"main","repository_id":1493284579,"head_repository_id":1493284579},"Wrong check artifact origin")
def validate_check_archive(raw):
    c=EXPECTED_MARKER["source_check"];need(len(raw)==c["archive_bytes"] and sha(raw)==c["archive_sha256"],"Exact check archive differs")
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        entries=z.infolist();need(len(entries)==1 and entries[0].filename=="rc5-windows-check-proof.json" and not entries[0].is_dir() and not entries[0].flag_bits&1 and stat.S_IFMT(entries[0].external_attr>>16) in (0,stat.S_IFREG) and entries[0].file_size==2754,"Unexpected check archive inventory");proof=z.read(entries[0])
    need(sha(proof)==c["report_sha256"] and canonical(json.loads(proof))==canonical(CHECK_REPORT),"Exact Windows check proof differs")
    return proof
def input_dir():
    runner=Path(os.environ["RUNNER_TEMP"]);ordinary(runner,"dir");need(runner.resolve(strict=True)==runner,"Aliased runner temp");return runner/"rc5-protected-build-inputs"
def fetch(root,head,marker_hash):
    context(root,head,marker_hash,"fetch")
    a=canonical_module(root,head,"packaging/rc2_actions_artifact.py","b1eca145f3c256b99501fc02f5797f8df8403312")
    d=canonical_module(root,head,"packaging/rc3_fetch_build_inputs.py","30bdf4d581d561ea47ae0f4dd16f9cbd039957d9")
    p=canonical_module(root,head,"packaging/rc2_build_proof.py","d9ccea3a7ce8b39b27a991a6bdee23ebd51c6b55")
    pins=git(root,"show",head+":packaging/rc3-versioned-evidence-pin.json");oldpins=git(root,"show",head+":packaging/rc2-source-bundle-pin.json")
    need(blob_sha(pins)=="aee6009f0d06de4fb73c66abd32cc63de179e17a" and blob_sha(oldpins)=="5ac108ee752079a2a337fac3bb3417e5bc2b446b","Original reviewed sidecar pins differ")
    api=a.api;ref=api("repos/"+REPO+"/git/ref/heads/main");need(ref.get("ref")=="refs/heads/main" and ref.get("object",{}).get("type")=="commit" and ref["object"].get("sha")==head,"Current main moved before fetch")
    c=EXPECTED_MARKER["source_check"];base="repos/"+REPO+"/actions";rid=c["run"];aid=c["artifact_id"];validate_metadata(api(f"{base}/runs/{rid}"),api(f"{base}/runs/{rid}/attempts/1/jobs?per_page=100"),api(f"{base}/artifacts/{aid}"))
    dest=input_dir();need(not dest.exists() and not dest.is_symlink(),"Fresh input dir required")
    with tempfile.TemporaryDirectory(prefix="rc5-authenticated-inputs-",dir=dest.parent) as folder:
        tmp=Path(folder);archive=tmp/"check.zip";d.download_archive(archive,aid,c["archive_sha256"],c["archive_bytes"])
        proof=validate_check_archive(read(archive,4096));side,sideproof=d.fetch_source(None,a,p,json.loads(pins),json.loads(oldpins),tmp)
        need(len(side)==SIDE_SIZE and sha(side)==SIDE_SHA and sha(sideproof)==SIDE_PROOF,"Reviewed sidecar differs");dest.mkdir(exist_ok=False)
        for name,raw in (("VEXORA-0.1.0-Portable.exe",side),("verified-source-sidecar.json",sideproof),("windows-source-check-proof.json",proof)):
            with (dest/name).open("xb") as f:f.write(raw)
    print("Exact RC5 source check and unchanged original sidecar authenticated. No OAuth/signing/execution.")
def package(root,head,marker_hash,phase):
    ctx=context(root,head,marker_hash,phase);candidate=root/"candidate-src";ordinary(candidate,"dir")
    need(candidate.resolve(strict=True)==candidate and git(candidate,"rev-parse","HEAD").decode().strip()==SOURCE and git(candidate,"rev-parse","HEAD^{tree}").decode().strip()==TREE and git(candidate,"rev-list","--parents","-n","1","HEAD").decode().split()==[SOURCE,SOURCE_PARENT] and git(candidate,"rev-list","--parents","-n","1",SOURCE_PARENT).decode().split()==[SOURCE_PARENT,SOURCE_GRANDPARENT] and not git(candidate,"status","--porcelain","--untracked-files=no").strip(),"Candidate changed")
    old=canonical_module(root,head,"packaging/rc2_build_proof.py","d9ccea3a7ce8b39b27a991a6bdee23ebd51c6b55");inp=input_dir();ordinary(inp,"dir")
    need({x.name for x in inp.iterdir()}=={"VEXORA-0.1.0-Portable.exe","verified-source-sidecar.json","windows-source-check-proof.json"},"Unexpected exact input set")
    side=read(inp/"verified-source-sidecar.json",1_000_000);check=read(inp/"windows-source-check-proof.json",4096);sidecar=read(inp/"VEXORA-0.1.0-Portable.exe",SIDE_SIZE)
    need(sha(side)==SIDE_PROOF and sha(check)==EXPECTED_MARKER["source_check"]["report_sha256"] and canonical(json.loads(check))==canonical(CHECK_REPORT) and len(sidecar)==SIDE_SIZE and sha(sidecar)==SIDE_SHA,"Input proof or sidecar changed")
    metadata=old.strict_json(root/"oauth-build-completed.json");expected={"source_sha":SOURCE,"source_tree":TREE,"version":VERSION,"build_revision":SOURCE[:12],"controller_sha":head,"build_run":ctx["build_run"],"build_attempt":1,"cloud_desktop_oauth_configured":True,"vexora_sha256":SIDE_SHA}
    need(set(metadata)==set(expected),"Build receipt fields differ");exact_fields(metadata,expected,"Actual protected build receipt differs")
    files=verify_distribution(candidate/"dist",old)
    receipt=dict(metadata,controller_tree=ctx["controller_tree"],source_check=EXPECTED_MARKER["source_check"],vexora_source_run=51820613020,vexora_size=SIDE_SIZE,source_sidecar_proof_sha256=SIDE_PROOF,files={name:sha(raw) for name,raw in files.items()},file_sizes={name:len(raw) for name,raw in files.items()},signed=False,published=False,real_google_authorized_packaged_lifecycle=False,physical_game_validation=False,production_deployed=False,native_qa=False)
    output=root/"build-transfer";pack=output/"package";proof_bytes=(json.dumps(receipt,indent=2)+"\n").encode()
    if phase=="freeze":
        output.mkdir(exist_ok=False);pack.mkdir(exist_ok=False)
        for n,raw in files.items():
            with (pack/n).open("xb") as f:f.write(raw)
        for n,raw in (("verified-source-sidecar.json",side),("windows-source-check-proof.json",check),("build-attestation.json",proof_bytes)):
            with (output/n).open("xb") as f:f.write(raw)
    ordinary(output,"dir");ordinary(pack,"dir")
    need({x.name for x in output.iterdir()}=={"package","verified-source-sidecar.json","windows-source-check-proof.json","build-attestation.json"} and {x.name for x in pack.iterdir()}==set(RAW),"Frozen package inventory differs")
    need(read(output/"verified-source-sidecar.json",1_000_000)==side and read(output/"windows-source-check-proof.json",4096)==check and read(output/"build-attestation.json",1_000_000)==proof_bytes,"Frozen evidence differs")
    for n,raw in files.items():need(read(pack/n,250_000_000)==raw,"Frozen package differs")
    print("Exact RC5 protected unsigned package construction reverified. Native/sign/rehearsal still require actual evidence.")
def main():
    parser=argparse.ArgumentParser();parser.add_argument("phase",choices=("fetch","freeze","verify"));parser.add_argument("--approved-controller-sha",required=True);parser.add_argument("--approved-review-marker-sha256",required=True);a=parser.parse_args()
    if a.phase=="fetch":fetch(ROOT,a.approved_controller_sha,a.approved_review_marker_sha256)
    else:package(ROOT,a.approved_controller_sha,a.approved_review_marker_sha256,a.phase)
if __name__=="__main__":main()
