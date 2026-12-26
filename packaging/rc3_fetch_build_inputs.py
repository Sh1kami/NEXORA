"""Trusted stage-1 read-only RC3 QA + source-built VEXORA input authentication.
This only verifies and extracts already-approved inputs. It does not build,
sign, execute binaries, create an approval, change a repository, or publish.
Run on an owner-approved protected main job before candidate checkout and
before any OAuth/signing credential is provided.
"""
from __future__ import annotations

import argparse
import hashlib
import os
from pathlib import Path
import re
import stat
import subprocess
import tempfile
import threading
import types
import json

REPO="Sh1kami/NEXORA"
ROOT=Path(__file__).absolute().parents[1]
MARKER_MODULE="packaging/rc3_validate_build_marker.py"
OLD_PROOF="packaging/rc2_build_proof.py"
OLD_PROOF_BLOB="d9ccea3a7ce8b39b27a991a6bdee23ebd51c6b55"
OLD_ACTIONS="packaging/rc2_actions_artifact.py"
OLD_ACTIONS_BLOB="b1eca145f3c256b99501fc02f5797f8df8403312"
OLD_PIN="packaging/rc2-source-bundle-pin.json"
OLD_PIN_BLOB="5ac108ee752079a2a337fac3bb3417e5bc2b446b"
SIDE_NAME="VEXORA-0.1.0-Portable.exe"
SIDE_PROOF="verified-source-sidecar.json"
SOURCE_STEPS=(
 (1,"Set up job"),
 (2,"Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262"),
 (3,"Assert exact reviewed entitlement base and scope"),
 (4,"Verify actual pinned Inno Setup compiler engine before source build"),
 (5,"Checkout reviewed vehicle source at exact commit"),
 (6,"Set exact vehicle CPython"),(7,"Set exact vehicle Node"),
 (8,"Build reviewed vehicle source with prior exact lock and rerun all gates"),
 (9,"Set exact NEXORA CPython"),(10,"Set exact NEXORA Node"),
 (11,"Set exact Rust, verify NEXORA UI and release-control contracts"),
 (12,"Real built browser regressions, synthetic authorization only"),
 (13,"Exercise native unit-test-only accepted lease and revocation with exact sidecar"),
 (14,"Bundle source-built sidecar into unsigned NEXORA QA binary"),
 (15,"Packaged native local-only denial (not an authorized lifecycle claim)"),
 (16,"Stable native user workflows with locked Pillow"),
 (17,"Record bundled candidate provenance and verify exact embedded bytes (no release)"),
 (18,"Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02"),
 (19,"Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02"),
 (33,"Post Set exact NEXORA Node"),(34,"Post Set exact NEXORA CPython"),
 (35,"Post Set exact vehicle Node"),(36,"Post Set exact vehicle CPython"),
 (37,"Post Checkout reviewed vehicle source at exact commit"),
 (38,"Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262"),
 (39,"Complete job"),
)
def need(condition,message):
    if not condition: raise ValueError(message)

def sha(raw): return hashlib.sha256(raw).hexdigest()
def blob_sha(raw):
    return hashlib.sha1(b"blob "+str(len(raw)).encode("ascii")+b"\0"+raw).hexdigest()

def load_canonical_module(root,path,raw):
    module=types.ModuleType(path.rsplit("/",1)[-1][:-3])
    module.__file__=str(root/path)
    exec(compile(raw,module.__file__,"exec"),module.__dict__)
    return module

