"""Trusted controller input authentication. GitHub read-only token, no candidate code.
The caller must specify independently approved run ID, head SHA, workflow path,
job and exact artifact ID/digest; this tool does not accept latest artifacts.
"""
import argparse, hashlib, json, os, re, stat, subprocess, tempfile, zipfile, threading
from pathlib import Path, PurePosixPath

REPO="Sh1kami/NEXORA"
MAX_ARCHIVE=750_000_000
MAX_MEMBER=250_000_000
def need(value,message):
    if not value:raise ValueError(message)
def hexval(value,n):return isinstance(value,str) and re.fullmatch(f"[0-9a-f]{{{n}}}",value)
def api(path):
    need(path.startswith(f"repos/{REPO}/"),"Unexpected GitHub API scope")
    result=subprocess.run(["gh","api",path],capture_output=True,check=True,timeout=60)
    need(len(result.stdout)<=5_000_000,"GitHub response too large")
    return json.loads(result.stdout)
def validate_run(run,jobs,*,source,branch,workflow,run_id,attempt,event,job,steps):
    need(run.get("id")==run_id and run.get("head_sha")==source and run.get("head_branch")==branch and run.get("path")==workflow,
         "Run not bound to approved source/workflow")
    need(run.get("event")==event and run.get("run_attempt")==attempt and run.get("conclusion")=="success" and run.get("status")=="completed","Run not successful exact attempt")
    need(run.get("repository",{}).get("full_name")==REPO and run.get("head_repository",{}).get("full_name")==REPO,"Unexpected repository/fork")
    matches=[j for j in jobs if j.get("name")==job]
    need(len(matches)==1 and matches[0].get("conclusion")=="success","Mandatory job missing/not successful")
    for name in steps:
        matches2=[s for s in matches[0].get("steps",[]) if s.get("name")==name]
        need(len(matches2)==1 and matches2[0].get("conclusion")=="success","Mandatory step unsuccessful: "+name)
def validate_artifact(a,*,run_id,source,artifact_id,name,digest):
    need(a.get("id")==artifact_id and a.get("name")==name and a.get("expired") is False,"Artifact identity differs")
    need(a.get("digest")=="sha256:"+digest,"Artifact digest differs")
    owner=a.get("workflow_run",{})
    need(owner.get("id")==run_id and owner.get("head_sha")==source,"Artifact not from exact run/source")
    need(type(a.get("size_in_bytes")) is int and 0<a["size_in_bytes"]<=MAX_ARCHIVE,"Artifact size outside bounds")
def unzip(archive,output,allowed_prefixes,required_files):
    output.mkdir(exist_ok=False)
    total=0;seen=set()
    with zipfile.ZipFile(archive) as z:
        for info in z.infolist():
            raw=info.filename;path=PurePosixPath(raw)
            normalized=path.as_posix().rstrip("/")
            parts=raw.rstrip("/").split("/")
            reserved={"CON","PRN","AUX","NUL",*(f"COM{i}" for i in range(1,10)),*(f"LPT{i}" for i in range(1,10))}
            need(not path.is_absolute() and all(x not in ("",".","..") and len(x)<=200 and not x.endswith((".", " ")) and x.split(".")[0].upper() not in reserved for x in parts) and "\\" not in raw and ":" not in raw and "\0" not in raw,"Unsafe archive pathname")
            need(normalized.casefold() not in seen,"Duplicate/colliding archive member")
            seen.add(normalized.casefold())
            need(any(normalized==p.rstrip("/") or normalized.startswith(p.rstrip("/")+"/") for p in allowed_prefixes),"Unexpected archive member")
            mode=(info.external_attr>>16)&0xffff
            need(not stat.S_ISLNK(mode) and not info.flag_bits&1,"Unsafe archive member type")
            target=output.joinpath(*path.parts)
            if info.is_dir():
                target.mkdir(parents=True,exist_ok=True);continue
            need(stat.S_IFMT(mode) in (0,stat.S_IFREG) and 0<=info.file_size<=MAX_MEMBER,"Oversized/nonregular archive member")
            total+=info.file_size;need(total<=MAX_ARCHIVE,"Archive expands beyond bound")
            target.parent.mkdir(parents=True,exist_ok=True)
            count=0
            with z.open(info) as inp,target.open("xb") as out:
                for block in iter(lambda:inp.read(1024*1024),b""):
                    count+=len(block);need(count<=info.file_size,"Member expanded beyond advertised length")
                    out.write(block)
            need(count==info.file_size,"Truncated archive member")
    need(all((output/path).is_file() for path in required_files),"Required artifact member missing")
def main():
    parser=argparse.ArgumentParser()
    for arg in ("source","branch","workflow","event","job","name","digest"):parser.add_argument("--"+arg,required=True)
    for arg in ("run-id","attempt","artifact-id"):parser.add_argument("--"+arg,type=int,required=True)
    parser.add_argument("--step",action="append",required=True);parser.add_argument("--allow",action="append",required=True);parser.add_argument("--require",action="append",required=True)
    parser.add_argument("--output",type=Path,required=True);a=parser.parse_args()
    need(os.environ.get("GITHUB_ACTIONS")=="true" and os.environ.get("GITHUB_REF")=="refs/heads/main" and os.environ.get("GITHUB_REPOSITORY")==REPO,"Trusted main hosted controller only")
    need(os.environ.get("RUNNER_ENVIRONMENT")=="github-hosted" and not os.environ.get("NEXORA_UPDATE_SIGNING_KEY") and not os.environ.get("NEXORA_GOOGLE_DESKTOP_SECRET"),"Never fetch artifacts with signing or OAuth secret")
    need(hexval(a.source,40) and hexval(a.digest,64) and min(a.run_id,a.attempt,a.artifact_id)>0,"Invalid approved input")
    base=f"repos/{REPO}/actions";run=api(f"{base}/runs/{a.run_id}")
    js=api(f"{base}/runs/{a.run_id}/attempts/{a.attempt}/jobs?per_page=100")
    need(js.get("total_count")==len(js.get("jobs",[])) and len(js["jobs"])<=100,"Incomplete jobs pagination")
    validate_run(run,js["jobs"],source=a.source,branch=a.branch,workflow=a.workflow,run_id=a.run_id,attempt=a.attempt,event=a.event,job=a.job,steps=a.step)
    art=api(f"{base}/artifacts/{a.artifact_id}")
    validate_artifact(art,run_id=a.run_id,source=a.source,artifact_id=a.artifact_id,name=a.name,digest=a.digest)
    with tempfile.TemporaryDirectory(prefix="rc2-artifact-") as tmp:
      archive=Path(tmp)/"payload.zip"
      # CLI handles the authenticated API redirect. No untrusted output is executed,
      # no auth token is printed, and the exact downloaded archive digest is checked.
      with archive.open("xb") as out:
        with subprocess.Popen(["gh","api",f"{base}/artifacts/{a.artifact_id}/zip"],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL) as proc:
          count=0;hasher=hashlib.sha256();timer=threading.Timer(180,proc.kill);timer.start()
          try:
            for block in iter(lambda:proc.stdout.read(1024*1024),b""):
              count+=len(block)
              if count>MAX_ARCHIVE:proc.kill();raise ValueError("Download too large")
              hasher.update(block);out.write(block)
            need(proc.wait(timeout=20)==0,"Artifact download failed")
          finally:timer.cancel()
      need(hasher.hexdigest()==a.digest and count==art["size_in_bytes"],"Archive bytes do not match approved digest and size")
      unzip(archive,a.output,a.allow,a.require)
    print("Exact approved Actions artifact and required safe members verified.")
if __name__=="__main__":main()
