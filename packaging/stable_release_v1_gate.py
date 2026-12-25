"""NEXORA v1.0.0 isolated release gate.

Candidate preparation and publication are separate approvals/workflows. The
historical 0.6.0 gate and its evidence remain frozen. No marker is shipped.
"""
import argparse
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
from stable_native_user_smoke import MODES as USER_NATIVE_MODES
from stable_upgrade_rehearsal import CHECKS as LEGACY_UPGRADE_CHECKS
from native_main_visual import composition_proof_valid
import re
import subprocess
import tempfile
import time
import tomllib
from urllib.error import HTTPError
from urllib.parse import urlencode, urlsplit
from urllib.request import Request, HTTPRedirectHandler, build_opener

REPO = "Sh1kami/NEXORA"
VERSION, TAG, OLD_TAG = "1.0.0", "v1.0.0", "v0.5.3"
TARGET, SCHEMA = "nexora-stable-v1.0.0", 2
PREPARE_APPROVAL, PUBLISH_APPROVAL = "PREPARE v1.0.0", "PUBLISH v1.0.0"
OLD_RELEASE_ID = 481014827
OLD_REF_SHA = "6c9cab3f9f39f244259bbf26224cbc332d7636a8"
OLD_REF_TYPE = "tag"
MARKER = Path("packaging/stable-v1-release-request.json")
CONTROLLER = "stable-v1-release-controller.yml"
QA_BRANCH = "preview/stable-1.0.0"
QA, RELEASE, PUBLISH = "vexora-integration-v1.yml", "release-v1.yml", "publish-verified-stable-v1.yml"
CANDIDATE_ARTIFACT, PROOF_ARTIFACT = "signed-stable-v1-candidate", "stable-v1-candidate-proof"
PACKAGE_ARTIFACT = "stable-v1-package-contract"
ROOT = Path(__file__).resolve().parent.parent
ASSETS = {"Nexora.exe", "Nexora-Setup.exe", "update.exe", "update-recovery.exe",
          "update-manifest.json", "update-manifest.sig", "SHA256SUMS.txt", "SHA256SUMS.sig"}
REVIEW_FLAGS = {"google_signin", "google_recovery", "google_cloud_sync", "google_drive_restore",
                "google_cancel_and_offline", "production_backup", "production_static_migration",
                "production_legacy_compatibility", "production_smoke", "donations_disabled",
                "monetization_disabled", "windows_workstation_visual_review", "windows_setup_portable_review"}
INTEGRATION_STEPS = ("Validate exact 1.0 source manifests", "Prepare and verify the independently pinned VEXORA release asset",
                     "Install and check NEXORA interface", "Verify offline release-control contracts", "Test Rust implementation",
                     "Build test package with the explicit SHA-pinned sidecar", "Verify 1.0 packaged application and updater identity",
                     "Run native NEXORA + embedded VEXORA lifecycle smoke",
                     "Verify stable native user workflows on Windows")
SIGNED_STEPS = ("Verify reviewed stable gate before build", "Check release configuration", "Verify offline release-control contracts",
                "Prepare the pinned VEXORA sidecar when integrated", "Build Windows package",
                "Verify 1.0 packaged application and updater identity",
                "Check interface types", "Check identity cosmetics", "Test Cloudflare Worker",
                "Test Apps Script cloud contracts", "Test Rust implementation",
                "Verify packaged NEXORA and standalone VEXORA lifecycle on Windows",
                "Verify stable native user workflows on Windows",
                "Sign the update and distribution checksums",
                "Verify production signature and reject a different signing key",
                "Bind stable candidate evidence")


def need(condition, message):
    if not condition:
        raise RuntimeError(message)


def sha(value, length=40):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{%d}" % length, value) is not None


def integer(value):
    return type(value) is int and 0 < value < 2**63


def stamp(value):
    need(isinstance(value, str) and value.endswith("Z"), "Expected UTC timestamp")
    return dt.datetime.fromisoformat(value.replace("Z", "+00:00"))


def pairs(items):
    result = {}
    for key, value in items:
        need(key not in result, "Duplicate JSON key")
        result[key] = value
    return result


def decode(raw):
    def reject(_):
        raise ValueError("Non-finite JSON")
    return json.loads(raw, object_pairs_hook=pairs, parse_constant=reject)


def file_json(path, limit=262144):
    path = Path(path)
    need(path.is_file() and not path.is_symlink() and 0 < path.stat().st_size <= limit,
         "Missing or invalid evidence file: " + path.name)
    return decode(path.read_text(encoding="utf-8-sig"))


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode()


def sha_bytes(value):
    return hashlib.sha256(value).hexdigest()


def sha_file(path):
    need(path.is_file() and not path.is_symlink(), "Invalid file for hashing: " + path.name)
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def command(*args, timeout=120, env=None):
    proc = subprocess.run(args, text=True, capture_output=True, timeout=timeout, env=env)
    need(proc.returncode == 0, "Command failed; manual review: " + " ".join(args[:3]))
    return proc.stdout


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def api(path, query=None, absent=False, method="GET", body=None, upload_url=None):
    url = "https://api.github.com/repos/" + REPO + path
    content = "application/json"
    if upload_url is not None:
        parsed = urlsplit(upload_url)
        need(parsed.scheme == "https" and parsed.netloc == "uploads.github.com" and
             re.fullmatch(r"/repos/Sh1kami/NEXORA/releases/[1-9][0-9]*/assets", parsed.path) and
             not parsed.query and not parsed.fragment, "Unexpected release upload destination")
        url, content = upload_url, "application/octet-stream"
    if query:
        url += "?" + urlencode(query)
    token = os.environ.get("GH_TOKEN")
    need(bool(token), "Missing scoped GitHub token")
    headers = {"Authorization": "Bearer " + token, "Accept": "application/vnd.github+json",
               "X-GitHub-Api-Version": "2022-11-28", "User-Agent": "NEXORA-verified-stable-gate",
               "Content-Type": content}
    req = Request(url, headers=headers, method=method,
                  data=canonical(body) if body is not None and upload_url is None else body)
    try:
        with build_opener(NoRedirect).open(req, timeout=240 if upload_url else 30) as response:
            return json.load(response)
    except HTTPError as error:
        if absent and method == "GET" and error.code == 404:
            return None
        raise RuntimeError(f"GitHub API {method} failed: {error.code}") from None


