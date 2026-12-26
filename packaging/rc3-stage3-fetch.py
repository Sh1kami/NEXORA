"""RC3 stage 3: exact unsigned artifact authentication only, no signing."""
from __future__ import annotations
import hashlib, json, os, re, stat, subprocess, sys, tempfile, zipfile, types
from pathlib import Path
ROOT=Path(__file__).absolute().parents[1]
REPO="Sh1kami/NEXORA"
PARENT="ac729e29e7c8008525d677cb74af11e8f91f29e4"
PARENT_TREE="8759b737412f6bc5ca8c8e6974b420d4b2594cd4"
RUN=51957642914
JOB=160643511674
WORKFLOW=469161774
ART=17915723285
SIZE=295947754
SHA="55a3b56475274f139da737e190fb787b12427988e8df079c7adccfeb8e8482f0"
PROOF_SHA="096211131da89d49930dfefaff2ef53283a4962c2269998a637339d2d3c22615"
NATIVE_SHA="3c688e564452036e91cff4fec3d18b2990a27ca7ddb433ec7173e291e58ef980"
MARKER_SHA="002c27fc85bafdf7b6a8ee3048992cb8e16e46afd85b9b486b1cabd0be5e1157"
MARKER="packaging/rc3-stage3-sign-review.json"
PIN="packaging/rc3-stage3-unsigned-proof-pin.json"
WORKFLOW_PATH=".github/workflows/rc3-signed-candidate.yml"
PATHS={WORKFLOW_PATH,MARKER,PIN,"packaging/rc3-stage3-fetch.py","packaging/rc3-stage3-sign.mjs"}
STEPS=((1,"Set up job"),(2,"Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262"),(3,"Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065"),(4,"Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020"),(5,"Authenticate exact approved stage-2 inputs on trusted controller only"),(6,"Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262"),(7,"Exact credential-free source contract browser and synthetic lease gates"),(8,"Actual exact protected unsigned RC3 package native QA"),(9,"Freeze exact validated unsigned package and native evidence"),(10,"Reverify frozen package and every evidence byte immediately before upload"),(11,"Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02"),(19,"Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262"),(20,"Post Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020"),(21,"Post Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065"),(22,"Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262"),(23,"Complete job"))
def need(ok,msg):
    if not ok: raise ValueError(msg)
def sha(b): return hashlib.sha256(b).hexdigest()
def digest(p):
    with p.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def git(root,*a):return subprocess.check_output(["git","-C",str(root),*a],timeout=30)
def ordinary(p,folder=False):
    st=p.lstat();need(not stat.S_ISLNK(st.st_mode) and not getattr(st,"st_file_attributes",0)&0x400 and (stat.S_ISDIR(st.st_mode) if folder else stat.S_ISREG(st.st_mode)),"Unsafe path")
def equal(a,b):return json.dumps(a,sort_keys=True,separators=(",",":"),allow_nan=False)==json.dumps(b,sort_keys=True,separators=(",",":"),allow_nan=False)
def strict(b):
    def pairs(v):
        d={}
        for k,x in v:need(k not in d,"Duplicate JSON key");d[k]=x
        return d
    need(0<len(b)<=1000000,"JSON outside limit")
    return json.loads(b.decode("utf-8-sig"),object_pairs_hook=pairs,parse_constant=lambda v:(_ for _ in ()).throw(ValueError("Nonfinite JSON")))
def committed(root,head,path,blob=None):
    target=root/path;ordinary(target)
    for parent in target.parents:
        ordinary(parent,True)
        if parent==root:break
    need(target.resolve(strict=True).is_relative_to(root),"Escaped controller")
    raw=git(root,"cat-file","blob",head+":"+path);work=target.read_bytes()
    need(0<len(raw)<=65536 and (work==raw or (b"\r" not in raw and work==raw.replace(b"\n",b"\r\n"))),"Tracked bytes differ")
    if blob:need(hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()==blob,"Trusted helper changed")
    return raw
