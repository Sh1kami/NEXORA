"""Pure tests; never create an actual approval marker or run GitHub actions."""
import json
import hashlib
import unittest
import tempfile
from unittest.mock import patch
from pathlib import Path
import rc3_validate_build_marker as marker

def data(record):
    return json.dumps(record, sort_keys=True, separators=(",", ":")).encode("utf-8")

def sha(raw):
    return hashlib.sha256(raw).hexdigest()

def context():
    # Fabricated unit fixture ONLY; never passed to a real build.
    controller = "a" * 40
    env = {
        "GITHUB_ACTIONS":"true", "RUNNER_ENVIRONMENT":"github-hosted",
        "GITHUB_REPOSITORY":marker.REPO,
        "GITHUB_REPOSITORY_ID":marker.REPO_ID, "GITHUB_REF":"refs/heads/main",
        "GITHUB_REF_TYPE":"branch", "GITHUB_EVENT_NAME":"workflow_dispatch",
        "GITHUB_WORKFLOW_REF":marker.REPO + "/" + marker.WORKFLOW + "@refs/heads/main",
        "GITHUB_SHA":controller, "GITHUB_WORKFLOW_SHA":controller,
        "GITHUB_RUN_ATTEMPT":"1", "GITHUB_RUN_ID":"12345",
    }
    return env, controller

class BuildMarkerTest(unittest.TestCase):
    def test_pure_expected_marker_fixture(self):
        # Synthetic dict and bytes in memory: no true marker file.
        expected = marker.expected_marker()
        raw = data(expected)
        self.assertEqual(marker.validate_marker(raw, sha(raw)), expected)

    def test_each_marker_field_missing_or_changed(self):
        good = marker.expected_marker()
        for key, value in good.items():
            with self.subTest(key=key, operation="remove"):
                modified = good.copy(); del modified[key]
                raw = data(modified)
                with self.assertRaises(ValueError):
                    marker.validate_marker(raw, sha(raw))
            with self.subTest(key=key, operation="alter"):
                modified = good.copy()
                modified[key] = not value if type(value) is bool else value + 1 if type(value) is int else value + "!"
                raw = data(modified)
                with self.assertRaises(ValueError):
                    marker.validate_marker(raw, sha(raw))

    def test_exact_type_and_unknown_fields(self):
        good = marker.expected_marker()
        for key, value in good.items():
            if type(value) in (bool, int):
                with self.subTest(key=key):
                    modified = good.copy()
                    modified[key] = int(value) if type(value) is bool else str(value)
                    raw = data(modified)
                    with self.assertRaises(ValueError): marker.validate_marker(raw, sha(raw))
        good["future_approval"] = False
        raw = data(good)
        with self.assertRaises(ValueError): marker.validate_marker(raw, sha(raw))

    def test_digest_and_parser(self):
        good = data(marker.expected_marker())
        for bad in ("a"*64, "a"*63, "A"*64, ""):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                marker.validate_marker(good, bad)
        for bad in (b"", b"{}", b"[]", b"null", b'{ "schema": 1, "schema": 1 }',
                    b'{"schema":NaN}', b'{"schema":Infinity}', b"\xef\xbb\xbf{}", b"x"*16385):
            with self.subTest(bad=bad[:30]), self.assertRaises((ValueError,UnicodeError)):
                marker.validate_marker(bad, sha(bad))

    def test_context_exact(self):
        env, owner = context()
        self.assertEqual(marker.validate_context(env,owner),
            {"controller_sha":owner, "build_run":12345,"build_attempt":1})
        for key in env:
            for wrong in ("", "not-a-match"):
                with self.subTest(key=key), self.assertRaises(ValueError):
                    marker.validate_context(dict(env, **{key:wrong}),owner)
        for wrong in ("b"*40, "A"*40, "", "a"*39, "../"):
            with self.subTest(owner=wrong), self.assertRaises(ValueError):
                marker.validate_context(env,wrong)
        for run in ("0","-1","1.0","+1","001","1e3","1"*21):
            with self.subTest(run=run), self.assertRaises(ValueError):
                marker.validate_context(dict(env,GITHUB_RUN_ID=run),owner)
        for secret in ("NEXORA_UPDATE_SIGNING_KEY","NEXORA_GOOGLE_DESKTOP_SECRET"):
            with self.subTest(secret=secret), self.assertRaises(ValueError):
                marker.validate_context(dict(env, **{secret:"synthetic"}),owner)

    def test_exact_canonical_worktree_bytes(self):
        canonical = b"a\nb\n"
        for working in (canonical, b"a\r\nb\r\n"):
            self.assertTrue(marker.exact_working_bytes(canonical, working))
        for working in (b"a\r\nb\n", b"a\nb\r\n", b"a\nb", b"\xef\xbb\xbfa\nb\n"):
            self.assertFalse(marker.exact_working_bytes(canonical, working))

    def test_authenticate_deny_modified_ref_before_pin_or_marker_access(self):
        env, owner=context()
        with tempfile.TemporaryDirectory() as td:
            repo=Path(td).resolve()
            top=(str(repo)+"\n").encode()
            with patch.object(marker,"git", side_effect=[top,("b"*40+"\n").encode()]) as g, \
                 patch.object(marker,"committed_bytes") as committed:
                with self.assertRaises(ValueError):
                    marker.authenticate(repo,env,owner,"c"*64)
                committed.assert_not_called()
            for changed in (b" M packaging/rc3_verify_versioned_evidence.py\n", b"?? unexpected.py\n"):
                with patch.object(marker,"git",side_effect=[top,(owner+"\n").encode(),changed]) as g, \
                     patch.object(marker,"committed_bytes") as committed:
                    with self.assertRaises(ValueError):
                        marker.authenticate(repo,env,owner,"c"*64)
                    committed.assert_not_called()
                    self.assertEqual(g.call_args.args[-1],"--untracked-files=all")

    def test_authenticate_reject_symlink_root(self):
        env, owner=context()
        with tempfile.TemporaryDirectory() as td:
            real=Path(td)/"real"; real.mkdir(); link=Path(td)/"link"
            try: link.symlink_to(real,target_is_directory=True)
            except OSError: self.skipTest("symlink fixture unavailable")
            with patch.object(marker,"git") as g, self.assertRaises(ValueError):
                marker.authenticate(link,env,owner,"c"*64)
            g.assert_not_called()


if __name__=="__main__":
    unittest.main()