def stable_snapshot():
    release = api("/releases/latest")
    need(release.get("draft") is False and release.get("prerelease") is False and
         release.get("tag_name") == OLD_TAG and release.get("id") == OLD_RELEASE_ID,
         "Previous stable release changed; 1.0 gate requires pinned v0.5.3")
    ref = api("/git/ref/tags/" + OLD_TAG)["object"]
    need(ref.get("type") == OLD_REF_TYPE and ref.get("sha") == OLD_REF_SHA,
         "Previously reviewed stable ref changed")
    need(isinstance(release.get("assets"), list), "Previous stable assets unavailable")
    # Exclude download_count and other routine activity; include all release identity,
    # notes and immutable asset metadata which could change the previous distribution.
    fields = ["id", "tag_name", "target_commitish", "name", "body", "draft", "prerelease",
              "created_at", "published_at", "immutable"]
    metadata = {key: release.get(key) for key in fields}
    asset_fields = ["id", "name", "size", "digest", "state", "updated_at", "created_at"]
    metadata["assets"] = sorted([{key: asset.get(key) for key in asset_fields}
                                  for asset in release["assets"]], key=lambda item: item["name"])
    return {"tag": OLD_TAG, "release_id": release["id"], "ref_sha": ref["sha"],
            "ref_type": ref["type"], "fingerprint": sha_bytes(canonical(metadata))}


def validate_marker(marker, now=None):
    need(isinstance(marker, dict) and set(marker) ==
         {"schema", "target", "version", "approval", "integration_run_id", "integration_run_attempt",
          "integration_source_sha", "expected_stable", "production_review"}, "Invalid v1 marker schema")
    need(type(marker["schema"]) is int and marker["schema"] == SCHEMA and marker["target"] == TARGET and
         marker["version"] == VERSION and marker["approval"] == PREPARE_APPROVAL and integer(marker["integration_run_id"]) and
         integer(marker["integration_run_attempt"]) and sha(marker["integration_source_sha"]),
         "Invalid stable marker identity or explicit approval")
    old = marker["expected_stable"]
    need(isinstance(old, dict) and set(old) == {"tag", "release_id", "ref_sha", "ref_type", "fingerprint"}
         and old["tag"] == OLD_TAG and old["release_id"] == OLD_RELEASE_ID and
         old["ref_sha"] == OLD_REF_SHA and old["ref_type"] == OLD_REF_TYPE and
         sha(old["fingerprint"], 64) and old["fingerprint"] != "0"*64,
         "Invalid expected previous stable identity")
    review = marker["production_review"]
    need(isinstance(review, dict) and set(review) == REVIEW_FLAGS |
         {"source_sha", "target_tag", "reviewed_at", "google_report_sha256", "migration_report_sha256",
          "production_endpoint_sha256", "windows_report_sha256"} and
         all(review[key] is True for key in REVIEW_FLAGS) and
         review["source_sha"] == marker["integration_source_sha"] and review["target_tag"] == TAG and
         sha(review["windows_report_sha256"], 64) and sha(review["google_report_sha256"], 64) and sha(review["migration_report_sha256"], 64) and
         sha(review["production_endpoint_sha256"], 64),
         "Real Google/migration operator review incomplete")
    for key in ("google_report_sha256", "migration_report_sha256", "production_endpoint_sha256", "windows_report_sha256"):
        need(review[key] != "0"*64, "Evidence digest cannot be a placeholder")
    current = now or dt.datetime.now(dt.timezone.utc)
    age = current - stamp(review["reviewed_at"])
    need(dt.timedelta(seconds=-60) <= age <= dt.timedelta(days=7),
         "Production review is stale or future-dated")
    return marker


def validate_versions(root=ROOT):
    root = Path(root)
    old_marker = root/"packaging/stable-release-request.json"
    need(not old_marker.exists() and not old_marker.is_symlink(), "Old 0.6 release marker is not valid on 1.0 source")
    ui = file_json(root/"ui/package.json", 10485760)
    lock = file_json(root/"ui/package-lock.json", 10485760)
    tauri = file_json(root/"tauri.conf.json", 10485760)
    cargo = tomllib.loads((root/"Cargo.toml").read_text(encoding="utf-8"))["package"]
    cargo_lock = tomllib.loads((root/"Cargo.lock").read_text(encoding="utf-8"))
    packages = [p for p in cargo_lock["package"] if p.get("name") == "nexora" and "source" not in p]
    need(ui.get("name") == lock.get("name") == "nexora-ui" and
         ui.get("version") == lock.get("version") == VERSION and
         lock.get("packages", {}).get("", {}).get("name") == "nexora-ui" and
         lock["packages"][""].get("version") == VERSION and tauri.get("version") == VERSION and
         cargo.get("name") == "nexora" and cargo.get("version") == VERSION and
         len(packages) == 1 and packages[0].get("version") == VERSION,
         "1.0 version differs in Cargo/Tauri/UI manifest or lock root")
    need(re.search(r"^## " + re.escape(VERSION) + r"$", (root/"CHANGELOG.md").read_text(encoding="utf-8"), re.M),
         "1.0 release notes missing")
    return VERSION