def mod(root,head,path,blob):
    raw=committed(root,head,path,blob)
    m=types.ModuleType("trusted_"+Path(path).stem);m.__file__=str(root/path);sys.modules[m.__name__]=m
    exec(compile(raw,m.__file__,"exec"),m.__dict__);return m
def validate_meta(run,jobs,art):
    fields={"id":RUN,"head_sha":PARENT,"head_branch":"main","path":".github/workflows/rc3-protected-native-test.yml","workflow_id":WORKFLOW,"event":"workflow_dispatch","run_attempt":1,"status":"completed","conclusion":"success"}
    for k,v in fields.items():need(type(run.get(k)) is type(v) and run[k]==v,"Exact successful test run differs")
    for k in ("repository","head_repository"):need(run[k]["id"]==1493284579 and run[k]["full_name"]==REPO,"Wrong source repository")
    need(type(jobs.get("total_count")) is int and jobs["total_count"]==1 and type(jobs.get("jobs")) is list and len(jobs["jobs"])==1,"Unexpected jobs")
    j=jobs["jobs"][0]
    fields={"id":JOB,"run_id":RUN,"run_attempt":1,"head_sha":PARENT,"head_branch":"main","status":"completed","conclusion":"success","name":"native-test"}
    for k,v in fields.items():need(type(j.get(k)) is type(v) and j[k]==v,"Wrong stage2 job")
    ss=j["steps"];need(type(ss) is list and len(ss)==len(STEPS) and [(s["number"],s["name"]) for s in ss]==list(STEPS) and all(type(s["number"]) is int and s["status"]=="completed" and s["conclusion"]=="success" for s in ss),"Stage2 ordered step proof differs")
    fields={"id":ART,"name":"nexora-rc3-verified-unsigned-not-a-release","size_in_bytes":SIZE,"digest":"sha256:"+SHA,"expired":False}
    for k,v in fields.items():need(type(art.get(k)) is type(v) and art[k]==v,"Stage2 artifact differs")
    fields={"id":RUN,"head_sha":PARENT,"head_branch":"main","repository_id":1493284579,"head_repository_id":1493284579}
    for k,v in fields.items():need(type(art["workflow_run"].get(k)) is type(v) and art["workflow_run"][k]==v,"Wrong stage2 artifact origin")
def validate_marker(raw,proof):
    need(sha(raw)==MARKER_SHA,"Exact owner-approved stage3 marker required")
    m=strict(raw)
    expected={"schema":1,"purpose":"RC3_EXACT_STAGE3_SIGN_ONLY","candidate_source":proof["source_sha"],"candidate_tree":proof["source_tree"],"source_qa_sha":proof["source_qa_sha"],"stage2_controller":PARENT,"stage2_tree":PARENT_TREE,"stage2_run":RUN,"stage2_job":JOB,"stage2_workflow":WORKFLOW,"stage2_attempt":1,"stage2_artifact":{"id":ART,"size":SIZE,"sha256":SHA},"unsigned_proof_sha256":PROOF_SHA,"native_proof_sha256":NATIVE_SHA,"approved_build":proof["approved_build"],"sign_approved":True,"oauth_build_approved":False,"native_test_approved":False,"rehearsal_approved":False,"publish_approved":False,"production_release_authorized":False}
    need(equal(m,expected),"Stage3 marker scope differs")
def validate_controller(head,parent,tree,delta):
    need(re.fullmatch("[0-9a-f]{40}",head) and head!=PARENT and parent==[head,PARENT] and tree==PARENT_TREE and sorted(delta)==sorted("A\t"+x for x in PATHS),"Only reviewed additive signer controller above exact stage2 permitted")
def validate_main_ref(ref,head):
    need(ref.get("ref")=="refs/heads/main" and ref.get("object",{}).get("type")=="commit" and ref["object"].get("sha")==head,"Current main moved before authenticated fetch")
