"""RC2-only, local read-only verification of source QA bundle and unsigned build.
No execution of QA binaries, no network, no signing key. A trusted controller
must validate Actions run/artifact identities separately before invoking this.
"""
from pathlib import Path
import argparse, hashlib, io, json, os, re, struct, zipfile, urllib.request, urllib.error
from urllib.parse import urlsplit

VERSION="1.0.0-rc.2"
VEXORA_SOURCE="1815e1df34893a5a94ae45d4a1aa2738e7202fa7"
VEXORA_TREE="01dfbc76889ba610f43999e2c3156781da18889f"
LOCK="da963f2489762bc1c2e6eec2459409ff974e9fdb94cc0c89e114a4617e40dba8"
EXES=("Nexora.exe","update.exe","update-recovery.exe","Nexora-Setup.exe")
PORTABLE=f"NEXORA-Portable-{VERSION}.zip"
RAW=(*EXES,PORTABLE)
MAX_APP=120_000_000
MAX_SIDECAR=80_000_000

def need(value,message):
    if not value: raise ValueError(message)

def digest(data): return hashlib.sha256(data).hexdigest()
def hexvalue(value,n): return isinstance(value,str) and re.fullmatch(f"[a-f0-9]{{{n}}}",value)
def strict_json(path):
    def no_dups(pairs):
        data={}
        for k,v in pairs:
            need(k not in data,"Duplicate JSON key")
            data[k]=v
        return data
    need(path.is_file() and not path.is_symlink() and path.stat().st_size<=1_000_000,"Invalid proof file")
    return json.loads(path.read_text(encoding="utf-8-sig"),object_pairs_hook=no_dups)

def read_file(path, maximum):
    need(path.is_file() and not path.is_symlink(),"Missing or unsafe artifact")
    before=path.stat().st_size
    need(0<before<=maximum,"Artifact size outside bounds")
    data=path.read_bytes()
    need(len(data)==before,"Artifact changed while reading")
    return data

def is_pe(data,offset=0):
    try:
        if data[offset:offset+2]!=b"MZ":return False
        pe=struct.unpack_from("<I",data,offset+0x3c)[0]+offset
        if pe<offset+0x40 or data[pe:pe+4]!=b"PE\0\0":return False
        machine=struct.unpack_from("<H",data,pe+4)[0]
        opt,chars=struct.unpack_from("<HH",data,pe+20)
        magic=struct.unpack_from("<H",data,pe+24)[0]
        return machine==0x8664 and opt>=2 and chars&2 and not chars&0x2000 and magic==0x20b
    except (struct.error,IndexError):return False

def extract_sidecar(bundle, expected_sha, size):
    need(hexvalue(expected_sha,64) and type(size) is int and 100<size<=MAX_SIDECAR,"Invalid sidecar proof")
    need(0<len(bundle)<=MAX_APP and is_pe(bundle),"Invalid bundled PE")
    offsets=[];at=0;hits=0
    while True:
        at=bundle.find(b"MZ",at)
        if at<0:break
        if at>0 and at+size<=len(bundle) and is_pe(bundle,at):
            hits+=1
            need(hits<=64,"Too many candidate PE headers")
            if digest(memoryview(bundle)[at:at+size])==expected_sha:offsets.append(at)
        at+=2
    need(len(offsets)==1,"Expected exactly one byte-identical embedded source sidecar")
    return bytes(memoryview(bundle)[offsets[0]:offsets[0]+size])

def validate_source_bundle(bundle, integration, sidecar, native, source):
    need(hexvalue(source,40),"Invalid source QA SHA")
    checks={"source_tree":True,"locked_dependencies":True,"native_windows":True,"browser":True,"packaged_ocr":True,"standalone_and_embedded_smoke":True,"amd64_pe":True}
    need(sidecar.get("artifact_source")=="source-build-qa" and sidecar.get("verified_build") is True and sidecar.get("checks")==checks,"Incomplete source-sidecar QA")
    need(sidecar.get("source_commit")==VEXORA_SOURCE and sidecar.get("source_tree")==VEXORA_TREE and sidecar.get("dependency_lock_sha256")==LOCK,"Unexpected VEXORA source or dependencies")
    need(sidecar.get("nexora_source")==source and integration.get("nexora_source")==source and native.get("sourceSha")==source,"Mismatched QA source")
    need(sidecar.get("release_published") is False and sidecar.get("physical_game_validation") is False and sidecar.get("bit_reproducible_claim") is False,"Unsupported QA claim")
    need(integration.get("vexora_source")==VEXORA_SOURCE and integration.get("vexora_tree")==VEXORA_TREE and integration.get("vexora_dependency_lock_sha256")==LOCK,"Mismatched integration provenance")
    expected=sidecar.get("sha256");size=sidecar.get("size_bytes")
    need(integration.get("vexora_sha256")==expected,"Mismatched sidecar digest")
    need(integration.get("nexora_sha256")==digest(bundle) and integration.get("nexora_size")==len(bundle),"Mismatched QA bundle")
    need(native.get("allPassed") is True and native.get("binarySha256")==digest(bundle),"Missing matching native user proof")
    need(all(integration.get(k) is True for k in ("native_lifecycle","stable_native_users")) and all(integration.get(k) is False for k in ("standalone_sidecar_uploaded","published","bit_reproducible_claim","physical_game_validation")),"Incomplete or invalid integration proof")
    return extract_sidecar(bundle,expected,size)



