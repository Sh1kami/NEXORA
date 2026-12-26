"""Reviewed RC4 Windows-check-only marker and controller binding.
No credentials, network, package publication, signing, or repository mutation.
"""
from __future__ import annotations
import argparse, hashlib, json, os, re, subprocess
from pathlib import Path

MARKER = "packaging/rc4-protected-windows-check-review.json"
WORKFLOW = ".github/workflows/rc4-protected-windows-check.yml"
SOURCE = "47fa0a85dbcc084f2f77162e9a85317a3235899a"
TREE = "5e1b278842cf6cd5ec3161647c888adf52afefbe"
SOURCE_PARENT = "7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf"
CONTROLLER_PARENT = "48ec82e5d801c3ca7ac34f94cbad43783370d95c"
REPO = "Sh1kami/NEXORA"
REPO_ID = "1493284579"
TESTS = [
    "desktop::google_drive::successful_initial_identity_does_not_depend_on_a_second_refresh",
    "desktop::google_drive::refresh_failures_do_not_confuse_outage_with_revoked_grant",
    "desktop::google_drive::google_callback_requires_the_same_state_and_expected_path",
    "desktop::google_drive::cancelled_google_attempt_does_not_start_oauth_or_cancel_next_attempt",
    "desktop::media::cloud_session_failures_do_not_claim_authentication",
    "desktop::media::unverified_session_preserves_local_data_and_staged_profile",
]
def expected(approved: bool) -> dict:
    return {
        "schema": 1,
        "repository": REPO,
        "repository_id": REPO_ID,
        "controller_parent": CONTROLLER_PARENT,
        "source_branch": "preview/rc4-protected-qa-source",
        "source_commit": SOURCE,
        "source_tree": TREE,
        "source_parent": SOURCE_PARENT,
        "version": "1.0.0-rc.4",
        "environment": "rc2-oauth-build",
        "environment_id": "32141185824",
        "windows_check_approved": approved,
        "distribution_build_approved": False,
        "live_oauth_approved": False,
        "signing_approved": False,
        "publication_approved": False,
        "artifact_scope": "json-evidence-only",
        "tests": TESTS,
    }
def canonical(data: dict) -> bytes:
    return (json.dumps(data, ensure_ascii=True, sort_keys=True, indent=2) + "\n").encode("ascii")
def need(ok: bool, message: str) -> None:
    if not ok: raise ValueError(message)
def check_marker(raw: bytes, supplied_hash: str, env: dict[str,str], controller: str) -> None:
    need(re.fullmatch(r"[0-9a-f]{40}",controller) is not None,"controller SHA format")
    need(re.fullmatch(r"[0-9a-f]{64}",supplied_hash) is not None,"marker SHA format")
    need(len(raw)<=16384 and hashlib.sha256(raw).hexdigest()==supplied_hash,"marker hash differs")
    need(raw==canonical(expected(True)),"marker is inactive or differs from exact authorized Windows-check scope")
    for key,value in {"GITHUB_REPOSITORY":REPO,"GITHUB_REPOSITORY_ID":REPO_ID,
                      "GITHUB_REF":"refs/heads/main","GITHUB_EVENT_NAME":"workflow_dispatch",
                      "GITHUB_RUN_ATTEMPT":"1","GITHUB_SHA":controller,
                      "GITHUB_WORKFLOW_SHA":controller}.items():
        need(env.get(key)==value,"actual execution binding differs: "+key)
def git(root:Path,*args:str)->bytes:
    return subprocess.run(["git","-C",str(root),*args],check=True,stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL,timeout=30).stdout
def main() -> None:
    parser=argparse.ArgumentParser()
    parser.add_argument("--approved-controller-sha",required=True)
    parser.add_argument("--approved-review-marker-sha256",required=True)
    args=parser.parse_args()
    root=Path(__file__).resolve().parents[1]
    controller=args.approved_controller_sha
    need(re.fullmatch(r"[0-9a-f]{40}",controller) is not None,"controller SHA format")
    need(git(root,"rev-parse","HEAD").decode().strip()==controller,"controller checkout differs")
    need(git(root,"rev-list","--parents","-n","1","HEAD").decode().split()==[controller,CONTROLLER_PARENT],
         "controller does not directly descend from reviewed current main")
    need(not git(root,"status","--porcelain","--untracked-files=no").strip(),"controller tracked files changed")
    paths=git(root,"diff-tree","--no-commit-id","--name-status","-r","HEAD").decode().splitlines()
    expected_paths={f"A\t{x}" for x in [WORKFLOW,MARKER,"packaging/rc4_validate_windows_check_marker.py"]}
    need(set(paths)==expected_paths and len(paths)==len(expected_paths),"controller change scope differs")
    for path in [WORKFLOW,MARKER,"packaging/rc4_validate_windows_check_marker.py"]:
        canonical_bytes=git(root,"show",f"{controller}:{path}")
        local=(root/path).read_bytes()
        need(local==canonical_bytes or (b"\r" not in canonical_bytes and local==canonical_bytes.replace(b"\n",b"\r\n")),
             "controller file bytes differ")
    marker=git(root,"show",f"{controller}:{MARKER}")
    check_marker(marker,args.approved_review_marker_sha256,dict(os.environ),controller)
    print("Exact main controller, fresh Windows-check-only scope and approval marker verified.")
if __name__=="__main__": main()