def workflow_context(workflow, event):
    # Only literal hosted workflow identities can sign or publish v1. A valid
    # old marker or a generic preview/manual workflow cannot cross this gate.
    main = os.environ.get("GITHUB_SHA")
    need(os.environ.get("GITHUB_ACTIONS") == "true" and os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted" and
         os.environ.get("GITHUB_REPOSITORY") == REPO and os.environ.get("GITHUB_REF") == "refs/heads/main" and
         os.environ.get("GITHUB_EVENT_NAME") == event and sha(main) and
         os.environ.get("GITHUB_WORKFLOW_REF") == f"{REPO}/.github/workflows/{workflow}@refs/heads/main" and
         os.environ.get("GITHUB_WORKFLOW_SHA") == main, "Unexpected v1 workflow identity")


def main_checkout():
    main = os.environ.get("GITHUB_SHA")
    need(os.environ.get("GITHUB_REPOSITORY") == REPO and
         os.environ.get("GITHUB_REF") == "refs/heads/main" and sha(main) and
         command("git", "rev-parse", "HEAD").strip() == main, "Unexpected stable checkout")
    return main


def source_guard(marker, main):
    tested = marker["integration_source_sha"]
    command("git", "cat-file", "-e", tested + "^{commit}")
    command("git", "merge-base", "--is-ancestor", tested, main)
    command("git", "diff", "--quiet", "HEAD", "--")
    def only_new_marker(base):
        changes = command("git", "diff", "--name-status", "--no-renames", "-z", base, main).split("\0")
        need(changes[-1] == "" and len(changes) == 3, "Unexpected 1.0 source changes")
        actual = set(zip(changes[:-1:2], changes[1:-1:2]))
        need(actual == {("A", MARKER.as_posix())}, "1.0 main differs outside the new gate marker")
    only_new_marker(tested)
    # A later edit to the marker is not a new one-shot approval. The actual
    # checked-out commit must create it, not modify a file in its parent(s).
    # Accept a normal marker commit after a merge, or a two-parent intentional
    # merge: previous main first parent, exact independently tested commit
    # second parent. Octopus/unrelated merges are not supported.
    ancestry = command("git", "rev-list", "--parents", "-n", "1", main).split()
    need(len(ancestry) in (2, 3) and ancestry[0] == main and all(sha(p) for p in ancestry[1:]),
         "Not a marker-creation commit or reviewed merge")
    for parent in ancestry[1:]:
        need(command("git", "ls-tree", "-z", parent, "--", MARKER.as_posix()) == "",
             "Stable marker already existed in a parent commit; review manually")
    if len(ancestry) == 2:
        only_new_marker(ancestry[1])
    else:
        need(ancestry[2] == tested, "Merge second parent is not the exact tested source")
    # Every workflow/controller and lock must be in the tested source; the
    # marker is the only permitted addition after QA/review.
    validate_versions(Path.cwd())


def load_gate(expected=None):
    main = main_checkout()
    marker = validate_marker(file_json(MARKER, 16384))
    blob = subprocess.run(["git", "show", "HEAD:" + MARKER.as_posix()], capture_output=True, timeout=30)
    need(blob.returncode == 0 and 0 < len(blob.stdout) <= 16384 and
         decode(blob.stdout.decode("utf-8-sig")) == marker, "Working marker differs from committed marker")
    digest = sha_bytes(blob.stdout)  # exact committed LF/CRLF bytes across runner OSes
    if expected is not None:
        need(sha(expected, 64) and digest == expected, "Stable marker digest mismatch")
    source_guard(marker, main)
    return marker, main, digest


def no_target_release():
    need(api("/releases/tags/" + TAG, absent=True) is None, "Target release already exists")
    need(api("/releases/tags/v0.6.0", absent=True) is None, "Superseded v0.6.0 release exists; re-review previous stable")
    for page in range(1, 11):
        releases = api("/releases", {"per_page": 100, "page": page})
        need(isinstance(releases, list) and all(item.get("tag_name") not in {TAG,"v0.6.0"} for item in releases),
             "Target release/draft already exists")
        if len(releases) < 100:
            return
    raise RuntimeError("Release listing incomplete; no publication")


def unchanged(marker, main):
    ref = api("/git/ref/heads/main")["object"]
    need(ref["type"] == "commit" and ref["sha"] == main, "main moved; stop")
    need(stable_snapshot() == marker["expected_stable"], "Previous stable release changed; stop")
    need(api("/git/ref/tags/v0.6.0", absent=True) is None, "Superseded v0.6.0 tag exists; stop")
    need(api("/releases/tags/v0.6.0", absent=True) is None, "Superseded v0.6.0 release exists; stop")


def absent_target(marker, main):
    unchanged(marker, main)
    need(api("/git/ref/tags/" + TAG, absent=True) is None, "Target tag already exists")
    no_target_release()


def checked_run(run, workflow, branch, head, events):
    need(isinstance(run, dict) and run["path"] == ".github/workflows/" + workflow and
         run["head_branch"] == branch and run["head_sha"] == head and run["event"] in events and
         run["repository"]["full_name"] == REPO and run["head_repository"]["full_name"] == REPO and
         integer(run["id"]) and integer(run["run_attempt"]), "Unexpected run provenance")
    return run


def successful(run):
    need(run["status"] == "completed" and run["conclusion"] == "success", "Required run not successful")


def job_steps(run, name, steps):
    data = api(f"/actions/runs/{run['id']}/attempts/{run['run_attempt']}/jobs", {"per_page": 100})
    need(data["total_count"] == len(data["jobs"]), "Incomplete job listing")
    found = [job for job in data["jobs"] if job["name"] == name]
    need(len(found) == 1, "Required Windows job missing/ambiguous")
    job = found[0]
    need(job["head_sha"] == run["head_sha"] and job["status"] == "completed" and
         job["conclusion"] == "success" and "windows-latest" in job["labels"] and
         "self-hosted" not in job["labels"] and
         (job.get("runner_group_name") == "GitHub Actions" or
          (job.get("runner_name") or "").startswith("GitHub Actions")), "Required hosted Windows job failed or skipped")
    for step in steps:
        seen = [item for item in job["steps"] if item["name"] == step]
        need(len(seen) == 1 and seen[0]["status"] == "completed" and seen[0]["conclusion"] == "success",
             "Required hosted step failed/skipped: " + step)