def context(root,token):
    env={"GITHUB_REPOSITORY":REPO,"GITHUB_REPOSITORY_ID":"1493284579","GITHUB_REF":"refs/heads/main","GITHUB_EVENT_NAME":"workflow_dispatch","GITHUB_ACTIONS":"true","RUNNER_ENVIRONMENT":"github-hosted","GITHUB_RUN_ATTEMPT":"1","GITHUB_WORKFLOW_REF":REPO+"/"+WORKFLOW_PATH+"@refs/heads/main","PYTHONDONTWRITEBYTECODE":"1"}
    need(os.name=="nt" and __debug__ and sys.dont_write_bytecode and all(os.environ.get(k)==v for k,v in env.items()),"Exact Windows hosted stage3 only")
    forbidden=("NEXORA_GOOGLE_CLIENT_ID","NEXORA_GOOGLE_DESKTOP_SECRET","NEXORA_UPDATE_SIGNING_KEY","ACTIONS_RUNTIME_TOKEN","ACTIONS_ID_TOKEN_REQUEST_TOKEN","QA_ARTIFACT_TOKEN","GITHUB_TOKEN")
    need(not any(os.environ.get(k) for k in forbidden) and bool(os.environ.get("GH_TOKEN"))==token and (not token or os.environ.get("GH_HOST")=="github.com"),"Unexpected credentials")
    ordinary(root,True);need(root.resolve(strict=True)==root,"Aliased root")
    head=os.environ.get("GITHUB_SHA","");need(head==os.environ.get("RC3_APPROVED_CONTROLLER_SHA")==git(root,"rev-parse","HEAD").decode().strip(),"Reviewed controller mismatch")
    validate_controller(head,git(root,"rev-list","--parents","-n","1","HEAD").decode().split(),git(root,"rev-parse",PARENT+"^{tree}").decode().strip(),git(root,"diff","--name-status",PARENT,head).decode().splitlines())
    need(not git(root,"status","--porcelain","--untracked-files=all").strip(),"Controller not clean")
    marker=committed(root,head,MARKER);pin=committed(root,head,PIN)
    need(sha(marker)==os.environ.get("RC3_APPROVED_MARKER_SHA256") and sha(pin)==PROOF_SHA,"Exact approval and proof pin required")
    validate_marker(marker,strict(pin))
    for path in PATHS:committed(root,head,path)
    return head,pin
def check_archive(path,pin):
    need(path.stat().st_size==SIZE and digest(path)==SHA and sha(pin)==PROOF_SHA,"Raw stage2/pin differs")
    p=strict(pin)
    need(p["controller_sha"]==PARENT and p["controller_tree"]==PARENT_TREE and p["test_run"]==RUN and p["test_attempt"]==1 and p["native_proof_sha256"]==NATIVE_SHA and all(p[k] is True for k in ("native_qa","ui_and_rust","browser_regressions","apps_script_and_worker","native_test_only_accepted_lease_and_revocation","cloud_desktop_oauth_configured")) and all(p[k] is False for k in ("signed","published","production_deployed","physical_game","hardware_blur","real_google_authorized_packaged_lifecycle")),"Exact native proof scope differs")
    expected={"unsigned-proof.json":(len(pin),PROOF_SHA)}
    expected.update({"unsigned/"+n:(v["size"],v["sha256"]) for n,v in p["candidate"].items()})
    expected.update({"evidence/"+n:(None,v) for n,v in p["evidence_sha256"].items()})
    need(len(expected)==35 and len(p["candidate"])==5 and len(p["evidence_sha256"])==29,"Stage2 inventory differs")
    with zipfile.ZipFile(path) as z:
        ii=z.infolist();need(len(ii)==len(expected) and {i.filename for i in ii}==set(expected),"Unexpected/duplicate member")
        for i in ii:
            size,h=expected[i.filename];maxsize=250000000 if i.filename.startswith("unsigned/") else 8000000 if i.filename.endswith(".png") else 1000000
            need(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.flag_bits&1 and 0<i.file_size<=maxsize and (size is None or size==i.file_size),"Unsafe archive member")
            with z.open(i) as f:need(hashlib.file_digest(f,"sha256").hexdigest()==h,"Frozen archive member differs")
        need(z.read("unsigned-proof.json")==pin,"Exact unsigned proof differs")
        native=strict(z.read("evidence/native-rc3-proof.json"))
        need(native["controllerSha"]==PARENT and native["sourceSha"]==p["source_sha"] and native["sourceTree"]==p["source_tree"] and equal(native["hashes"],p["candidate"]) and equal(native["approved_build"],p["approved_build"]) and native["native_qa"] is True and all(native[k] is False for k in ("signed","published","production_deployed","real_google","physical_game","hardware_blur")),"Native crosslink differs")
        need(sha(z.read("evidence/build-attestation.json"))==p["approved_build"]["attestation_sha256"] and sha(z.read("evidence/verified-source-sidecar.json"))==p["approved_build"]["sidecar_proof_sha256"],"Stage1 receipt differs")
    for n,v in p["candidate"].items():need(v["sha256"]==p["approved_build"]["files"][n] and v["size"]==p["approved_build"]["file_sizes"][n],"Stage1 package changed")
    need(digest(path)==SHA,"Archive changed during verification")
