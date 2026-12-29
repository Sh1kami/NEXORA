"""RC5 local signed apply + actual old recovery, hosted Windows disposable only.

Invoked exclusively after the separate Node controller validates the reviewed
marker, exact package proof, Ed25519 signatures and all frozen prior identities.
No external release write or real user data. The actual legacy run_one checks
are imported byte-identically from the pinned trusted controller source.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
import subprocess
import stat
import zipfile

INACTIVE = False
VERSION = "1.0.0-rc.5"
PRIOR = ("0.6.0-rc.14", "1.0.0-rc.1", "1.0.0-rc.2", "1.0.0-rc.3", "1.0.0-rc.4")
HELPER_SHA = "b60dbb28be0ffee6f67789d488a852e3b840be8a6b220999a3055c994d5eccf3"
PIN_SHA = "4928af1a6937c7fc634c88b11a1bc4043fffad35491eba1c132b5d2b5910e093"
APPROVED_MARKER_SHA = "1d88c3da7fbffc28bba3917e2532c4885b86a2d0840f95c28fc9b7b6c84d2f2f"
SIGNED_NAMES = ("Nexora.exe","update.exe","update-recovery.exe","Nexora-Setup.exe",
                "update-manifest.json","update-manifest.sig","SHA256SUMS.txt","SHA256SUMS.sig")
MAX_SIGNED_ARCHIVE = 300_000_000
ROLLBACK = ("restoredOldBinaries", "preservedReceipt", "preservedDbMedia",
            "rollbackHistory", "journalCleared", "secondRecoveryIdempotent")


def need(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def exact_scope(candidate, work, report, runner):
    need(work.is_relative_to(runner) and work.name.startswith("nexora-rc5-signed-upgrade-"),
         "Wrong disposable runner root")
    need(candidate.is_relative_to(runner) and not candidate.is_relative_to(work)
         and not work.is_relative_to(candidate), "Wrong candidate scope")
    need(report.parent == work and report.name == "inner.json" and not report.exists(),
         "Wrong internal report destination")


def scoped_existing(path, runner, is_directory=False):
    # Explicitly reject symlink/reparse/alias components; no sibling escape.
    need(path.is_absolute() and path != runner and path.is_relative_to(runner),
         "Input outside disposable runner")
    target=path
    while target != runner:
        st=target.lstat()
        need(not stat.S_ISLNK(st.st_mode)
             and not getattr(st,"st_file_attributes",0)&getattr(stat,"FILE_ATTRIBUTE_REPARSE_POINT",0x400),
             "Input symlink/reparse point")
        need(target.resolve(strict=True)==target,"Aliased disposable input path")
        need(target.is_dir() if target!=path or is_directory else target.is_file(),"Wrong input type")
        target=target.parent
    return path


def verify_signed_archive(archive,candidate,signed_proof,runner,state,expected_sha,expected_size,proof_sha):
    """Check exact ZIP member bytes against extracted candidate and signed proof.
    No extraction/execution or network. Caller authenticates exact sign metadata
    and separately owner-approved immutable marker before using this verifier.
    """
    for p in (archive,signed_proof):
        scoped_existing(p,runner);need(not p.is_relative_to(candidate),"Proof or archive inside candidate")
    scoped_existing(candidate,runner,is_directory=True)
    need(archive.name=="signed-artifact.zip" and signed_proof.name=="signed-proof.json" and candidate.name=="signed",
         "Unexpected signed artifact path")
    need(type(expected_size) is int and 0<expected_size<=MAX_SIGNED_ARCHIVE
         and archive.stat().st_size==expected_size and digest(archive)==expected_sha,
         "Exact authenticated signed archive bytes differ")
    need(set(state)==set(SIGNED_NAMES) and all(isinstance(v,str) and re.fullmatch("[0-9a-f]{64}",v) for v in state.values()),
         "Exact eight signed file hashes required")
    need(signed_proof.stat().st_size<=256_000 and digest(signed_proof)==proof_sha,
         "Exact signed proof bytes differ")
    expected={"signed/"+k:(candidate/k,state[k],250_000_000 if k=="Nexora-Setup.exe" else 120_000_000)
              for k in SIGNED_NAMES}
    expected["signed-proof.json"]=(signed_proof,proof_sha,256_000)
    need({p.name for p in candidate.iterdir()}==set(SIGNED_NAMES),"Unexpected extracted candidate members")
    with zipfile.ZipFile(archive) as z:
        entries=z.infolist()
        need(len(entries)==len(expected)==9 and {e.filename for e in entries}==set(expected),
             "Unexpected or duplicate signed archive members")
        for e in entries:
            local,sha,maximum=expected[e.filename];scoped_existing(local,runner)
            need(not e.is_dir() and stat.S_IFMT(e.external_attr>>16) in (0,stat.S_IFREG) and not e.flag_bits&1
                 and 0<e.file_size<=maximum and local.stat().st_size==e.file_size,
                 "Unexpected signed archive member type/size")
            h=hashlib.sha256();count=0
            with z.open(e) as f:
                for chunk in iter(lambda:f.read(1024*1024),b""):
                    count+=len(chunk);need(count<=e.file_size,"Oversized signed archive member");h.update(chunk)
            need(count==e.file_size and h.hexdigest()==sha and digest(local)==sha,
                 "Signed archive member differs from approved/extracted bytes: "+e.filename)
    need(archive.stat().st_size==expected_size and digest(archive)==expected_sha,"Signed archive changed during verification")


def verify_helper():
    file = Path(__file__).resolve().with_name("stable_upgrade_rehearsal.py")
    need(file.is_file() and not file.is_symlink() and digest(file) == HELPER_SHA,
         "Trusted stable updater rehearsal bytes changed")
    # No unverified bytecode from checkout. The parent sets no-write; compile
    # exact canonical source directly to avoid a stale .pyc shadow.
    from types import ModuleType
    module = ModuleType("stable_upgrade_rehearsal")
    module.__file__ = str(file)
    source = file.read_bytes()
    need(hashlib.sha256(source).hexdigest() == HELPER_SHA, "Trusted source changed")
    exec(compile(source, str(file), "exec"), module.__dict__)
    return module


def rollback_one(h, prior, work, old, pin):
    h.verified_prior(prior, pin)
    work.mkdir(exist_ok=False)
    installation = work / "isolated installation"
    installation.mkdir()
    env = h.safe_source_environment(work / "profile")
    for n in (h.APP,h.UPDATER,h.RECOVERY):
        shutil.copy2(prior/n,installation/n)
    control = installation / ".nexora-update"
    control.mkdir()
    receipt = (control/"installed-manifest.json", control/"installed-manifest.sig")
    for s,d in zip(("update-manifest.json","update-manifest.sig"),receipt):
        shutil.copy2(prior/s,d)
    db=installation/"nexora-data"/"ledger.sqlite3"
    h.seed_database(db,pin)
    media=db.parent/"photos"/"release-qa-sentinel.bin"
    media.parent.mkdir()
    media.write_bytes(b"RC5 rollback synthetic sentinel, no user content")
    tracked = tuple(installation/n for n in (h.APP,h.UPDATER,h.RECOVERY)) + receipt + (db,media)
    before = {p:digest(p) for p in tracked}
    recovery=installation/h.RECOVERY
    history=h.command(recovery,env,"--history",expected_status="ready")
    need(history.get("current_version")==old and history.get("history")==[], "Unexpected prior history")
    for n in (h.APP,h.UPDATER):
        shutil.copy2(installation/n,control/(n+".backup"))
        # Model an interrupted replace in a synthetic isolated installation.
        # These are inert bytes; the untouched exact old recovery is the only
        # process invoked, and restores the actual old executables.
        (installation/n).write_bytes(b"offline simulated interrupted replacement")
    need(all(digest(installation/n)!=before[installation/n] for n in (h.APP,h.UPDATER)),
         "Fault fixture did not replace binaries")
    journal=control/"transaction.json"
    with journal.open("x",encoding="utf-8") as stream:
        json.dump({"old_app":True,"old_updater":True,"change_app":True,"change_updater":True},stream)
    h.command(recovery,env,"--recover",expected_status="rolled_back")
    need(all(digest(p)==before[p] for p in tracked),"Old recovery changed tracked bytes or failed rollback")
    h.verify_database(db,pin["schema"])
    need(not journal.exists(),"Rollback left transaction journal")
    result=h.command(recovery,env,"--history",expected_status="ready")
    need(result.get("current_version")==old and len(result.get("history",[]))==1
         and result["history"][0].get("result")=="rollback","Wrong rollback history")
    saved=result["history"]
    h.command(recovery,env,"--recover",expected_status="up_to_date")
    again=h.command(recovery,env,"--history",expected_status="ready")
    need(again.get("current_version")==old and again.get("history")==saved
         and not journal.exists() and all(digest(p)==before[p] for p in tracked),
         "Second recovery was not idempotent")
    h.verify_database(db,pin["schema"])
    return {"prior_source_sha":pin["source_sha"],"prior_app_sha256":before[installation/h.APP],
            "prior_recovery_sha256":before[recovery],"checks":dict.fromkeys(ROLLBACK,True)}


def main():
    need(not INACTIVE,"Inactive review-only proposal")
    need(os.name=="nt" and os.environ.get("GITHUB_ACTIONS")=="true"
         and os.environ.get("RUNNER_ENVIRONMENT")=="github-hosted"
         and os.environ.get("GITHUB_REPOSITORY")=="Sh1kami/NEXORA"
         and os.environ.get("GITHUB_REF")=="refs/heads/main"
         and os.environ.get("GITHUB_EVENT_NAME")=="workflow_dispatch"
         and os.environ.get("GITHUB_WORKFLOW_REF")=="Sh1kami/NEXORA/.github/workflows/rc5-signed-rehearsal.yml@refs/heads/main"
         and os.environ.get("GITHUB_REPOSITORY_ID")=="1493284579" and os.environ.get("GITHUB_RUN_ATTEMPT")=="1"
         and not any(os.environ.get(k) for k in ("NEXORA_UPDATE_SIGNING_KEY","NEXORA_GOOGLE_CLIENT_ID","NEXORA_GOOGLE_DESKTOP_SECRET","GH_TOKEN","GITHUB_TOKEN","QA_ARTIFACT_TOKEN","ACTIONS_RUNTIME_TOKEN","ACTIONS_ID_TOKEN_REQUEST_TOKEN"))
         and __debug__,
         "Disposable hosted Windows only")
    need(len(sys.argv)==13,"Explicit verified rehearsal context required")
    candidate,work,report=map(Path,sys.argv[1:4])
    pins,state=json.loads(sys.argv[4]),json.loads(sys.argv[5])
    marker_sha,pin_sha,signed_proof_sha=sys.argv[6:9]
    archive,signed_proof=map(Path,sys.argv[9:11])
    archive_sha,size_text=sys.argv[11:13]
    need(re.fullmatch("[1-9][0-9]{0,8}",size_text),"Exact signed archive byte count required")
    archive_size=int(size_text)
    runner=Path(os.environ["RUNNER_TEMP"]).resolve()
    exact_scope(candidate,work,report,runner)
    scoped_existing(work,runner,is_directory=True)
    scoped_existing(candidate,runner,is_directory=True)
    need(all(re.fullmatch("[0-9a-f]{64}",x) for x in (marker_sha,pin_sha,signed_proof_sha,archive_sha)),
         "Exact provenance hashes required")
    need(pin_sha==PIN_SHA,"Pin digest mismatch")
    pin_path=Path(__file__).resolve().with_name("rc5-signed-rehearsal-pins.json")
    canonical=pin_path.read_bytes()
    if b"\r" in canonical:
        need(canonical==canonical.replace(b"\r\n",b"\n").replace(b"\n",b"\r\n"),
             "Mixed pin checkout bytes")
        canonical=canonical.replace(b"\r\n",b"\n")
    need(hashlib.sha256(canonical).hexdigest()==PIN_SHA and json.loads(canonical)==pins,
         "Pin provenance or content mismatch")
    controller=os.environ.get("GITHUB_SHA","")
    need(re.fullmatch("[a-f0-9]{40}",controller),"Exact true controller SHA required")
    root=Path(__file__).resolve().parent.parent
    need(subprocess.check_output(["git","rev-parse","HEAD"],cwd=root,text=True,timeout=30).strip()==controller,
         "Real controller HEAD differs")
    marker_raw=subprocess.check_output(["git","show","HEAD:packaging/rc5-approved-signed-rehearsal.json"],cwd=root,timeout=30)
    need(hashlib.sha256(marker_raw).hexdigest()==marker_sha==APPROVED_MARKER_SHA,"Approved canonical marker bytes differ")
    marker=json.loads(marker_raw)
    need(marker.get("approved") is True and marker.get("reset_native_qa") is True and pins.get("reset_native_qa") is True and marker.get("publish_authorized") is False and marker.get("production_release_authorized") is False and marker.get("oauth_build_approved") is False and marker.get("sign_approved") is False and controller==os.environ.get("RC5_APPROVED_CONTROLLER_SHA") and marker_sha==os.environ.get("RC5_APPROVED_MARKER_SHA256")
         and marker.get("candidate_source_sha")==pins["candidate_source_sha"]
         and marker.get("source_check")==pins["source_check"]
         and marker.get("sign_artifact_sha256")==archive_sha
         and marker.get("sign_artifact_size")==archive_size
         and marker.get("signed_proof_sha256")==signed_proof_sha,"Exact marker provenance differs")
    need(state==pins["signed_candidate"] and all(marker.get(k)==v for k,v in pins["actual_signer"].items()),"Exact actual signer proof pin differs")
    need(pins["candidate_version"]==VERSION and sorted(pins["priors"])==sorted(PRIOR),"Wrong version or priors")
    verify_signed_archive(archive,candidate,signed_proof,runner,state,archive_sha,archive_size,signed_proof_sha)
    h=verify_helper()
    need(h.candidate_state(candidate)==state,"Candidate exact bytes mismatch")
    legacy={}
    for old in PRIOR:
        pin=pins["priors"][old]
        prior=work/("published-"+old)
        rollback=rollback_one(h,prior,work/("rollback-"+old),old,pin)
        actual=h.run_one(prior,candidate,work/("apply-"+old),old,pin,VERSION,state)
        need(actual["checks"]==dict.fromkeys(h.CHECKS,True),"Incomplete old actual apply proof")
        legacy[old]={"rollback":rollback,"apply":actual}
        need(h.candidate_state(candidate)==state,"Candidate mutated during rehearsal")
    verify_signed_archive(archive,candidate,signed_proof,runner,state,archive_sha,archive_size,signed_proof_sha)
    with report.open("x",encoding="utf-8") as out:
        json.dump({"schema":1,"source_sha":pins["candidate_source_sha"],"controller_sha":controller,
                   "version":VERSION,"reset_native_qa":True,"candidate":state,"marker_sha256":marker_sha,"pin_sha256":pin_sha,
                   "signed_proof_sha256":signed_proof_sha,"signed_archive_sha256":archive_sha,
                   "signed_archive_bytes":archive_size,"legacy":legacy,
                   "host":"github-hosted-windows","status":"verified"},out,indent=2)
        out.write("\n")

if __name__=="__main__":
    main()
