"""Read-only RC3 preflight proposal. No workflow, signing, publication or OAuth.
The trusted controller must obtain Actions metadata and the exact archive
through its authenticated, bounded artifact reader before calling these
validators. Local execution never accepts an alternate pin file or authorizes
a privileged phase. This evidence describes the unsigned synthetic QA build,
NOT the future protected OAuth build.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
from pathlib import Path
import stat
import zipfile


PIN = Path(__file__).with_name("rc3-versioned-evidence-pin.json")
MAX_ARCHIVE = 3_000_000
MAX_MEMBER = 300_000
NEXT_PHASE_KEYS = frozenset({
    "oauth_build_approved", "unsigned_test_approved", "sign_approved",
    "rehearsal_approved", "publish_approved",
})


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def strict_json(data):
    def pairs(items):
        result = {}
        for key, value in items:
            require(key not in result, "Duplicate JSON key")
            result[key] = value
        return result

    def reject_constant(_):
        raise ValueError("Non-finite JSON")

    result = json.loads(data.decode("utf-8-sig"), object_pairs_hook=pairs,
                        parse_constant=reject_constant)
    require(isinstance(result, dict), "Expected JSON object")
    return result


def pinned_input():
    require(PIN.is_file() and not PIN.is_symlink() and PIN.stat().st_size < 65536,
            "Missing exact checked-in RC3 evidence pin")
    pin = strict_json(PIN.read_bytes())
    phases = pin.get("next_phases")
    require(pin.get("production_release_authorized") is False
            and isinstance(phases, dict) and set(phases) == NEXT_PHASE_KEYS
            and all(value is False for value in phases.values()),
            "Evidence pin is not an approval marker")
    return pin


def validate_actions_metadata(pin, run, jobs, artifact, cloud_run, cloud_jobs):
    """Validate metadata from authenticated exact run/attempt endpoints.
    No network or token handling occurs here; caller must authenticate the
    source of these records and separately verify downloaded archive bytes.
    """
    q = pin["qa"]
    for record, expected_id, expected_path in (
        (run, q["run"], q["workflow"]),
        (cloud_run, q["cloud_run"], ".github/workflows/cloud.yml"),
    ):
        require(record.get("id") == expected_id
                and record.get("head_sha") == q["source"]
                and record.get("head_branch") == q["branch"]
                and record.get("event") == q["event"]
                and type(record.get("run_attempt")) is int
                and record["run_attempt"] == q["attempt"] == 1
                and record.get("status") == "completed"
                and record.get("conclusion") == "success"
                and record.get("path") == expected_path
                and record.get("repository", {}).get("id") == pin["repository_id"]
                and record.get("head_repository", {}).get("id") == pin["repository_id"],
                "Exact completed Actions run identity differs")
    for records, job_id, name, run_id, steps, all_steps in (
        (jobs, q["job_id"], q["job"], q["run"], q["required_steps"], q["all_windows_steps"]),
        (cloud_jobs, q["cloud_job_id"], "cloud", q["cloud_run"],
         ["Run npm --prefix cloud ci --ignore-scripts --no-audit --no-fund",
          "Run npm --prefix cloud test", "Run node --test cloud/worker/*.test.mjs"], q["all_cloud_steps"]),
    ):
        matches = [job for job in records if job.get("id") == job_id]
        require(len(records) == len(matches) == 1, "Exact single job not present")
        job = matches[0]
        require(job.get("name") == name and job.get("run_id") == run_id
                and job.get("head_sha") == q["source"]
                and job.get("head_branch") == q["branch"]
                and type(job.get("run_attempt")) is int
                and job["run_attempt"] == q["attempt"] == 1
                and job.get("status") == "completed"
                and job.get("conclusion") == "success", "Exact job did not succeed")
        # This pin describes one completed run, not a reusable approximate gate.
        # Every numbered step, including upload and post-action cleanup, is exact.
        actual = job.get("steps")
        require(isinstance(actual, list) and len(actual) == len(all_steps)
                and all(isinstance(value, dict) and type(value.get("number")) is int
                        and value.get("status") == "completed" and value.get("conclusion") == "success"
                        for value in actual)
                and [{"name": value.get("name"), "number": value["number"]} for value in actual]
                    == all_steps, "Exact complete job step inventory differs")
        for step in steps:
            matched = [value for value in job.get("steps", []) if value.get("name") == step]
            require(len(matched) == 1 and matched[0].get("status") == "completed"
                    and matched[0].get("conclusion") == "success",
                    "Required exact job step did not succeed: " + step)
    a = q["artifact"]
    wr = artifact.get("workflow_run", {})
    require(artifact.get("id") == a["id"] and artifact.get("name") == a["name"]
            and artifact.get("size_in_bytes") == a["archive_bytes"]
            and artifact.get("digest") == "sha256:" + a["archive_sha256"]
            and artifact.get("expired") is False and wr.get("id") == q["run"]
            and wr.get("head_sha") == q["source"] and wr.get("head_branch") == q["branch"]
            and wr.get("repository_id") == pin["repository_id"]
            and wr.get("head_repository_id") == pin["repository_id"],
            "Exact evidence artifact identity differs")


def validate_reports(pin, reports):
    q = pin["qa"]
    prior = pin["prior"]
    proof = reports["unsigned-proof.json"]
    require(proof.get("base") == pin["released_source"]
            and proof.get("product_source") == pin["product_source"]
            and proof.get("product_tree") == pin["product_tree"]
            and proof.get("source_parent") == pin["candidate_source"]
            and proof.get("source_tree") == pin["candidate_tree"]
            and proof.get("workflow_commit") == q["source"]
            and proof.get("version") == pin["version"]
            and proof.get("actual_app_version") == pin["version"]
            and proof.get("actual_installer_version") == pin["version"]
            and proof.get("sidecar_sha256") == prior["sidecar_sha256"]
            and proof.get("native_qa") is True
            and all(proof.get(key) is False for key in
                    ("published", "signed", "production_deployed", "real_google",
                     "physical_game", "hardware_blur")),
            "Unsigned QA proof source or claim differs")
    files = proof["candidate"]
    require(set(files) == {"Nexora.exe", "update.exe", "update-recovery.exe", "Nexora-Setup.exe",
                           "NEXORA-Portable-1.0.0-rc.3.zip", "SHA256SUMS.txt"}
            and files == pin["qa_package_files"]
            and all(type(value.get("size")) is int and value["size"] > 0 for value in files.values())
            and files["Nexora.exe"]["sha256"] == pin["qa_binary_sha256"]
            and files["Nexora.exe"]["size"] <= 120_000_000
            and files["update.exe"] == files["update-recovery.exe"]
            and files["update.exe"]["size"] <= 120_000_000,
            "Unsigned QA package evidence differs")
    p = reports["exact-prior-proof.json"]
    require(p["run"] == prior["signed_run"] and p["artifact"] == prior["artifact"]
            and p["archive_sha256"] == prior["archive_sha256"]
            and p["signed_proof_sha256"] == prior["signed_proof_sha256"]
            and p["source"] == prior["source"] and p["sidecar_size"] == prior["sidecar_bytes"]
            and p["sidecar_sha256"] == prior["sidecar_sha256"] and p["published"] is False
            and p["source_binaries"] == prior["source_binaries"],
            "Frozen signed prior provenance differs")
    for label, version, app, setup in (
        ("prior", prior["version"], p["source_binaries"]["Nexora.exe"],
         p["source_binaries"]["Nexora-Setup.exe"]),
        ("candidate", pin["version"], files["Nexora.exe"]["sha256"],
         files["Nexora-Setup.exe"]["sha256"]),
    ):
        pe = reports["installer-pe-version.json"][label]
        require(pe == proof["installer_version_pair"][label]
                and pe["semantic"] == version and pe["installed_display_version"] == version
                and pe["raw_length"] == 50 and pe["trailing_ascii_spaces"] == 40
                and pe["numeric_product"] == pe["numeric_file"] == "1.0.0.0"
                and pe["setup_sha256"] == setup and pe["installed_binary_sha256"] == app
                and pe["registry_views"] == [512, 256], "Actual installer version evidence differs")
        require(proof["actual_updater_versions"][label] ==
                {"update.exe": version, "update-recovery.exe": version},
                "Actual updater version evidence differs")
    migration = reports["rc2-copy-probe.json"]
    require(migration["schema"] == 21 and migration["candidate"] == pin["qa_binary_sha256"]
            and migration["prior"] == p["source_binaries"]["Nexora.exe"]
            and migration["prior_version"] == prior["version"]
            and migration["candidate_version"] == pin["version"]
            and migration["updater_versions"] == proof["actual_updater_versions"]
            and all(migration[key] is True for key in
                    ("actual_prior_probe", "actual_unsigned_candidate_probe",
                     "source_db_and_media_untouched"))
            and migration["signed_apply_verified"] is False,
            "Copy migration evidence differs")
    installer = reports["installer-smoke.json"]
    require(installer["sqlite_schema"] == 21 and all(installer[key] == "passed" for key in
            ("portable_upgrade", "installed_upgrade", "corrupt_database_unmodified_on_startup",
             "isolated_install_uninstall", "tray_game_start_exit", "legacy_migration_and_backup")),
            "Native migration/installer checks missing")
    pair = installer["widgetGeometryPair"]
    require(pair["allPassed"] is True and all(case["supportedZoomPassed"] is True
            for case in pair["cases"].values()) and set(pair["cases"]) == {"prior", "candidate"},
            "Paired zoom checks missing")
    for original in ("priorOriginalExternalProbes", "originalExternalProbes"):
        cases = installer[original]
        require([case["context"] for case in cases] == ["initial", "postGame"],
                "Original widget cases missing")
        for case in cases:
            probe = case["probe"]
            require(probe["outcome"] == probe["finalOutcome"] == "enlarged"
                    and [sample["targetMs"] for sample in probe["samples"]] ==
                    [0, 100, 400, 1000, 2000]
                    and all(sample["geometry"]["size"] == [380, 250]
                            for sample in probe["samples"]), "Original widget probe differs")
    native = reports["stable-user-native-report.json"]
    require(native["sourceSha"] == q["source"] and native["binarySha256"] == pin["qa_binary_sha256"]
            and native["allPassed"] is True and set(native["checks"]) ==
            {"fresh", "upgrade", "offline", "farm-rules", "resources-admin", "resources-reopen"},
            "Native user proof differs")
    for case in native["checks"].values():
        require(all(case[key] is True for key in ("cleanNativeExit", "dbIntegrity",
                "noCloudIdentity", "freshWebviewProfile"))
                and all(value is True for value in case["scenario"].values()),
                "Native user case incomplete")
    require(native["visualComposition"] == reports["visual/metrics.json"]
            and native["visualComposition"]["desktop"] == "verified"
            and native["visualComposition"]["nativeBlur"] == "server-policy",
            "Native compositor evidence differs")
    alpha = reports["native-navigation-alpha.json"]
    require(alpha["sourceSha"] == q["source"] and alpha["appVersion"] == pin["version"]
            and alpha["buildRevision"] == q["source"][:12] and alpha["windowAlpha"] == 0.65,
            "Native navigation version/provenance differs")
    for label, selector, value in (("bottom", ".bottom-nav", 179), ("sidebar", ".sidebar", 180)):
        require(alpha[label] == {"selector": selector, "alpha": [value] * 9, "dpr": 1,
                                "opticalHost": False, "backdropFilter": "none"},
                "Actual navigation raster differs")
    achievement = reports["achievement-native.json"]
    require(achievement["sourceSha"] == q["source"]
            and achievement["binarySha256"] == pin["qa_binary_sha256"]
            and achievement["physicalGame"] is achievement["hardwareBlur"] is False
            and achievement["checks"] == dict.fromkeys(
                ("actualLocalUnlock", "separateTopmostNoActivateWindow", "ownedForegroundUnchanged",
                 "nativeMouseActivateRejected", "timeout", "noDuplicateRecross", "durableUnlock",
                 "sqliteIntegrity"), True), "Native achievement evidence differs")
    denial = reports["vexora-denial.json"]
    require(denial["bundled"] is True and denial["standaloneHandoffRequested"] is False
            and denial["checks"] == {
                "fresh-nexora-startup": {"normalWindowAndExit": True},
                "entitlement-denied-local": dict.fromkeys(
                    ("localProfileDenied", "directLaunchDenied", "noSidecarMaterialized",
                     "freshWebviewProfile", "noSeparateNativeWindow", "ledgerPreserved"), True)},
            "Packaged local VEXORA denial differs")


def validate_archive(data, pin):
    artifact = pin["qa"]["artifact"]
    require(0 < len(data) <= MAX_ARCHIVE and len(data) == artifact["archive_bytes"]
            and sha(data) == artifact["archive_sha256"], "Exact QA archive bytes differ")
    expected = artifact["entries"]
    reports = {}
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        infos = archive.infolist()
        require(len(infos) == len(expected) == 25
                and {info.filename for info in infos} == set(expected),
                "QA archive allowlist differs or contains duplicates")
        for info in infos:
            name = info.filename
            record = expected[name]
            require(not info.is_dir() and not stat.S_ISLNK(info.external_attr >> 16)
                    and not info.flag_bits & 1
                    and 0 < info.file_size <= MAX_MEMBER
                    and info.file_size == record["size"], "Unsafe or changed QA archive member")
            member = archive.read(info)
            require(len(member) == record["size"] and sha(member) == record["sha256"],
                    "Pinned QA archive member bytes differ")
            if name.endswith(".json"):
                reports[name] = strict_json(member)
            else:
                require(name.startswith("visual/") and name.endswith(".png")
                        and member.startswith(b"\x89PNG\r\n\x1a\n"), "Unexpected QA asset")
    require(len(reports) == 11, "Expected eleven exact JSON proofs")
    validate_reports(pin, reports)
    return reports


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    require(args.archive.is_file() and not args.archive.is_symlink()
            and args.archive.stat().st_size <= MAX_ARCHIVE, "Unsafe archive path")
    pin = pinned_input()
    validate_archive(args.archive.read_bytes(), pin)
    print("Exact local unsigned RC3 QA archive verified; authenticated Actions metadata and independent phase approval still required. Not a release.")


if __name__ == "__main__":
    main()
