"""Pure local tests for the read-only RC3 evidence verifier; no requests or credentials."""
from copy import deepcopy
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from rc3_verify_versioned_evidence import (
    pinned_input, validate_actions_metadata, validate_archive, validate_reports,
)


def metadata_fixture(pin):
    q = pin["qa"]
    def run(number, path):
        return {"id": number, "head_sha": q["source"], "head_branch": q["branch"],
                "event": q["event"], "run_attempt": q["attempt"], "status": "completed",
                "conclusion": "success", "path": path,
                "repository": {"id": pin["repository_id"]},
                "head_repository": {"id": pin["repository_id"]}}
    def job(number, name, run_id, steps):
        return {"id": number, "name": name, "run_id": run_id, "run_attempt": q["attempt"],
                "status": "completed", "head_sha": q["source"], "head_branch": q["branch"],
                "conclusion": "success", "steps": [
                    {**step, "status": "completed", "conclusion": "success"}
                    for step in steps]}
    a = q["artifact"]
    artifact = {"id": a["id"], "name": a["name"], "size_in_bytes": a["archive_bytes"],
                "digest": "sha256:" + a["archive_sha256"], "expired": False,
                "workflow_run": {"id": q["run"], "head_sha": q["source"],
                                 "head_branch": q["branch"], "repository_id": pin["repository_id"],
                                 "head_repository_id": pin["repository_id"]}}
    return (run(q["run"], q["workflow"]), [job(q["job_id"], q["job"], q["run"], q["all_windows_steps"])],
            artifact, run(q["cloud_run"], ".github/workflows/cloud.yml"),
            [job(q["cloud_job_id"], "cloud", q["cloud_run"], q["all_cloud_steps"])])


class MetadataTests(unittest.TestCase):
    def setUp(self):
        self.pin = pinned_input()

    def test_valid_exact_metadata(self):
        validate_actions_metadata(self.pin, *metadata_fixture(self.pin))

    def test_reject_metadata_mutations(self):
        def set_value(record, path, value):
            for key in path[:-1]:
                record = record[key]
            record[path[-1]] = value
        changes = [
            (0, ["head_sha"], "0" * 40), (0, ["head_branch"], "main"),
            (0, ["event"], "workflow_dispatch"), (0, ["run_attempt"], 2),
            (0, ["conclusion"], "failure"), (0, ["repository", "id"], 1),
            (0, ["head_repository", "id"], 1), (0, ["path"], "other.yml"),
            (1, [0, "id"], 1), (1, [0, "run_id"], 1),
            (1, [0, "steps", 0, "conclusion"], "skipped"),
            (2, ["id"], 1), (2, ["digest"], "sha256:" + "0" * 64),
            (2, ["size_in_bytes"], 1), (2, ["expired"], True),
            (2, ["workflow_run", "head_sha"], "0" * 40),
            (2, ["workflow_run", "repository_id"], 1),
            (3, ["conclusion"], "failure"), (4, [0, "steps", 1, "conclusion"], "failure"),
        ]
        for record, path, value in changes:
            with self.subTest(record=record, path=path):
                fixture = metadata_fixture(self.pin)
                set_value(fixture[record], path, value)
                with self.assertRaises(ValueError):
                    validate_actions_metadata(self.pin, *fixture)

    def test_job_attempt_must_be_exact_integer_one(self):
        for record in (1, 4):  # Windows job and cloud job independently.
            for attempt in (None, False, True, "1", 0, 2, 1.0):
                with self.subTest(record=record, attempt=attempt):
                    fixture = metadata_fixture(self.pin)
                    job = fixture[record][0]
                    if attempt is None:
                        del job["run_attempt"]
                    else:
                        job["run_attempt"] = attempt
                    with self.assertRaises(ValueError):
                        validate_actions_metadata(self.pin, *fixture)

    def test_run_attempt_must_be_exact_integer_one(self):
        for record in (0, 3):
            for bad in (None, True, False, 1.0, "1", 0, 2):
                with self.subTest(record=record, attempt=bad):
                    fixture = metadata_fixture(self.pin)
                    fixture[record]["run_attempt"] = bad
                    with self.assertRaises(ValueError):
                        validate_actions_metadata(self.pin, *fixture)

    def test_complete_exact_step_inventory_and_job_source(self):
        for record in (1, 4):
            for mutation in ("remove-post", "reorder", "renumber", "post-failed",
                             "unknown-step", "extra-job", "wrong-source", "wrong-branch"):
                with self.subTest(record=record, mutation=mutation):
                    fixture = metadata_fixture(self.pin)
                    jobs = fixture[record]
                    job = jobs[0]
                    steps = job["steps"]
                    if mutation == "remove-post":
                        steps.pop(-2)
                    elif mutation == "reorder":
                        steps[0], steps[1] = steps[1], steps[0]
                    elif mutation == "renumber":
                        steps[-1]["number"] += 1
                    elif mutation == "post-failed":
                        steps[-2]["conclusion"] = "failure"
                    elif mutation == "unknown-step":
                        steps[-2]["name"] = "Unreviewed step"
                    elif mutation == "extra-job":
                        jobs.append({**job, "id": -1})
                    elif mutation == "wrong-source":
                        job["head_sha"] = "0" * 40
                    else:
                        job["head_branch"] = "main"
                    with self.assertRaises(ValueError):
                        validate_actions_metadata(self.pin, *fixture)

    def test_next_phases_must_have_exact_false_keys(self):
        phases = self.pin["next_phases"]
        malformed = [None, {}, [], "", {**phases, "unexpected": False}]
        for key in phases:
            malformed.append({k: v for k, v in phases.items() if k != key})
            malformed.append({**phases, key: True})
            malformed.append({**phases, key: 0})
        with tempfile.TemporaryDirectory() as root:
            fixture_path = Path(root) / "test-pin.json"
            with patch("rc3_verify_versioned_evidence.PIN", fixture_path):
                fixture_path.write_text(json.dumps(self.pin))
                self.assertEqual(pinned_input(), self.pin)
                for value in malformed:
                    with self.subTest(phases=value):
                        fixture = deepcopy(self.pin)
                        fixture["next_phases"] = value
                        fixture_path.write_text(json.dumps(fixture))
                        with self.assertRaises(ValueError):
                            pinned_input()
                fixture = deepcopy(self.pin)
                del fixture["next_phases"]
                fixture_path.write_text(json.dumps(fixture))
                with self.assertRaises(ValueError):
                    pinned_input()

    def test_duplicate_jobs_and_steps_rejected(self):
        for duplicate in ("job", "step"):
            with self.subTest(duplicate=duplicate):
                fixture = metadata_fixture(self.pin)
                if duplicate == "job":
                    fixture[1].append(deepcopy(fixture[1][0]))
                else:
                    fixture[1][0]["steps"].append(deepcopy(fixture[1][0]["steps"][0]))
                with self.assertRaises(ValueError):
                    validate_actions_metadata(self.pin, *fixture)