def marker_module(root, approved_controller):
    # Bootstrap only this reviewed source module from exact approved controller
    # Git blob; never import via a workspace pycache or candidate directory.
    need(isinstance(approved_controller,str) and re.fullmatch(r"[0-9a-f]{40}",approved_controller),
         "Invalid controller pin")
    p=subprocess.run(["git","-C",str(root),"rev-parse","HEAD"],
                     stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,check=True,timeout=30)
    need(p.stdout.decode("ascii").strip()==approved_controller==
         os.environ.get("GITHUB_SHA"),"Reviewed controller checkout mismatch")
    target=root/MARKER_MODULE
    for parent in (root, target.parent):
        pi=parent.lstat()
        need(stat.S_ISDIR(pi.st_mode) and not stat.S_ISLNK(pi.st_mode)
             and not getattr(pi,"st_file_attributes",0)&0x400,
             "Unsafe marker validator parent")
    info=target.lstat()
    need(stat.S_ISREG(info.st_mode) and not stat.S_ISLNK(info.st_mode)
         and not getattr(info,"st_file_attributes",0)&0x400 and
         target.resolve(strict=True).is_relative_to(root.resolve(strict=True))
         and 0<info.st_size<=131072,"Unsafe marker validator path")
    p=subprocess.run(["git","-C",str(root),"show",f"{approved_controller}:{MARKER_MODULE}"],
                     stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,check=True,timeout=30)
    raw=p.stdout
    need(0<len(raw)<=65536,"Oversized canonical marker validator")
    working=target.read_bytes()
    need(working==raw or (b"\r" not in raw and working==raw.replace(b"\n",b"\r\n")),
         "Marker validator tracked bytes differ")
    return load_canonical_module(root,MARKER_MODULE,raw)

def load_trusted_helpers(root,binding,controller):
    raw=binding.committed_bytes(root,controller,binding.VERIFIER,65536)
    need(sha(raw)==binding.VERIFIER_HASH,"Preflight validator hash")
    verify=load_canonical_module(root,binding.VERIFIER,raw)
    old_modules=[]
    for path,expected in ((OLD_ACTIONS,OLD_ACTIONS_BLOB),(OLD_PROOF,OLD_PROOF_BLOB)):
        raw=binding.committed_bytes(root,controller,path,65536)
        need(blob_sha(raw)==expected,"Previously reviewed helper changed")
        old_modules.append(load_canonical_module(root,path,raw))
    old_pin=binding.committed_bytes(root,controller,OLD_PIN,65536)
    need(blob_sha(old_pin)==OLD_PIN_BLOB,"Original sidecar pin changed")
    pin=verify.pinned_input()
    return verify,*old_modules,pin,verify.strict_json(old_pin)

def exact_jobs(api,run,attempt):
    response=api(f"repos/{REPO}/actions/runs/{run}/attempts/{attempt}/jobs?per_page=100")
    jobs=response.get("jobs")
    need(type(response.get("total_count")) is int and isinstance(jobs,list)
         and response["total_count"]==len(jobs)==1,"Incomplete or unexpected exact job inventory")
    return jobs

def download_archive(path,artifact_id,expected_sha,expected_size):
    # Same bounded authenticated stream pattern as previous trusted RC2 helper.
    need(type(artifact_id) is int and artifact_id>0 and type(expected_size) is int
         and 0<expected_size<=750_000_000 and
         isinstance(expected_sha,str) and re.fullmatch(r"[0-9a-f]{64}",expected_sha),
         "Unsafe exact artifact pin")
    count=0; hasher=hashlib.sha256()
    with path.open("xb") as out:
      with subprocess.Popen(["gh","api",f"repos/{REPO}/actions/artifacts/{artifact_id}/zip"],
                            stdout=subprocess.PIPE,stderr=subprocess.DEVNULL) as proc:
        timer=threading.Timer(180,proc.kill); timer.start()
        try:
            for block in iter(lambda:proc.stdout.read(1024*1024),b""):
                count+=len(block)
                if count>expected_size:
                    proc.kill()
                    raise ValueError("Artifact exceeds exact expected length")
                hasher.update(block);out.write(block)
            need(proc.wait(timeout=20)==0,"Exact artifact download failed")
        except BaseException:
            if proc.poll() is None:
                proc.kill()
            proc.wait(timeout=20)
            raise
        finally:timer.cancel()
    need(count==expected_size and hasher.hexdigest()==expected_sha,
         "Authenticated archive size or SHA256 differs")