def artifact(run, name):
    data = api(f"/actions/runs/{run['id']}/artifacts", {"per_page": 100})
    need(data["total_count"] == len(data["artifacts"]), "Artifact listing incomplete")
    matches = [item for item in data["artifacts"] if item["name"] == name]
    need(len(matches) == 1 and matches[0]["expired"] is False and matches[0]["size_in_bytes"] > 0,
         "Artifact missing/expired/ambiguous: " + name)
    item = matches[0]
    origin = item.get("workflow_run") or {}
    need(origin.get("id") == run["id"] and origin.get("head_sha") == run["head_sha"], "Artifact origin mismatch")
    attempt = api(f"/actions/runs/{run['id']}/attempts/{run['run_attempt']}")
    successful(attempt)
    need(stamp(item["created_at"]) >= stamp(attempt["run_started_at"]), "Artifact predates successful attempt")
    need(api(f"/actions/runs/{run['id']}")["run_attempt"] == run["run_attempt"], "Run attempt changed")
    return item


def download(run, name, directory, expected, limit=None):
    item = artifact(run, name)
    if limit:
        need(item["size_in_bytes"] <= limit, "Oversized evidence artifact")
    command("gh", "run", "download", str(run["id"]), "--repo", REPO, "--name", name,
            "--dir", str(directory), timeout=360)
    paths = list(Path(directory).iterdir())
    need({path.name for path in paths} == expected and all(path.is_file() and not path.is_symlink() for path in paths),
         "Unexpected artifact file set: " + name)
    need(artifact(run, name)["id"] == item["id"], "Artifact changed during download")
    return item


def native_proof(report):
    need(report.get("bundled") is True and report.get("standaloneHandoffVerified") is True and
         report.get("desktopMode") == "hosted-interactive-default" and
         "failedPhase" not in report and "errorType" not in report, "Hosted native evidence incomplete")
    checks = report["checks"]
    need(checks["fresh-nexora-startup"]["normalWindowAndExit"] is True, "Fresh native startup missing")
    for stage in ("lifecycle", "parent-loss"):
        for flag in ("authenticatedIframe", "unauthenticatedRejected", "manualOnly", "noTokenInBrowserStorage",
                     "noSeparateNativeWindow", "ledgerPreserved", "parentCleanup", "standaloneFixtureRead",
                     "standalonePreferencesApplied", "noRepeatedOnboarding", "sameStandaloneDatabase",
                     "noMigrationOrReplacement", "freshWebviewProfile"):
            need(checks[stage].get(flag) is True, f"Native proof missing: {stage}.{flag}")
    for flag in ("backgroundReuse", "explicitStop", "reopened", "offlineRulesLoaded"):
        need(checks["lifecycle"].get(flag) is True, "Missing lifecycle proof: " + flag)
    for flag in ("concurrentWriterRejected", "standaloneRemainedHealthy", "exclusiveLockReleased",
                 "existingProductionData", "ledgerPreserved"):
        need(checks["standalone-lock"].get(flag) is True, "Missing standalone-lock proof: " + flag)


def user_native_proof(report, source, binary=None):
    need(isinstance(report, dict) and type(report.get("schema")) is int and report["schema"] == 1 and
         report.get("sourceSha") == source and sha(report.get("binarySha256"),64) and
         report.get("desktopMode") == "hosted-interactive-default" and report.get("allPassed") is True and
         "failedPhase" not in report and "errorType" not in report, "Stable native user-flow report incomplete")
    if binary is not None:
        need(report["binarySha256"] == binary, "Stable native user-flow binary mismatch")
    need(composition_proof_valid(report.get("visualComposition")), "Actual desktop composition proof missing or failed")
    results = report.get("checks")
    need(isinstance(results,dict) and set(results) == set(USER_NATIVE_MODES), "Required stable native scenario missing")
    for mode, fields in USER_NATIVE_MODES.items():
        value=results[mode]
        need(isinstance(value,dict) and set(value)=={"scenario","cleanNativeExit","dbIntegrity",
             "noCloudIdentity","freshWebviewProfile","legacyBackupVerified"} and
             all(value.get(key) is True for key in ("cleanNativeExit","dbIntegrity","noCloudIdentity","freshWebviewProfile")) and
             value.get("legacyBackupVerified") is (mode=="upgrade") and
             isinstance(value.get("scenario"),dict) and set(value["scenario"])==fields and
             all(flag is True for flag in value["scenario"].values()),
             "Stable native scenario proof failed: "+mode)


def validate_package_report(report, source, binary=None, assets=None):
    names = {"Nexora.exe", "Nexora-Setup.exe", "update.exe", "update-recovery.exe"}
    need(isinstance(report, dict) and set(report) == {"schema", "target", "version", "source_sha", "host",
         "files", "application_resource", "installer_resource", "updater_status", "recovery_status"} and
         type(report["schema"]) is int and report["schema"] == SCHEMA and report["target"] == TARGET and
         report["source_sha"] == source and report["version"] == VERSION and report["host"] == "github-hosted-windows" and
         all(report.get(key) == VERSION for key in ("application_resource", "installer_resource", "updater_status", "recovery_status")),
         "1.0 packaged application/installer/updater identity proof missing")
    files = report["files"]
    need(isinstance(files, dict) and set(files) == names and
         all(isinstance(f,dict) and set(f) == {"sha256", "size"} and sha(f["sha256"],64) and integer(f["size"])
             for f in files.values()) and files["update.exe"] == files["update-recovery.exe"] and
         all(files[name]["size"] <= 120000000 for name in ("Nexora.exe", "update.exe")),
         "Packaged executable hashes or old updater size ceiling differ")
    if binary is not None:
        need(files["Nexora.exe"]["sha256"] == binary, "Packaged executable differs from native-tested file")
    if assets is not None:
        need(all(files[name] == assets[name] for name in names), "Packaged v1 proof differs from signed assets")
    return files


