"""Acquire one exact, already-green VEXORA Actions artifact for isolated QA.
No release fallback, no mutable branch discovery, no signed URL logging.
"""
from pathlib import Path
import argparse
import hashlib
import io
import json
import os
import stat
import struct
import subprocess
import zipfile

REPO = "Sh1kami/VEXORA"
RUN_ID = 51788388690
ARTIFACT_ID = 17849922836
BRANCH = "preview/marketplace-passive-qa"
COMMIT = "1815e1df34893a5a94ae45d4a1aa2738e7202fa7"
TREE = "01dfbc76889ba610f43999e2c3156781da18889f"
EXE = "VEXORA-0.1.0-Portable.exe"
ARTIFACT_NAME = "VEXORA-marketplace-passive-preview-x64"
ZIP_SIZE = 51956178
ZIP_SHA = "1bd431a7da49ec7000c43847e373b1651e4c0d918b97009d7af937cea2d046e8"
EXE_SIZE = 52476423
EXE_SHA = "e532de9a242d2eb2bc343bffcc68577f43f0ca6aa20871e18feedbdd1452a432"
NEXORA_BASE = "109c8aeba9038ac4e195c7ff93b567bd5d7b16d0"
NEXORA_BRANCH = "refs/heads/preview/marketplace-sidecar-native-qa"

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def strict_json(data):
    def object_pairs(pairs):
        result = {}
        for key, value in pairs:
            require(key not in result, "Duplicate JSON key")
            result[key] = value
        return result
    return json.loads(data.decode("utf-8-sig"), object_pairs_hook=object_pairs)

def sha(data):
    return hashlib.sha256(data).hexdigest()

def github_get(path, limit, timeout):
    # Official authenticated GH CLI follows the GitHub artifact HTTP redirect.
    # Never print stderr, token or signed redirects; never use another source.
    require(path.startswith("repos/" + REPO + "/actions/"), "Unexpected GitHub API path")
    require(os.environ.get("GH_TOKEN"), "Read-only GitHub Actions token missing")
    env = dict(os.environ, GH_PROMPT_DISABLED="1", GH_NO_UPDATE_NOTIFIER="1")
    result = subprocess.run(
        ["gh", "api", "--hostname", "github.com", "--method", "GET",
         "-H", "X-GitHub-Api-Version: 2022-11-28", path],
        capture_output=True, timeout=timeout, env=env, check=False)
    require(result.returncode == 0, "VEXORA Actions artifact unavailable or access denied; no fallback")
    require(len(result.stdout) <= limit, "Unexpected GitHub response length")
    return result.stdout

def verify_metadata(run, artifact):
    require(run.get("id") == RUN_ID and run.get("head_sha") == COMMIT
            and run.get("head_branch") == BRANCH and run.get("event") == "push"
            and run.get("status") == "completed" and run.get("conclusion") == "success"
            and run.get("repository",{}).get("full_name") == REPO
            and run.get("path") == ".github/workflows/marketplace-passive-qa.yml",
            "VEXORA workflow source or outcome mismatch")
    require(artifact.get("id") == ARTIFACT_ID and artifact.get("name") == ARTIFACT_NAME
            and artifact.get("expired") is False and artifact.get("size_in_bytes") == ZIP_SIZE
            and artifact.get("digest") == "sha256:" + ZIP_SHA
            and artifact.get("workflow_run",{}).get("id") == RUN_ID
            and artifact.get("workflow_run",{}).get("head_branch") == BRANCH
            and artifact.get("workflow_run",{}).get("head_sha") == COMMIT,
            "VEXORA artifact identity, source, expiry or digest mismatch")

def verify_bytes(data):
    require(len(data) == ZIP_SIZE and sha(data) == ZIP_SHA, "VEXORA ZIP mismatch")
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        entries = archive.infolist()
        require(len(entries) == 2 and sorted(x.filename for x in entries) == [EXE,"preview-proof.json"],
                "Unexpected VEXORA archive contents")
        for entry in entries:
            mode = entry.external_attr >> 16
            require(not entry.is_dir() and not stat.S_ISLNK(mode) and not entry.flag_bits & 1,
                    "Unsupported VEXORA ZIP entry")
        inf = archive.getinfo(EXE)
        require(inf.file_size == EXE_SIZE and archive.getinfo("preview-proof.json").file_size < 4096,
                "Unexpected VEXORA executable/proof size")
        exe = archive.read(inf)
        proof = strict_json(archive.read("preview-proof.json"))
    require(proof == {
        "source_commit":COMMIT,"source_tree":TREE,"size_bytes":EXE_SIZE,"sha256":EXE_SHA,
        "runner":"windows-2025","release_published":False,"physical_game_validation":False},
        "VEXORA source proof mismatch")
    require(len(exe)==EXE_SIZE and sha(exe)==EXE_SHA and exe[:2]==b"MZ", "VEXORA EXE digest/type mismatch")
    header=struct.unpack_from("<I",exe,0x3c)[0]
    require(0x40<=header<=len(exe)-26 and exe[header:header+4]==b"PE\x00\x00"
            and struct.unpack_from("<H",exe,header+4)[0]==0x8664
            and struct.unpack_from("<H",exe,header+24)[0]==0x20b, "VEXORA PE is not AMD64 PE32+")
    return exe, proof

def main():
    require(os.name == "nt" and os.environ.get("GITHUB_ACTIONS") == "true"
            and os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"
            and os.environ.get("GITHUB_REF") == NEXORA_BRANCH
            and os.environ.get("GITHUB_REPOSITORY") == "Sh1kami/NEXORA",
            "Only the isolated hosted QA branch may use this artifact")
    parser=argparse.ArgumentParser()
    parser.add_argument("--stage-root",type=Path,required=True)
    args=parser.parse_args()
    root=args.stage_root.resolve()
    require(not root.exists(),"QA staging directory must be new")
    base="repos/"+REPO+"/actions/"
    run=strict_json(github_get(base+"runs/"+str(RUN_ID),1_000_000,30))
    artifact=strict_json(github_get(base+"artifacts/"+str(ARTIFACT_ID),1_000_000,30))
    verify_metadata(run,artifact)
    exe,proof=verify_bytes(github_get(base+"artifacts/"+str(ARTIFACT_ID)+"/zip",ZIP_SIZE,180))
    root.mkdir(parents=True,exist_ok=False)
    with (root/EXE).open("xb") as output:
        output.write(exe)
    require(sha((root/EXE).read_bytes())==EXE_SHA,"Staged executable digest mismatch")
    proof.update(artifact_source="github-actions-preview",artifact_id=ARTIFACT_ID,
                 workflow_run_id=RUN_ID,zip_sha256=ZIP_SHA,nexora_base=NEXORA_BASE,
                 nexora_source=os.environ["GITHUB_SHA"],verified_artifact=True)
    with (root/"verified-preview-artifact.json").open("x",encoding="utf-8") as output:
        json.dump(proof,output,indent=2)
    print("Verified unpublished preview artifact, both digests and exact source proof; no release fallback.")

if __name__=="__main__":
    main()