def metadata_crosslinks(pin,old_pin):
    side=pin["source_built_sidecar"]
    for key in ("source_qa_sha","attempt","branch","workflow","job","bundle","proof","outer","sidecar","required_steps"):
        need(side[key]==old_pin[key],"Original sidecar pin differs: "+key)
    need(side["run"]==old_pin["run_id"]==51820613020,
         "Original source-built sidecar run differs")
    return side

def validate_original_source_metadata(actions,pin,run,jobs,bundle,proof):
    source=pin["source_built_sidecar"]
    actions.validate_run(run,jobs,source=source["source_qa_sha"],branch=source["branch"],
                         workflow=source["workflow"],run_id=source["run"],
                         attempt=source["attempt"],event="push",job=source["job"],
                         steps=source["required_steps"])
    need(run.get("repository",{}).get("id")==pin["repository_id"]
         and run.get("head_repository",{}).get("id")==pin["repository_id"]
         and type(run.get("run_attempt")) is int and run["run_attempt"]==1,
         "Source sidecar run exact repository/attempt differs")
    need(len(jobs)==1,"Source sidecar exact single job missing")
    job=jobs[0]
    need(job.get("id")==160206445000 and job.get("run_id")==source["run"]
         and job.get("head_sha")==source["source_qa_sha"] and job.get("head_branch")==source["branch"]
         and type(job.get("run_attempt")) is int and job["run_attempt"]==1
         and job.get("status")=="completed" and job.get("conclusion")=="success",
         "Source sidecar exact job identity or result differs")
    steps=job.get("steps")
    need(isinstance(steps,list) and len(steps)==len(SOURCE_STEPS)
         and all(type(step.get("number")) is int and step.get("status")=="completed"
                 and step.get("conclusion")=="success" for step in steps)
         and [(step["number"],step["name"]) for step in steps]==list(SOURCE_STEPS),
         "Source sidecar numbered step inventory differs")
    for artifact,label in ((bundle,"bundle"),(proof,"proof")):
        expected=source[label]
        actions.validate_artifact(artifact,run_id=source["run"],source=source["source_qa_sha"],
                                  artifact_id=expected["id"],name=expected["name"],
                                  digest=expected["sha256"])
        wr=artifact.get("workflow_run",{})
        need(type(artifact.get("size_in_bytes")) is int and artifact["size_in_bytes"]==expected["archive_bytes"]
             and wr.get("head_branch")==source["branch"] and wr.get("repository_id")==pin["repository_id"]
             and wr.get("head_repository_id")==pin["repository_id"],
             "Source sidecar exact archive identity differs: "+label)

def fetch_versioned(verify,actions,pin,tmp):
    q=pin["qa"]; base=f"repos/{REPO}/actions"; api=actions.api
    run=api(f"{base}/runs/{q['run']}")
    jobs=exact_jobs(api,q["run"],q["attempt"])
    cloud=api(f"{base}/runs/{q['cloud_run']}")
    cloud_jobs=exact_jobs(api,q["cloud_run"],q["attempt"])
    art=api(f"{base}/artifacts/{q['artifact']['id']}")
    verify.validate_actions_metadata(pin,run,jobs,art,cloud,cloud_jobs)
    archive=tmp/"rc3-qa.zip"
    record=q["artifact"]
    download_archive(archive,record["id"],record["archive_sha256"],record["archive_bytes"])
    verify.validate_archive(archive.read_bytes(),pin)