def verify_integration(marker):
    run = checked_run(api(f"/actions/runs/{marker['integration_run_id']}"), QA, QA_BRANCH,
                      marker["integration_source_sha"], {"push", "workflow_dispatch"})
    successful(run)
    need(run["run_attempt"] == marker["integration_run_attempt"], "Reviewed integration attempt changed")
    job_steps(run, "windows", INTEGRATION_STEPS)
    with tempfile.TemporaryDirectory() as folder:
        directory = Path(folder)
        download(run, "nexora-vexora-integration-report", directory,
                 {"verified-pin.json", "native-report.json"}, 1048576)
        pin = file_json("packaging/vexora-pin.json", 4096)
        verified = file_json(directory / "verified-pin.json")
        need(set(pin) == {"tag", "sha256", "size_bytes", "source_commit"} and
             all(verified.get(key) == value for key, value in pin.items()) and
             verified.get("verified_cache") is True and verified.get("rejected_corrupted_cache") is True and
             verified.get("nexora_source") == marker["integration_source_sha"], "Integrated VEXORA pin mismatch")
        native_proof(file_json(directory / "native-report.json"))
    with tempfile.TemporaryDirectory() as user_dir:
        user_path=Path(user_dir)
        download(run,"nexora-stable-user-native-report",user_path,{"stable-user-native-report.json"},1048576)
        user_report = file_json(user_path/"stable-user-native-report.json")
        user_native_proof(user_report,marker["integration_source_sha"])
    with tempfile.TemporaryDirectory() as contract_dir:
        path=Path(contract_dir)
        download(run,PACKAGE_ARTIFACT,path,{"v1-package-contract.json"},1048576)
        validate_package_report(file_json(path/"v1-package-contract.json"),marker["integration_source_sha"],user_report["binarySha256"])
    return run


def public_json(url, redirect_host=None):
    # Read-only health check. Never attach GitHub tokens or Google credentials.
    opener = build_opener(NoRedirect)
    try:
        response = opener.open(Request(url, headers={"Accept":"application/json"}), timeout=25)
    except HTTPError as error:
        target = error.headers.get("Location", "")
        parsed = urlsplit(target)
        need(error.code in (301, 302, 303, 307, 308) and redirect_host is not None and
             parsed.scheme == "https" and parsed.netloc == redirect_host and
             parsed.path.startswith("/macros/") and not parsed.fragment, "Unexpected health redirect")
        response = opener.open(Request(target, headers={"Accept":"application/json"}), timeout=25)
    with response:
        data = response.read(65537)
        need(len(data) <= 65536, "Unexpected health response size")
        return decode(data.decode("utf-8"))


def production_health(marker):
    endpoint = os.environ.get("NEXORA_CLOUD_ENDPOINT", "").strip()
    need(re.fullmatch(r"https://script\.google\.com/macros/s/[A-Za-z0-9_-]+/exec", endpoint) is not None and
         sha_bytes(endpoint.encode()) == marker["production_review"]["production_endpoint_sha256"],
         "Configured production Apps Script differs from reviewed endpoint")
    health = public_json(endpoint, "script.googleusercontent.com")
    need(all(health.get(key) is True for key in ("ok","initialized","static_locking",
                                                "google_recovery","owner_routing","ai_profile_grants")),
         "Production Apps Script migration/Google health not ready")
    # Own production Worker public route; any offered donation link blocks stable.
    ai = os.environ.get("NEXORA_AI_ENDPOINT", "").strip()
    need(re.fullmatch(r"https://nexora-ai\.nexora-shikami\.workers\.dev(?:/ask|/)?", ai) is not None,
         "Unexpected production AI endpoint")
    support = public_json("https://nexora-ai.nexora-shikami.workers.dev/supporters")
    need(isinstance(support, dict) and support.get("providers") == [], "Public donation links are not disabled")


def preflight(expected):
    marker, main, digest = load_gate(expected)
    absent_target(marker, main)
    verify_integration(marker)
    production_health(marker)
    absent_target(marker, main)
    return marker, main, digest


def asset_state(directory):
    directory = Path(directory)
    # dist may also include temporary build files; only exact public assets
    # are selected here. Downloaded candidate must contain precisely these 8.
    return {name: {"sha256": sha_file(directory / name), "size": (directory / name).stat().st_size}
            for name in sorted(ASSETS)}


def evidence(expected, directory, report, binary_hash_file, output, user_report, package_report):
    marker, main, digest = load_gate(expected)
    absent_target(marker, main)
    native_proof(file_json(report))
    run_id = int(os.environ["GITHUB_RUN_ID"])
    attempt = int(os.environ["GITHUB_RUN_ATTEMPT"])
    need(integer(run_id) and integer(attempt), "Missing stable candidate run context")
    assets = asset_state(directory)
    native_binary = Path(binary_hash_file).read_text(encoding="utf-8-sig").strip().lower()
    need(sha(native_binary, 64) and native_binary == assets["Nexora.exe"]["sha256"],
         "Native-tested executable differs from signed candidate")
    user_native_proof(file_json(user_report),main,native_binary)
    validate_package_report(file_json(package_report),main,native_binary,assets)
    result = {"schema": SCHEMA, "target": TARGET, "version": VERSION, "source_sha": main, "run_id": run_id,
              "run_attempt": attempt, "marker_sha256": digest, "integration_run_id": marker["integration_run_id"],
              "native_report_sha256": sha_file(Path(report)), "native_binary_sha256": native_binary,
              "user_native_report_sha256": sha_file(Path(user_report)),
              "package_report_sha256": sha_file(Path(package_report)),
              "pin_sha256": sha_bytes(canonical(file_json("packaging/vexora-pin.json", 4096))), "assets": assets}
    output = Path(output)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