PRIOR="56b38743b864fbd5f9382d7642e6d82247431534"
PRIOR_BASE="f1c4b4dd143bd8ad128acd51c72f8e9402c3d6b7"
BASE="dfbe3bc147aa6a4e592aee4123f8388bb6f6cba2"
BRANCH="refs/heads/preview/vexora-entitlement-native-qa"
RUN=51794225709
OUTER_SHA="30a695a3c2b79043351d9a5a191914ad402d216fb4696f5ad343df741a0ff41b"
SIDECAR_SHA="9f46ad698fd1514b201f5f80cef84f3375db04213aa430e0a97ef069cc2c02e6"
PINNED={
 "bundle":(17852601623,"nexora-marketplace-source-bundle-unsigned-QA-NOT-A-RELEASE",66610253,"3d63abe1cf72fe3a1f694cb5665052eb96f27a31eb95d06690abaf3e594068c0"),
 "proof":(17852224705,"nexora-marketplace-source-bundle-qa-proof",2577731,"63c493c798062d8198f8b1930c79b3e6442ed95dbd60b04770cc28dd4b529fa9")
}
API="https://api.github.com/repos/Sh1kami/NEXORA/actions"
PILLOW="pillow-13.0.0-cp313-cp313-win_amd64.whl"
PILLOW_URL="https://files.pythonhosted.org/packages/d7/ed/1b16fb66a37e1b9e41370b93b2c614c7da761a5b2a41dc333f7af4639962/"+PILLOW
PILLOW_SHA="9dda0788a9932776a75d8bcc020076edc308ce2508b51f6739a45e3158b3fc42"

class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,*_args,**_kwargs): return None

def opened(url,maximum,headers=None):
    opener=urllib.request.build_opener(NoRedirect())
    with opener.open(urllib.request.Request(url,headers=headers or {}),timeout=120) as r:
        data=r.read(maximum+1)
        need(0<len(data)<=maximum,"Invalid response size")
        return data

def auth_headers():
    token=os.environ.get("QA_ARTIFACT_TOKEN","")
    need(bool(token),"Missing artifact token")
    return {"Authorization":"Bearer "+token,"Accept":"application/vnd.github+json","X-GitHub-Api-Version":"2022-11-28","User-Agent":"NEXORA-QA-verifier"}

def api_json(path):
    return json.loads(opened(API+path,2_000_000,auth_headers()))

def archive(stage,key):
    aid,name,size,sha=PINNED[key]
    data=api_json("/artifacts/"+str(aid))
    need(data.get("id")==aid and data.get("name")==name and data.get("size_in_bytes")==size and data.get("digest")=="sha256:"+sha and data.get("expired") is False,"Artifact metadata differs")
    wr=data.get("workflow_run",{})
    need(wr.get("id")==RUN and wr.get("head_sha")==PRIOR,"Artifact source differs")
    opener=urllib.request.build_opener(NoRedirect())
    try:
        with opener.open(urllib.request.Request(API+"/artifacts/"+str(aid)+"/zip",headers=auth_headers()),timeout=120):
            raise ValueError("Expected GitHub temporary archive redirect")
    except urllib.error.HTTPError as e:
        need(e.code==302,"Artifact redirect unavailable")
        target=e.headers.get("Location","")
    # Token never goes to the signed storage URL. The bytes are pinned anyway.
    parsed=urlsplit(target)
    need(parsed.scheme=="https" and parsed.hostname and not parsed.username and not parsed.password,"Unsafe artifact redirect")
    blob=opened(target,size)
    need(len(blob)==size and digest(blob)==sha,"Artifact archive bytes differ")
    with (stage/(key+".zip")).open("xb") as f:f.write(blob)

def member(z,name,maximum):
    matches=[info for info in z.infolist() if info.filename==name]
    need(len(matches)==1,"Missing/duplicate required archive member")
    info=matches[0]
    need(0<info.file_size<=maximum and not info.flag_bits&1 and not info.is_dir(),"Unsafe archive member")
    return z.read(info)

def parse_json_member(z,name):
    def pairs(items):
        data={}
        for k,v in items:
            need(k not in data,"Duplicate JSON key");data[k]=v
        return data
    return json.loads(member(z,name,1_000_000).decode("utf-8-sig"),object_pairs_hook=pairs)