def fetch_source(verify,actions,proof,pin,old_pin,tmp):
    source=metadata_crosslinks(pin,old_pin);base=f"repos/{REPO}/actions";api=actions.api
    run=api(f"{base}/runs/{source['run']}")
    jobs=exact_jobs(api,source["run"],source["attempt"])
    bundle=api(f"{base}/artifacts/{source['bundle']['id']}")
    report=api(f"{base}/artifacts/{source['proof']['id']}")
    validate_original_source_metadata(actions,pin,run,jobs,bundle,report)
    for label in ("bundle","proof"):
        record=source[label]
        download_archive(tmp/(label+".zip"),record["id"],record["sha256"],record["archive_bytes"])
    actions.unzip(tmp/"bundle.zip",tmp/"bundle",["Nexora.exe"],["Nexora.exe"])
    files=("marketplace-source-qa/integration-proof.json",
           "marketplace-source-qa/verified-vehicle-sidecar.json",
           "marketplace-source-qa/native-entitlement-denial.json",
           "stable-user-qa/stable-user-native-report.json")
    actions.unzip(tmp/"proof.zip",tmp/"proof",["marketplace-source-qa","stable-user-qa"],list(files))
    outer=proof.read_file(tmp/"bundle"/"Nexora.exe",proof.MAX_APP)
    need(len(outer)==source["outer"]["size"] and sha(outer)==source["outer"]["sha256"],
         "Authenticated source outer bytes differ")
    paths=[tmp/"proof"/name for name in files]
    report_bytes=proof.read_file(paths[1],1_000_000)
    need(sha(report_bytes)==source["verified_source_sidecar_json_sha256"],
         "Exact original sidecar proof digest differs")
    integ,side,denial,native=[proof.strict_json(path) for path in paths]
    need(side.get("sha256")==source["sidecar"]["sha256"] and
         side.get("size_bytes")==source["sidecar"]["size"],
         "Source sidecar exact hash/length differs")
    extracted=proof.validate_source_bundle(outer,integ,side,native,denial,source["source_qa_sha"])
    offset=source["sidecar"]["offset"]
    need(type(offset) is int and offset>0 and outer[offset:offset+len(extracted)]==extracted
         and len(extracted)==source["sidecar"]["size"] and sha(extracted)==source["sidecar"]["sha256"]
         and proof.is_pe(extracted),"Exact extracted sidecar differs")
    return extracted,report_bytes

def output_path():
    path=Path(os.environ["RUNNER_TEMP"])
    need(path.is_absolute(),"Runner temp path must be absolute")
    info=path.lstat()
    need(stat.S_ISDIR(info.st_mode) and not stat.S_ISLNK(info.st_mode)
         and not getattr(info,"st_file_attributes",0)&0x400,"Unsafe runner temp root")
    return path/"rc3-protected-build-inputs"

def inputs(root,approved_sha,approved_marker):
    # Fast stage guard before bootstrapping any checkout module.
    need(os.environ.get("GITHUB_ACTIONS")=="true" and os.environ.get("RUNNER_ENVIRONMENT")=="github-hosted"
         and os.environ.get("GITHUB_REPOSITORY")==REPO and os.environ.get("GITHUB_REF")=="refs/heads/main"
         and os.environ.get("GH_TOKEN") and os.environ.get("GH_HOST","github.com")=="github.com"
         and not os.environ.get("NEXORA_GOOGLE_DESKTOP_SECRET") and not os.environ.get("NEXORA_UPDATE_SIGNING_KEY"),
         "Trusted hosted credential-free artifact fetch only")
    binding=marker_module(root,approved_sha)
    binding.authenticate(root,os.environ,approved_sha,approved_marker)
    verify,actions,proof,pin,old_pin=load_trusted_helpers(root,binding,approved_sha)
    output=output_path()
    need(not output.exists() and not output.is_symlink(),"Stage input destination already exists")
    with tempfile.TemporaryDirectory(prefix="rc3-authenticated-inputs-",dir=output.parent) as folder:
        tmp=Path(folder)
        fetch_versioned(verify,actions,pin,tmp)
        sidecar,sideproof=fetch_source(verify,actions,proof,pin,old_pin,tmp)
        # Publish runner-local input files only once all verification succeeds.
        output.mkdir(exist_ok=False)
        with (output/SIDE_NAME).open("xb") as f:f.write(sidecar)
        with (output/SIDE_PROOF).open("xb") as f:f.write(sideproof)
    print("Exact versioned unsigned QA and original reviewed source sidecar authenticated.")
    print("No release, signing, OAuth use or executable invocation.")

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--approved-controller-sha",required=True)
    parser.add_argument("--approved-review-marker-sha256",required=True)
    args=parser.parse_args()
    inputs(ROOT,args.approved_controller_sha,args.approved_review_marker_sha256)

if __name__=="__main__":main()