def validate_evidence(proof, run, marker, main, digest, native_hash, user_hash, package_hash):
    need(isinstance(proof, dict) and set(proof) ==
         {"schema", "target", "version", "source_sha", "run_id", "run_attempt", "marker_sha256",
          "integration_run_id", "native_report_sha256", "native_binary_sha256", "user_native_report_sha256",
          "package_report_sha256", "pin_sha256", "assets"} and
         type(proof["schema"]) is int and proof["schema"] == SCHEMA and proof["target"] == TARGET and proof["version"] == VERSION and
         proof["source_sha"] == main and proof["run_id"] == run["id"] and
         proof["run_attempt"] == run["run_attempt"] and proof["marker_sha256"] == digest and
         proof["integration_run_id"] == marker["integration_run_id"] and
         proof["native_report_sha256"] == native_hash and proof["user_native_report_sha256"] == user_hash and
         proof["package_report_sha256"] == package_hash and
         proof["pin_sha256"] == sha_bytes(canonical(file_json("packaging/vexora-pin.json", 4096))), "Signed stable proof mismatch")
    assets = proof["assets"]
    need(isinstance(assets, dict) and set(assets) == ASSETS and
         all(isinstance(item, dict) and set(item) == {"sha256", "size"} and
             sha(item["sha256"], 64) and integer(item["size"]) for item in assets.values()) and
         proof["native_binary_sha256"] == assets["Nexora.exe"]["sha256"], "Signed asset evidence mismatch")
    return assets


def verify_candidate(run_id, marker, main, digest, directory=None):
    need(integer(run_id), "Invalid signed run ID")
    run = checked_run(api(f"/actions/runs/{run_id}"), RELEASE, "main", main, {"workflow_dispatch"})
    successful(run)
    need([item["id"] for item in runs(RELEASE, main)] == [run_id], "Multiple/ambiguous signed candidate runs")
    job_steps(run, "build", SIGNED_STEPS)
    with tempfile.TemporaryDirectory() as proof_dir, tempfile.TemporaryDirectory() as native_dir, tempfile.TemporaryDirectory() as user_dir, tempfile.TemporaryDirectory() as package_dir:
        proof_path, native_path, user_path, package_path = Path(proof_dir), Path(native_dir), Path(user_dir), Path(package_dir)
        download(run, PROOF_ARTIFACT, proof_path, {"stable-v1-candidate-proof.json"}, 1048576)
        download(run, "vexora-native-lifecycle-report", native_path, {"native-report.json"}, 1048576)
        native = native_path / "native-report.json"
        native_proof(file_json(native))
        download(run,"nexora-stable-user-native-report",user_path,{"stable-user-native-report.json"},1048576)
        user=user_path/"stable-user-native-report.json"
        download(run,PACKAGE_ARTIFACT,package_path,{"v1-package-contract.json"},1048576)
        package=package_path/"v1-package-contract.json"
        assets = validate_evidence(file_json(proof_path / "stable-v1-candidate-proof.json"), run, marker,
                                   main, digest, sha_file(native),sha_file(user),sha_file(package))
        user_native_proof(file_json(user),main,assets["Nexora.exe"]["sha256"])
        validate_package_report(file_json(package),main,assets["Nexora.exe"]["sha256"],assets)
    item = artifact(run, CANDIDATE_ARTIFACT)
    if directory is not None:
        directory = Path(directory)
        if not directory.exists():
            directory.mkdir(parents=True)
        need(directory.is_dir() and not directory.is_symlink() and not list(directory.iterdir()),
             "Stable candidate download directory must be empty")
        downloaded = download(run, CANDIDATE_ARTIFACT, directory, ASSETS)
        need(item["id"] == downloaded["id"] and asset_state(directory) == assets, "Candidate artifact bytes mismatch")
    return run, assets


def runs(workflow, main):
    data = api("/actions/workflows/" + workflow + "/runs",
               {"event": "workflow_dispatch", "branch": "main", "head_sha": main, "per_page": 100})
    need(data["total_count"] == len(data["workflow_runs"]), "Incomplete matching run listing")
    return [checked_run(run, workflow, "main", main, {"workflow_dispatch"}) for run in data["workflow_runs"]]


def dispatch(workflow, fields, marker, main):
    absent_target(marker, main)
    need(not runs(workflow, main), "Matching dispatch already exists; manual review instead of retry")
    started = dt.datetime.now(dt.timezone.utc)
    args = ["gh", "workflow", "run", workflow, "--repo", REPO, "--ref", "main"]
    for key, value in fields.items():
        args.extend(["-f", f"{key}={value}"])
    output = command(*args, timeout=60)  # uncertain dispatch never retried
    direct = set(re.findall(r"https://github\.com/Sh1kami/NEXORA/actions/runs/([1-9][0-9]*)", output))
    need(len(direct) <= 1, "Ambiguous dispatch receipt")
    deadline = time.monotonic() + 180
    while time.monotonic() < deadline:
        current = runs(workflow, main)
        need(len(current) <= 1, "Multiple matching dispatches; manual review")
        if current:
            run = current[0]
            need(stamp(run["created_at"]) >= started - dt.timedelta(seconds=3), "Matching run predates dispatch")
            need(str(run["id"]) in direct if direct else run["actor"]["login"] == "github-actions[bot]",
                 "Cannot attribute matching dispatch to stable controller")
            time.sleep(10)
            need([item["id"] for item in runs(workflow, main)] == [run["id"]], "Ambiguous dispatch")
            return run["id"]
        time.sleep(5)
    raise RuntimeError("No exact dispatch observed; manual review")


def wait_success(run_id, workflow, main, minutes):
    deadline = time.monotonic() + minutes * 60
    while time.monotonic() < deadline:
        run = checked_run(api(f"/actions/runs/{run_id}"), workflow, "main", main, {"workflow_dispatch"})
        if run["status"] == "completed":
            successful(run)
            return run
        time.sleep(20)
    raise RuntimeError("Timed out; no automatic retry")