def extract_archives(bundlezip,proofzip):
    for key,blob in (("bundle",bundlezip),("proof",proofzip)):
        _,_,size,sha=PINNED[key]
        need(len(blob)==size and digest(blob)==sha,"Incorrect archive bytes")
    with zipfile.ZipFile(io.BytesIO(bundlezip)) as z:
        need(z.namelist()==["Nexora.exe"],"Unexpected previous bundle members")
        bundle=member(z,"Nexora.exe",MAX_APP)
    with zipfile.ZipFile(io.BytesIO(proofzip)) as z:
        integ=parse_json_member(z,"marketplace-source-qa/integration-proof.json")
        original=parse_json_member(z,"marketplace-source-qa/verified-source-sidecar.json")
        native=parse_json_member(z,"stable-user-qa/stable-user-native-report.json")
        life=parse_json_member(z,"marketplace-source-qa/native-report.json")
    need(len(bundle)==80493056 and digest(bundle)==OUTER_SHA,"Prior outer digest mismatch")
    need(original.get("nexora_base")==PRIOR_BASE and integ.get("nexora_base")==PRIOR_BASE,"Prior base mismatch")
    need(original.get("sha256")==SIDECAR_SHA and original.get("size_bytes")==52477584,"Unexpected reviewed sidecar")
    need(life.get("bundled") is True and life.get("standaloneHandoffVerified") is True,"Previous lifecycle proof missing")
    exact=validate_source_bundle(bundle,integ,original,native,PRIOR)
    need(exact==bundle[15242628:15242628+52477584] and digest(exact)==SIDECAR_SHA,"Exact embedded offset/hash mismatch")
    return exact,original

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("action",choices=["download","extract"])
    parser.add_argument("--stage",type=Path,required=True);a=parser.parse_args()
    need(os.environ.get("GITHUB_ACTIONS")=="true" and os.environ.get("RUNNER_ENVIRONMENT")=="github-hosted" and os.environ.get("GITHUB_REF")==BRANCH and os.environ.get("GITHUB_REPOSITORY")=="Sh1kami/NEXORA","Hosted isolated QA only")
    need(not os.environ.get("NEXORA_UPDATE_SIGNING_KEY") and not os.environ.get("NEXORA_GOOGLE_DESKTOP_SECRET"),"No signing or OAuth credentials")
    if a.action=="download":
        a.stage.mkdir(exist_ok=False)
        run=api_json("/runs/"+str(RUN))
        need(run.get("id")==RUN and run.get("head_sha")==PRIOR and run.get("head_branch")=="preview/marketplace-source-bundle-qa" and run.get("event")=="push" and run.get("run_attempt")==1 and run.get("conclusion")=="success" and run.get("path")==".github/workflows/marketplace-source-bundle-qa.yml","Unexpected previous run")
        jobs=api_json("/runs/"+str(RUN)+"/attempts/1/jobs").get("jobs",[])
        need(any(j.get("name")=="source-candidate" and j.get("conclusion")=="success" for j in jobs),"Previous native job failed")
        for key in PINNED:archive(a.stage,key)
        return
    need(not os.environ.get("QA_ARTIFACT_TOKEN") and not os.environ.get("GH_TOKEN") and not os.environ.get("GITHUB_TOKEN"),"No token while extracting or building")
    exact,original=extract_archives(read_file(a.stage/"bundle.zip",PINNED["bundle"][2]),read_file(a.stage/"proof.zip",PINNED["proof"][2]))
    with (a.stage/"VEXORA-0.1.0-Portable.exe").open("xb") as f:f.write(exact)
    proof={**original,"artifact_source":"exact-source-bundle-artifact-qa","nexora_base":BASE,"nexora_source":os.environ["GITHUB_SHA"],"prior_bundle_commit":PRIOR,"outer_artifact_id":17852601623,"proof_artifact_id":17852224705,"prior_outer_sha256":OUTER_SHA,"prior_sidecar_proof_sha256":digest(json.dumps(original,sort_keys=True).encode())}
    with (a.stage/"verified-source-sidecar.json").open("x",encoding="utf-8") as f:json.dump(proof,f,indent=2)
    # Exact Pillow wheel for the existing visual acceptance tests; no token.
    wheel=opened(PILLOW_URL,7284777)
    need(len(wheel)==7284777 and digest(wheel)==PILLOW_SHA,"Pillow wheel mismatch")
    wheelhouse=a.stage/"wheelhouse";wheelhouse.mkdir(exist_ok=False)
    with (wheelhouse/PILLOW).open("xb") as f:f.write(wheel)
    (a.stage/"nexora-pillow.txt").write_text("Pillow==13.0.0 --hash=sha256:"+PILLOW_SHA+"\n",encoding="ascii")
    print("Prior verified source sidecar",SIDECAR_SHA,len(exact),"without executing or publishing prior bundle")

if __name__=="__main__":main()
