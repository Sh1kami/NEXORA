"""Reviewed RC5 Windows-check-only marker and controller binding.
No credentials, network, package publication, signing, or repository mutation.
"""
from __future__ import annotations
import argparse, hashlib, json, os, re, subprocess
from pathlib import Path

MARKER = "packaging/rc5-protected-windows-check-review.json"
WORKFLOW = ".github/workflows/rc5-protected-windows-check.yml"
SOURCE = "6699a99e25f2aacb98e293d3efe3298ba28c7ed4"
TREE = "72fe591ac4178f3b4308270cb3d1be96ab87e1d1"
SOURCE_PARENT = "47fa0a85dbcc084f2f77162e9a85317a3235899a"
CONTROLLER_PARENT = "0761f35ed2236d571effb1194bab5c60aaf5db7c"
CONTROLLER_PARENT_TREE = "c8ccd7c349108d1c27e0b16cb25d826e314aa461"
REPO = "Sh1kami/NEXORA"
REPO_ID = "1493284579"
BIN_TESTS = [
    "desktop::google_drive::successful_initial_identity_does_not_depend_on_a_second_refresh",
    "desktop::google_drive::refresh_failures_do_not_confuse_outage_with_revoked_grant",
    "desktop::google_drive::google_callback_requires_the_same_state_and_expected_path",
    "desktop::google_drive::cancelled_google_attempt_does_not_start_oauth_or_cancel_next_attempt",
    "desktop::media::cloud_session_failures_do_not_claim_authentication",
    "desktop::media::unverified_session_preserves_local_data_and_staged_profile",
    "local_reset_restart::tests::restart_requires_regular_marker_at_expected_name",
    "local_reset_restart::tests::ordinary_and_tray_launches_never_wait",
    "local_reset_restart::tests::only_exact_valid_restart_arguments_are_accepted"
]
LIB_TESTS = [
    "cloud_profile::session_authenticates_exact_google_owner_before_discovery"
]
FRONTEND_TESTS = [
    "cloud-session.test.mjs",
    "friendly-actions.test.mjs",
    "identity-cosmetics.test.mjs",
    "manual-sync.test.mjs",
    "service-monitor.test.mjs"
]
def expected(approved: bool) -> dict:
    return {
        "schema": 1,
        "repository": REPO,
        "repository_id": REPO_ID,
        "controller_parent": CONTROLLER_PARENT,
        "controller_parent_tree": CONTROLLER_PARENT_TREE,
        "source_branch": "preview/rc5-login-reset-neon-qa",
        "source_commit": SOURCE,
        "source_tree": TREE,
        "source_parent": SOURCE_PARENT,
        "version": "1.0.0-rc.5",
        "environment": "rc2-oauth-build",
        "environment_id": "32141185824",
        "windows_check_approved": approved,
        "distribution_build_approved": False,
        "live_oauth_approved": False,
        "signing_approved": False,
        "publication_approved": False,
        "artifact_scope": "json-evidence-only",
        "binary_tests": BIN_TESTS,
        "library_tests": LIB_TESTS,
        "frontend_tests": FRONTEND_TESTS,
        "all_targets": True,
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
    need(git(root,"rev-parse",CONTROLLER_PARENT+"^{tree}").decode().strip()==CONTROLLER_PARENT_TREE,
         "reviewed controller parent tree differs")
    need(not git(root,"status","--porcelain","--untracked-files=no").strip(),"controller tracked files changed")
    paths=git(root,"diff-tree","--no-commit-id","--name-status","-r","HEAD").decode().splitlines()
    expected_paths={f"A\t{x}" for x in [WORKFLOW,MARKER,"packaging/rc5_validate_windows_check_marker.py"]}
    need(set(paths)==expected_paths and len(paths)==len(expected_paths),"controller change scope differs")
    for path in [WORKFLOW,MARKER,"packaging/rc5_validate_windows_check_marker.py"]:
        canonical_bytes=git(root,"show",f"{controller}:{path}")
        local=(root/path).read_bytes()
        need(local==canonical_bytes or (b"\r" not in canonical_bytes and local==canonical_bytes.replace(b"\n",b"\r\n")),
             "controller file bytes differ")
    marker=git(root,"show",f"{controller}:{MARKER}")
    check_marker(marker,args.approved_review_marker_sha256,dict(os.environ),controller)
    print("Exact main controller, fresh Windows-check-only scope and approval marker verified.")
if __name__=="__main__": main()
