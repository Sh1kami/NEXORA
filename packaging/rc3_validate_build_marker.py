"""RC3 stage-1 build-only authorization validator, no network or credentials.
Not an approval. No marker is created by this program. Only a separately
reviewed exact committed true build-only marker and an owner-approved
protected environment may permit stage 1.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess

REPO = "Sh1kami/NEXORA"
REPO_ID = "1493284579"
WORKFLOW = ".github/workflows/rc3-protected-oauth-build.yml"
MARKER = "packaging/rc3-protected-oauth-build-review.json"
SOURCE = "7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf"
SOURCE_TREE = "c4cc1868642b58714f6478b0fd4c55e48a771880"
QA = "0731aa50fd51bef9eb686bdc508ef9b3181cecea"
PIN = "packaging/rc3-versioned-evidence-pin.json"
PIN_HASH = "5a6844ab0f6b63b9ff106956c1461e1cbefac32dc59e524f14c9741a022a6513"
VERIFIER = "packaging/rc3_verify_versioned_evidence.py"
VERIFIER_HASH = "26da5da5b604c6e063cbcdd7ead19dc3caf03d425ce5a37180d71415a3f36760"
ENVIRONMENT = "rc2-oauth-build"  # separate live main-only owner review required
MAX_MARKER = 16384

def need(condition, message):
    if not condition:
        raise ValueError(message)

def hash256(data):
    return hashlib.sha256(data).hexdigest()

def exact_hex(value, length):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{%d}" % length, value) is not None

def exact_positive(value):
    return isinstance(value, str) and re.fullmatch(r"[1-9][0-9]{0,19}", value) is not None

def strict_json(raw):
    def pairs(items):
        result = {}
        for key, value in items:
            need(key not in result, "Duplicate review marker key")
            result[key] = value
        return result
    def reject_constant(_):
        raise ValueError("Invalid JSON constant")
    result = json.loads(raw.decode("utf-8"), object_pairs_hook=pairs,
                        parse_constant=reject_constant)
    need(type(result) is dict, "Marker is not an object")
    return result

def expected_marker():
    # Exact stage-1-only schema. This function validates an independently
    # approved marker; it does not write such a marker or give approval.
    return {
        "schema": 1,
        "purpose": "RC3_PROTECTED_UNSIGNED_OAUTH_BUILD_ONLY",
        "environment": ENVIRONMENT,
        "production_release_authorized": False,
        "oauth_build_approved": True,
        "unsigned_test_approved": False,
        "sign_approved": False,
        "rehearsal_approved": False,
        "publish_approved": False,
        "candidate_source": SOURCE,
        "candidate_tree": SOURCE_TREE,
        "qa_source": QA,
        "qa_run": 51921694998,
        "qa_attempt": 1,
        "qa_artifact_id": 17902142810,
        "qa_archive_sha256": "fb4f4fd0b199ac1a398dd7f9af7c2e198a829cc5764ead017f55efaad757a932",
        "vexora_source_qa": "595f272bbced8b30e4cf7046819112831e5b2815",
        "vexora_source_run": 51820613020,
        "vexora_sidecar_sha256": "4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c",
        "vexora_source_proof_sha256": "b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692",
        "evidence_pin_sha256": PIN_HASH,
        "evidence_verifier_sha256": VERIFIER_HASH,
    }

def validate_marker(raw, expected_hash):
    need(type(raw) is bytes and 0 < len(raw) <= MAX_MARKER, "Unsafe marker bytes")
    need(exact_hex(expected_hash, 64) and hash256(raw) == expected_hash,
         "Canonical committed marker digest differs from owner-reviewed dispatch")
    marker = strict_json(raw)
    expected = expected_marker()
    need(set(marker) == set(expected), "Review marker key set differs")
    for key, wanted in expected.items():
        need(type(marker[key]) is type(wanted) and marker[key] == wanted,
             "Unapproved marker field: " + key)
    return marker

def validate_context(env, approved_controller_sha):
    need(exact_hex(approved_controller_sha, 40),
         "Invalid independently reviewed controller SHA")
    for key, value in {
        "GITHUB_ACTIONS": "true",
        "RUNNER_ENVIRONMENT": "github-hosted",
        "GITHUB_REPOSITORY": REPO,
        "GITHUB_REPOSITORY_ID": REPO_ID,
        "GITHUB_REF": "refs/heads/main",
        "GITHUB_REF_TYPE": "branch",
        "GITHUB_EVENT_NAME": "workflow_dispatch",
        "GITHUB_WORKFLOW_REF": REPO + "/" + WORKFLOW + "@refs/heads/main",
        "GITHUB_SHA": approved_controller_sha,
        "GITHUB_WORKFLOW_SHA": approved_controller_sha,
        "GITHUB_RUN_ATTEMPT": "1",
    }.items():
        need(env.get(key) == value, "Protected controller context differs: " + key)
    need(exact_positive(env.get("GITHUB_RUN_ID")), "Invalid hosted run ID")
    need(not env.get("NEXORA_GOOGLE_DESKTOP_SECRET")
         and not env.get("NEXORA_UPDATE_SIGNING_KEY"),
         "No OAuth/signing credential in trusted marker-validation or artifact fetch")
    # GH_TOKEN permitted only for the read-only trusted fetch step.
    return {"controller_sha": approved_controller_sha,
            "build_run": int(env["GITHUB_RUN_ID"]), "build_attempt": 1}

def git(repo, *args):
    # Trusted controller checkout, no arbitrary source path supplied by user.
    p = subprocess.run(["git", "-C", str(repo), *args], check=True,
                       stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                       timeout=30)
    need(len(p.stdout) <= 2_000_000, "Git output exceeds bound")
    return p.stdout

def ordinary_path(repo, relative):
    path = repo / relative
    root = repo.resolve(strict=True)
    # Reject symlink or junction/reparse tricks in every component.
    cur = path
    while cur != repo:
        info = cur.lstat()
        need(not stat.S_ISLNK(info.st_mode)
             and not getattr(info, "st_file_attributes", 0) & 0x400,
             "Unsafe checkout path")
        cur = cur.parent
    need(path.resolve(strict=True).is_relative_to(root) and
         stat.S_ISREG(path.stat().st_mode) and path.is_file(),
         "Not an ordinary committed file")
    return path

def exact_working_bytes(canonical, working):
    # Git checkout with core.autocrlf may convert LF to whole-file CRLF.
    # Never tolerate mixed line endings, a BOM, or arbitrary normalization.
    return working == canonical or (
        b"\r" not in canonical and working == canonical.replace(b"\n", b"\r\n")
    )

def committed_bytes(repo, head, relative, maximum):
    path = ordinary_path(repo, relative)
    need(0 < path.stat().st_size <= 2 * maximum, "Unsafe checkout file size")
    canonical = git(repo, "show", f"{head}:{relative}")
    need(0 < len(canonical) <= maximum, "Unsafe committed file size")
    working = path.read_bytes()
    need(exact_working_bytes(canonical, working),
         "Working file differs from canonical Git blob")
    return canonical

def authenticate(repo, env, approved_sha, approved_marker_sha256):
    context = validate_context(env, approved_sha)
    repo = Path(repo).absolute()
    info = repo.lstat()
    need(stat.S_ISDIR(info.st_mode) and not stat.S_ISLNK(info.st_mode)
         and not getattr(info, "st_file_attributes", 0) & 0x400
         and repo.resolve(strict=True) == repo, "Unsafe controller checkout root")
    need(Path(git(repo, "rev-parse", "--show-toplevel").decode("utf-8").strip()).resolve(strict=True) == repo,
         "Controller Git top-level differs")
    need(git(repo, "rev-parse", "HEAD").decode("ascii").strip() == approved_sha,
         "Controller checkout differs from reviewed dispatch SHA")
    need(not git(repo, "status", "--porcelain", "--untracked-files=all").strip(),
         "Controller checkout modified or contains untracked files")
    for path, digest, limit in ((PIN, PIN_HASH, 65536),
                               (VERIFIER, VERIFIER_HASH, 65536)):
        need(hash256(committed_bytes(repo, approved_sha, path, limit)) == digest,
             "Reviewed preflight bytes differ")
    raw = committed_bytes(repo, approved_sha, MARKER, MAX_MARKER)
    marker = validate_marker(raw, approved_marker_sha256)
    tree = git(repo, "rev-parse", "HEAD^{tree}").decode("ascii").strip()
    need(exact_hex(tree, 40), "Controller tree identity missing")
    return marker, dict(context, controller_tree=tree)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--approved-controller-sha", required=True)
    parser.add_argument("--approved-review-marker-sha256", required=True)
    args = parser.parse_args()
    # Never use a caller-provided repository path.
    repo = Path(__file__).absolute().parents[1]
    authenticate(repo, os.environ, args.approved_controller_sha,
                 args.approved_review_marker_sha256)
    print("Exact build-only committed review marker validated. Not signing or release authorization.")

if __name__ == "__main__":
    main()