def main():
    need(len(sys.argv)==2 and sys.argv[1] in ("fetch","verify"),"Explicit fetch or verify")
    token=sys.argv[1]=="fetch";head,pin=context(ROOT,token)
    runner=Path(os.environ["RUNNER_TEMP"]);ordinary(runner,True);need(runner.resolve(strict=True)==runner,"Unsafe runner temp")
    stage=runner/"nexora-rc3-stage3-verified";archive=stage/"stage2.zip"
    if token:
        need(not stage.exists() and not stage.is_symlink(),"Fresh fetch folder required");stage.mkdir()
        a=mod(ROOT,head,"packaging/rc2_actions_artifact.py","b1eca145f3c256b99501fc02f5797f8df8403312")
        d=mod(ROOT,head,"packaging/rc3_fetch_build_inputs.py","30bdf4d581d561ea47ae0f4dd16f9cbd039957d9")
        api=a.api;base=f"repos/{REPO}/actions"
        validate_main_ref(api(f"repos/{REPO}/git/ref/heads/main"),head)
        validate_meta(api(f"{base}/runs/{RUN}"),api(f"{base}/runs/{RUN}/attempts/1/jobs?per_page=100"),api(f"{base}/artifacts/{ART}"))
        d.download_archive(archive,ART,SHA,SIZE)
        check_archive(archive,pin)
        # Extract the five already verified package members and proof only.
        unsigned=stage/"unsigned";unsigned.mkdir()
        with zipfile.ZipFile(archive) as z:
            for name in strict(pin)["candidate"]:
                with z.open("unsigned/"+name) as f,(unsigned/name).open("xb") as o:
                    for chunk in iter(lambda:f.read(1048576),b""):o.write(chunk)
        (stage/"unsigned-proof.json").write_bytes(pin)
    ordinary(stage,True);ordinary(archive);check_archive(archive,pin)
    ordinary(stage/"unsigned",True)
    need({p.name for p in stage.iterdir()}=={"stage2.zip","unsigned","unsigned-proof.json"} and {p.name for p in (stage/"unsigned").iterdir()}==set(strict(pin)["candidate"]),"Unexpected extracted stage3 members")
    for n,p in strict(pin)["candidate"].items():
        target=stage/"unsigned"/n;ordinary(target);need(target.stat().st_size==p["size"] and digest(target)==p["sha256"],"Extracted unsigned bytes differ")
    ordinary(stage/"unsigned-proof.json");need((stage/"unsigned-proof.json").read_bytes()==pin,"Extracted unsigned proof differs")
    print("Exact protected stage2 bytes verified; no signing or release.")
if __name__=="__main__":main()