def controller():
    workflow_context(CONTROLLER, "push")
    marker, main, digest = preflight(None)
    candidate_id = dispatch(RELEASE, {"stable_marker_sha": digest}, marker, main)
    print(f"Exact unpublished 1.0 candidate run: {candidate_id}", flush=True)
    candidate = wait_success(candidate_id, RELEASE, main, 95)
    checked, _ = verify_candidate(candidate_id, marker, main, digest)
    need(checked["run_attempt"] == candidate["run_attempt"], "Candidate attempt changed")
    absent_target(marker, main)
    # A review marker approves preparation only. Never auto-dispatch the
    # publication workflow; separately approved PUBLISH v1.0.0 is required.
    summary(f"Unpublished 1.0 candidate verified: {candidate_id}\nExact main: {main}"
            f"\nMarker SHA-256: {digest}\nNo tag or release created. Independent publisher approval is required.")


def summary(message):
    print(message, flush=True)
    path = os.environ.get("GITHUB_STEP_SUMMARY")
    if path:
        with open(path, "a", encoding="utf-8") as out:
            out.write(message.replace("\n", "\n\n") + "\n")


def verify_signed_runtime(directory):
    # The native verifier only needs the public verification key and normal
    # OS environment. Never expose the release author's scoped write token,
    # signing private key or OAuth credential to candidate executables.
    blocked = {"GH_TOKEN", "GITHUB_TOKEN", "NEXORA_GOOGLE_DESKTOP_SECRET",
               "NEXORA_UPDATE_SIGNING_KEY", "ACTIONS_RUNTIME_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_TOKEN",
               "ACTIONS_ID_TOKEN_REQUEST_URL", "ACTIONS_RESULTS_URL", "ACTIONS_CACHE_URL"}
    env = {key: value for key, value in os.environ.items() if key.upper() not in blocked}
    return command("node", "packaging/verify-release.mjs", str(directory), "--version", VERSION, "--runtime",
                   timeout=90, env=env)


def prepare_publish(expected, source, run_id, approval, directory):
    need(approval == PUBLISH_APPROVAL, "Explicit final stable approval missing")
    marker, main, digest = preflight(expected)
    need(source == main, "Publisher source differs")
    verify_candidate(run_id, marker, main, digest, directory)
    absent_target(marker, main)
    verify_signed_runtime(directory)
    summary(f"Verified exact stable candidate {run_id}; no release/tag created yet.")


def target_tag(main):
    obj = api("/git/ref/tags/" + TAG)["object"]
    need(obj.get("type") == "commit" and obj.get("sha") == main, "Target tag differs")


def rc13_proof(report_path, directory):
    report = file_json(report_path, 65536)
    need(isinstance(report, dict) and set(report) == {"status","version","old_version","old_tag_sha","old_updater_sha256",
         "key_id","candidate_manifest_sha256","max_file_bytes","candidate_files"} and
         report.get("status") == "verified" and report.get("version") == VERSION and
         report.get("old_version") == "0.6.0-rc.13" and
         report.get("old_tag_sha") == "cf810de4ae5108a7288396476a0f456b3e7f781e" and
         report.get("old_updater_sha256") == "107a3a2f7c6e96c1e7b0df02ccc69544aaba93615200436effd533a1ec30edf1" and
         report.get("key_id") == "33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86" and
         report.get("candidate_manifest_sha256") == sha_file(directory / "update-manifest.json") and
         report.get("max_file_bytes") == 120000000, "Frozen RC13 updater compatibility proof missing")
    files = [{"path": name, "size": (directory/name).stat().st_size, "sha256": sha_file(directory/name)}
             for name in ("Nexora.exe", "update.exe")]
    observed = report["candidate_files"]
    need(isinstance(observed,list) and len(observed)==2 and all(item in observed for item in files) and
         all(0 < item["size"] <= 120000000 for item in files), "Frozen RC13 candidate files differ")


def legacy_upgrade_proof(report_path, directory, main):
    report = file_json(report_path, 65536)
    pin_path = Path("packaging/legacy-upgrade-pins.json")
    pinmap = file_json(pin_path, 16384)
    need(isinstance(report, dict) and set(report) ==
         {"schema", "source_sha", "version", "candidate", "prior_pins_sha256", "legacy", "host", "status"} and
         type(report["schema"]) is int and report["schema"] == 1 and report["source_sha"] == main and
         report["version"] == VERSION and report["host"] == "github-hosted-windows" and
         report["status"] == "verified" and report["prior_pins_sha256"] == sha_file(pin_path) and
         report["candidate"] == {name: sha_file(directory/name) for name in ASSETS},
         "Signed legacy local-upgrade rehearsal is missing or mismatched")
    need(isinstance(report["legacy"], dict) and set(report["legacy"]) == set(pinmap) == {"0.5.3", "0.6.0-rc.13"},
         "Both previous stable and RC13 upgrade rehearsals are required")
    for version, pin in pinmap.items():
        old = report["legacy"][version]
        need(isinstance(old, dict) and set(old) ==
             {"prior_source_sha", "prior_app_sha256", "prior_recovery_sha256", "input_schema", "checks"} and
             old["prior_source_sha"] == pin["source_sha"] and old["prior_app_sha256"] == pin["assets"]["Nexora.exe"][2] and
             old["prior_recovery_sha256"] == pin["assets"]["update-recovery.exe"][2] and
             type(old["input_schema"]) is int and old["input_schema"] == pin["schema"] and
             isinstance(old["checks"], dict) and set(old["checks"]) == LEGACY_UPGRADE_CHECKS and
             all(value is True for value in old["checks"].values()), "Old-version upgrade proof failed: " + version)