@unittest.skipUnless(os.environ.get("NEXORA_RC3_QA_ARCHIVE"),
                     "Exact local archive fixture supplied separately")
class ArchiveTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.pin = pinned_input()
        cls.data = Path(os.environ["NEXORA_RC3_QA_ARCHIVE"]).read_bytes()
        cls.reports = validate_archive(cls.data, cls.pin)

    def test_actual_exact_archive(self):
        self.assertEqual(len(self.reports), 11)
        self.assertEqual(self.reports["unsigned-proof.json"]["version"], "1.0.0-rc.3")

    def test_wrong_archive_bytes_rejected(self):
        for bad in (b"", self.data[:-1], bytes([self.data[0] ^ 1]) + self.data[1:]):
            with self.subTest(length=len(bad)):
                with self.assertRaises(ValueError):
                    validate_archive(bad, self.pin)

    def test_report_mutations_rejected(self):
        changes = [
            ("unsigned-proof.json", ["signed"], True),
            ("unsigned-proof.json", ["source_parent"], "0" * 40),
            ("unsigned-proof.json", ["candidate", "Nexora.exe", "sha256"], "0" * 64),
            ("exact-prior-proof.json", ["sidecar_size"], 1),
            ("installer-pe-version.json", ["candidate", "semantic"], "1.0.0-rc.2"),
            ("installer-pe-version.json", ["candidate", "registry_views"], [512]),
            ("rc2-copy-probe.json", ["source_db_and_media_untouched"], False),
            ("installer-smoke.json", ["installed_upgrade"], "failed"),
            ("installer-smoke.json", ["originalExternalProbes", 1, "probe", "finalOutcome"], "fixed"),
            ("stable-user-native-report.json", ["allPassed"], False),
            ("native-navigation-alpha.json", ["bottom", "alpha"], [255] * 9),
            ("achievement-native.json", ["checks", "ownedForegroundUnchanged"], False),
            ("vexora-denial.json", ["checks", "entitlement-denied-local", "directLaunchDenied"], False),
        ]
        for name, path, value in changes:
            with self.subTest(name=name, path=path):
                fixture = deepcopy(self.reports)
                record = fixture[name]
                for key in path[:-1]:
                    record = record[key]
                record[path[-1]] = value
                with self.assertRaises(ValueError):
                    validate_reports(self.pin, fixture)

    def test_exact_package_and_frozen_prior_identity_mutations(self):
        for name in self.pin["qa_package_files"]:
            for key, value in (("sha256", "0" * 64), ("size", 1), ("size", True)):
                with self.subTest(name=name, key=key, value=value):
                    fixture = deepcopy(self.reports)
                    fixture["unsigned-proof.json"]["candidate"][name][key] = value
                    with self.assertRaises(ValueError):
                        validate_reports(self.pin, fixture)
        for name in self.pin["prior"]["source_binaries"]:
            with self.subTest(prior=name):
                fixture = deepcopy(self.reports)
                fixture["exact-prior-proof.json"]["source_binaries"][name] = "0" * 64
                with self.assertRaises(ValueError):
                    validate_reports(self.pin, fixture)


if __name__ == "__main__":
    unittest.main()