def publish(expected, source, run_id, approval, directory, compat_report, legacy_report):
    need(approval == PUBLISH_APPROVAL, "Explicit final stable approval missing")
    marker, main, digest = preflight(expected)
    need(source == main, "Publisher source differs")
    run, assets = verify_candidate(run_id, marker, main, digest)
    directory = Path(directory)
    files = list(directory.iterdir())
    need({path.name for path in files} == ASSETS and all(path.is_file() and not path.is_symlink() for path in files)
         and asset_state(directory) == assets, "Verified candidate bytes changed")
    rc13_proof(compat_report, directory)
    legacy_upgrade_proof(legacy_report, directory, main)
    verify_signed_runtime(directory)
    notes = re.split(r"^## ", Path("CHANGELOG.md").read_text(encoding="utf-8"), flags=re.M)
    note = next((entry.split("\n", 1)[1].strip() for entry in notes if entry.startswith(VERSION + "\n")), None)
    need(bool(note), "Stable release notes missing")
    links = "\n".join(f"- [{label}](https://github.com/{REPO}/releases/download/{TAG}/{name})"
                      for name, label in (("Nexora-Setup.exe", "NEXORA · Windows x64 · Setup"),
                                          ("Nexora.exe", "NEXORA · Windows x64 · Portable")))
    production_health(marker)
    absent_target(marker, main)
    # First mutation: atomic create-only ref. No tag was created for compilation.
    created = api("/git/refs", method="POST", body={"ref": "refs/tags/"+TAG, "sha": main})
    need(created["ref"] == "refs/tags/"+TAG, "Unexpected created tag")
    target_tag(main)
    unchanged(marker, main)
    no_target_release()
    release = api("/releases", method="POST",
                  body={"tag_name": TAG, "target_commitish": main, "name": "NEXORA 1.0.0 · Windows x64",
                        "body": "### Скачать для Windows x64\n\n"+links+"\n\n"+note,
                        "draft": True, "prerelease": False, "make_latest": "false"})
    need(integer(release.get("id")) and release["tag_name"] == TAG and release["draft"] is True and
         release["prerelease"] is False and release["assets"] == [], "Unexpected newly created draft")
    release_id = release["id"]
    upload = release["upload_url"].split("{", 1)[0]
    need(urlsplit(upload).path == f"/repos/{REPO}/releases/{release_id}/assets", "Draft upload URL mismatch")
    for name, expected_asset in assets.items():
        payload = (directory/name).read_bytes()
        need(len(payload) == expected_asset["size"] and sha_bytes(payload) == expected_asset["sha256"],
             "Asset changed before upload")
        item = api("", {"name": name}, method="POST", body=payload, upload_url=upload)
        need(item["name"] == name and item["size"] == expected_asset["size"] and
             item.get("digest") == "sha256:"+expected_asset["sha256"] and item.get("state") == "uploaded",
             "Uploaded asset digest missing or different; keep draft")
    draft = api(f"/releases/{release_id}")
    need(draft["tag_name"] == TAG and draft["draft"] is True and draft["prerelease"] is False and
         len(draft["assets"]) == len(ASSETS) and {a["name"] for a in draft["assets"]} == ASSETS and
         all(a.get("digest") == "sha256:"+assets[a["name"]]["sha256"] and a["size"] == assets[a["name"]]["size"]
             and a.get("state") == "uploaded" for a in draft["assets"]), "Draft assets incomplete")
    # Recheck source, previous stable, tag and exact candidate after all uploads.
    production_health(marker)
    unchanged(marker, main)
    target_tag(main)
    need(api(f"/actions/runs/{run_id}")["run_attempt"] == run["run_attempt"], "Candidate re-run during upload")
    final = api(f"/releases/{release_id}", method="PATCH",
                body={"draft": False, "prerelease": False, "make_latest": "true"})
    latest = api("/releases/latest")
    need(final["id"] == release_id and final["tag_name"] == TAG and final["draft"] is False and
         final["prerelease"] is False and latest["id"] == release_id and latest["tag_name"] == TAG,
         "Published release verification failed; manual review")
    target_tag(main)
    summary(f"Published verified stable {TAG}\nSource: {main}\nCandidate run: {run_id}")


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="mode", required=True)
    sub.add_parser("snapshot-stable")  # read-only marker input
    sub.add_parser("validate-source")  # local, no token/network
    sub.add_parser("controller")  # the sole marker-push controller
    pre = sub.add_parser("preflight")
    pre.add_argument("--marker-sha", required=True)
    ev = sub.add_parser("evidence")
    ev.add_argument("--marker-sha", required=True)
    ev.add_argument("--directory", required=True)
    ev.add_argument("--report", required=True)
    ev.add_argument("--native-binary-hash", required=True)
    ev.add_argument("--user-report", required=True)
    ev.add_argument("--package-report", required=True)
    ev.add_argument("--output", required=True)
    for mode in ("prepare-publish", "publish"):
        command_parser = sub.add_parser(mode)
        command_parser.add_argument("--marker-sha", required=True)
        command_parser.add_argument("--source", required=True)
        command_parser.add_argument("--run-id", type=int, required=True)
        command_parser.add_argument("--approval", required=True)
        command_parser.add_argument("--directory", required=True)
        if mode == "publish":
            command_parser.add_argument("--compat-report", required=True)
            command_parser.add_argument("--legacy-report", required=True)
    args = parser.parse_args()
    if args.mode == "snapshot-stable":
        print(json.dumps(stable_snapshot(), indent=2))
    elif args.mode == "validate-source":
        print("Source manifests agree: " + validate_versions())
    elif args.mode == "controller":
        controller()
    elif args.mode == "preflight":
        workflow_context(RELEASE, "workflow_dispatch")
        preflight(args.marker_sha)
        summary("Stable marker, exact integration evidence and previous stable verified.")
    elif args.mode == "evidence":
        workflow_context(RELEASE, "workflow_dispatch")
        evidence(args.marker_sha, args.directory, args.report, args.native_binary_hash, args.output, args.user_report, args.package_report)
    else:
        workflow_context(PUBLISH, "workflow_dispatch")
        if args.mode == "prepare-publish":
            prepare_publish(args.marker_sha, args.source, args.run_id, args.approval, args.directory)
        else:
            publish(args.marker_sha, args.source, args.run_id, args.approval, args.directory, args.compat_report, args.legacy_report)


if __name__ == "__main__":
    main()
