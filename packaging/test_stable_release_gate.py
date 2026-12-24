"""Offline tests; every API/command involving remote release writes is mocked."""
import copy
import datetime as dt
import importlib.util
from pathlib import Path
import os
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("gate", Path(__file__).with_name("stable_release_gate.py"))
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


def marker():
    review = {flag: True for flag in gate.REVIEW_FLAGS}
    review.update(source_sha="a"*40, reviewed_at=dt.datetime.now(dt.timezone.utc).isoformat().replace("+00:00","Z"),
                  google_report_sha256="b"*64, migration_report_sha256="c"*64, production_endpoint_sha256="d"*64)
    return {"schema":1, "version":"0.6.0", "approval":"PUBLISH v0.6.0",
            "integration_run_id":12, "integration_run_attempt":1, "integration_source_sha":"a"*40,
            "expected_stable":{"tag":"v0.5.3","release_id":9,"ref_sha":"e"*40,"ref_type":"commit","fingerprint":"f"*64},
            "production_review":review}


def report():
    flags = ("authenticatedIframe","unauthenticatedRejected","manualOnly","noTokenInBrowserStorage",
             "noSeparateNativeWindow","ledgerPreserved","parentCleanup","standaloneFixtureRead",
             "standalonePreferencesApplied","noRepeatedOnboarding","sameStandaloneDatabase",
             "noMigrationOrReplacement","freshWebviewProfile")
    return {"bundled":True,"standaloneHandoffVerified":True,"desktopMode":"hosted-interactive-default",
            "checks":{"fresh-nexora-startup":{"normalWindowAndExit":True},
                      "lifecycle":dict.fromkeys(flags+("backgroundReuse","explicitStop","reopened","offlineRulesLoaded"),True),
                      "parent-loss":dict.fromkeys(flags,True),
                      "standalone-lock":dict.fromkeys(("concurrentWriterRejected","standaloneRemainedHealthy",
                                                       "exclusiveLockReleased","existingProductionData","ledgerPreserved"),True)}}


class GateTest(unittest.TestCase):
    def test_marker_exact_review_and_no_fake_eligibility(self):
        valid = marker()
        self.assertEqual(gate.validate_marker(valid), valid)
        mutations = [
            dict(valid, approval="publish"), dict(valid, version="0.6.0-rc.14"),
            dict(valid, integration_run_id=True), dict(valid, integration_source_sha="x"*40),
            dict(valid, expected_stable=dict(valid["expected_stable"],tag="v0.5.4")),
            dict(valid, production_review=dict(valid["production_review"], production_backup=False)),
            dict(valid, production_review=dict(valid["production_review"], donations_disabled=False)),
            dict(valid, production_review=dict(valid["production_review"], google_report_sha256="0"*64)),
            dict(valid, production_review=dict(valid["production_review"], source_sha="e"*40)),
            dict(valid, production_review=dict(valid["production_review"], reviewed_at="2000-01-01T00:00:00Z")),
            dict(valid, production_review=dict(valid["production_review"], arbitrary=True)),
        ]
        for bad in mutations:
            with self.subTest(bad=bad), self.assertRaises(RuntimeError):
                gate.validate_marker(bad)
        with self.assertRaises(RuntimeError):
            gate.decode('{"schema": 1, "schema": 1}')
        with self.assertRaises(ValueError):
            gate.decode('{"x": NaN}')

    def test_native_requires_all_real_checks(self):
        valid=report()
        gate.native_proof(valid)
        for phase, field in (("lifecycle","authenticatedIframe"),("lifecycle","freshWebviewProfile"),
                             ("parent-loss","noMigrationOrReplacement"),("standalone-lock","exclusiveLockReleased")):
            bad=copy.deepcopy(valid); bad["checks"][phase][field]=1
            with self.assertRaises(RuntimeError): gate.native_proof(bad)
        with self.assertRaises(RuntimeError):
            gate.native_proof(dict(valid, desktopMode="private-debug"))

    def test_moved_main_changed_stable_preexisting_tag_or_draft_fail_closed(self):
        m,main=marker(),"d"*40
        def read(path, query=None, absent=False):
            if path=="/git/ref/heads/main": return {"object":{"type":"commit","sha":main}}
            if path=="/git/ref/tags/v0.6.0": return None
            if path=="/releases/tags/v0.6.0": return None
            if path=="/releases": return []
            self.fail(path)
        with patch.object(gate,"api",side_effect=read),patch.object(gate,"stable_snapshot",return_value=m["expected_stable"]):
            gate.absent_target(m,main)
            with self.assertRaises(RuntimeError): gate.absent_target(m,"e"*40)
        with patch.object(gate,"api",side_effect=read),patch.object(gate,"stable_snapshot",return_value={}):
            with self.assertRaises(RuntimeError): gate.absent_target(m,main)
        for existing in ("/git/ref/tags/v0.6.0","/releases/tags/v0.6.0","/releases"):
            def exists(path,query=None,absent=False):
                if path==existing: return [{"tag_name":"v0.6.0"}] if path=="/releases" else {"id":1}
                return read(path,query,absent)
            with patch.object(gate,"api",side_effect=exists),patch.object(gate,"stable_snapshot",return_value=m["expected_stable"]):
                with self.assertRaises(RuntimeError): gate.absent_target(m,main)

    def test_public_health_is_actual_migration_and_no_payment_links(self):
        m=marker()
        url="https://script.google.com/macros/s/Example123/exec"
        m["production_review"]["production_endpoint_sha256"]=gate.sha_bytes(url.encode())
        healthy={key:True for key in ("ok","initialized","static_locking","google_recovery","owner_routing","ai_profile_grants")}
        with patch.dict(os.environ,{"NEXORA_CLOUD_ENDPOINT":url,"NEXORA_AI_ENDPOINT":"https://nexora-ai.nexora-shikami.workers.dev/ask"}):
            with patch.object(gate,"public_json",side_effect=[healthy,{"providers":[]}]):
                gate.production_health(m)
            with patch.object(gate,"public_json",return_value=dict(healthy,static_locking=False)):
                with self.assertRaises(RuntimeError): gate.production_health(m)
            with patch.object(gate,"public_json",side_effect=[healthy,{"providers":[{"id":"donatello"}]}]):
                with self.assertRaises(RuntimeError): gate.production_health(m)
            with patch.dict(os.environ,{"NEXORA_CLOUD_ENDPOINT":"https://evil.test/exec"}):
                with patch.object(gate,"public_json") as network:
                    with self.assertRaises(RuntimeError): gate.production_health(m)
                    network.assert_not_called()

    def test_controller_marker_exact_source_diff_only(self):
        m=marker()
        def fake(path, *args, **kwargs):
            if str(path)=="ui/package-lock.json" or str(path)=="ui/package.json" or str(path)=="tauri.conf.json":
                return {"version":"0.6.0"}
            self.fail(path)
        with tempfile.TemporaryDirectory() as folder:
            original=Path.cwd()
            os.chdir(folder)
            try:
                Path("Cargo.toml").write_text('[package]\nversion="0.6.0"\n')
                Path("CHANGELOG.md").write_text("## 0.6.0\n\nStable notes\n")
                with patch.object(gate,"file_json",side_effect=fake),patch.object(gate,"command") as cmd:
                    def source_command(*args, **kwargs):
                        if "rev-list" in args: return "d"*40+" "+"e"*40
                        if "--name-status" in args: return "A\0packaging/stable-release-request.json\0"
                        return ""
                    cmd.side_effect=source_command
                    gate.source_guard(m,"d"*40)
                    cmd.side_effect=lambda *args,**kwargs: "A\0packaging/stable-release-request.json\0M\0src/main.rs\0" if "--name-status" in args else source_command(*args,**kwargs)
                    with self.assertRaises(RuntimeError): gate.source_guard(m,"d"*40)
                    # A marker modification compared with the true parent must
                    # never wake a second release even when absent in tested source.
                    cmd.side_effect=lambda *args,**kwargs: "M\0packaging/stable-release-request.json\0" if "--name-status" in args and "e"*40 in args else source_command(*args,**kwargs)
                    with self.assertRaises(RuntimeError): gate.source_guard(m,"d"*40)
                    # Intentional explicit merge from the tested branch is valid
                    # only when neither parent contains the marker.
                    def merge_command(*args,**kwargs):
                        if "rev-list" in args: return "d"*40+" "+"e"*40+" "+"a"*40
                        return source_command(*args,**kwargs)
                    cmd.side_effect=merge_command
                    gate.source_guard(m,"d"*40)
                    cmd.side_effect=lambda *args,**kwargs: "marker-present" if "ls-tree" in args and "e"*40 in args else merge_command(*args,**kwargs)
                    with self.assertRaises(RuntimeError): gate.source_guard(m,"d"*40)
                    cmd.side_effect=lambda *args,**kwargs: "d"*40+" "+"e"*40+" "+"b"*40 if "rev-list" in args else merge_command(*args,**kwargs)
                    with self.assertRaises(RuntimeError): gate.source_guard(m,"d"*40)
            finally: os.chdir(original)

    def test_rc13_compat_report_bound_to_exact_signed_candidate(self):
        with tempfile.TemporaryDirectory() as folder:
            root=Path(folder)
            manifest=root/"update-manifest.json"; manifest.write_text("{}")
            value={"status":"verified","version":"0.6.0","old_version":"0.6.0-rc.13",
                   "old_tag_sha":"cf810de4ae5108a7288396476a0f456b3e7f781e",
                   "old_updater_sha256":"107a3a2f7c6e96c1e7b0df02ccc69544aaba93615200436effd533a1ec30edf1",
                   "key_id":"33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86",
                   "candidate_manifest_sha256":gate.sha_file(manifest),"max_file_bytes":120000000}
            proof=root/"rc13.json"; proof.write_text(gate.json.dumps(value))
            gate.rc13_proof(proof,root)
            manifest.write_text('{"tampered":true}')
            with self.assertRaises(RuntimeError): gate.rc13_proof(proof,root)

    def test_candidate_proof_exact_marker_source_attempt_asset_and_native(self):
        m=marker()
        run={"id":42,"run_attempt":3}
        main="a"*40
        digest="b"*64
        pin={"tag":"v0.1.0-rc.6","sha256":"c"*64,"size_bytes":123,"source_commit":"d"*40}
        assets={name:{"sha256":"e"*64,"size":100} for name in gate.ASSETS}
        proof={"schema":1,"version":"0.6.0","source_sha":main,"run_id":42,"run_attempt":3,
               "marker_sha256":digest,"integration_run_id":m["integration_run_id"],
               "native_report_sha256":"f"*64,"native_binary_sha256":"e"*64,"user_native_report_sha256":"9"*64,
               "pin_sha256":gate.sha_bytes(gate.canonical(pin)),"assets":assets}
        with patch.object(gate,"file_json",return_value=pin):
            self.assertEqual(gate.validate_evidence(proof,run,m,main,digest,"f"*64,"9"*64),assets)
            for changed in (dict(proof,run_attempt=2),dict(proof,marker_sha256="1"*64),
                            dict(proof,source_sha="2"*40),dict(proof,native_binary_sha256="3"*64),
                            dict(proof,native_report_sha256="4"*64),dict(proof,user_native_report_sha256="5"*64),dict(proof,assets={"fake.exe":{"sha256":"e"*64,"size":100}})):
                with self.assertRaises(RuntimeError):
                    gate.validate_evidence(changed,run,m,main,digest,"f"*64,"9"*64)

    def test_stable_native_user_report_exact_modes_and_binary(self):
        from stable_native_user_smoke import MODES, scenario_reply
        from native_main_visual import HOST_VISUAL_CHECKS
        source,binary="a"*40,"b"*64
        report={"schema":1,"sourceSha":source,"binarySha256":binary,"desktopMode":"hosted-interactive-default",
                "allPassed":True,"visualComposition":{
                    "desktop":"verified","nativeBlur":"verified","outsideContrast":221,
                    "hostEvidence":{"productType":1,"remoteSession":False,"wtsProtocol":0,"compositionEnabled":True},
                    "opaqueEdgeContrast":1,"clearEdgeContrast":80,"clearEdgeUniformity":2,
                    "clearFineContrast":79,"blurredEdgeContrast":78,"blurredFineContrast":10,
                    "opaqueWorkspaceContrast":1,"clearWorkspaceContrast":35,"blurredWorkspaceContrast":34,
                    "nonClientRenderingDisabled":True,"perimeterClearColorDelta":2,"perimeterBlurredColorDelta":3},
                "checks":{
                    mode:{"scenario":dict.fromkeys(fields,True),"cleanNativeExit":True,"dbIntegrity":True,
                          "noCloudIdentity":True,"freshWebviewProfile":True,"legacyBackupVerified":mode=="upgrade"}
                    for mode,fields in MODES.items()}}
        gate.user_native_proof(report,source,binary)
        with self.assertRaises(RuntimeError): gate.user_native_proof(report,"c"*40,binary)
        with self.assertRaises(RuntimeError): gate.user_native_proof(report,source,"d"*64)
        bad=copy.deepcopy(report);del bad["checks"]["resources-reopen"]
        with self.assertRaises(RuntimeError): gate.user_native_proof(bad,source,binary)
        bad=copy.deepcopy(report);bad["checks"]["resources-admin"]["scenario"]["adminUnauthorized"]=False
        with self.assertRaises(RuntimeError): gate.user_native_proof(bad,source,binary)
        bad=copy.deepcopy(report);bad["checks"]["upgrade"]["legacyBackupVerified"]=False
        with self.assertRaises(RuntimeError): gate.user_native_proof(bad,source,binary)
        bad=copy.deepcopy(report);bad["visualComposition"]["clearEdgeContrast"]=0
        with self.assertRaises(RuntimeError): gate.user_native_proof(bad,source,binary)
        bad=copy.deepcopy(report);bad["visualComposition"]["clearWorkspaceContrast"]=2
        with self.assertRaises(RuntimeError): gate.user_native_proof(bad,source,binary)
        bad=copy.deepcopy(report);bad["visualComposition"]["nativeBlur"]="unknown"
        with self.assertRaises(RuntimeError): gate.user_native_proof(bad,source,binary)
        # Same-alpha tinted rim (the exact physical screenshot failure) must
        # fail even when every old broad/fine contrast metric passes.
        for field,value in (("perimeterClearColorDelta",20),("perimeterBlurredColorDelta",20),
                            ("nonClientRenderingDisabled",False)):
            bad=copy.deepcopy(report);bad["visualComposition"][field]=value
            with self.assertRaises(RuntimeError):gate.user_native_proof(bad,source,binary)
        bad=copy.deepcopy(report);bad["visualComposition"]["blurredFineContrast"]=79
        with self.assertRaises(RuntimeError): gate.user_native_proof(bad,source,binary)
        # An opaque black brush mixed at half opacity is just dimming, not blur.
        bad=copy.deepcopy(report);bad["visualComposition"].update(blurredEdgeContrast=40,blurredFineContrast=39)
        with self.assertRaises(RuntimeError): gate.user_native_proof(bad,source,binary)
        supported=copy.deepcopy(report);supported["visualComposition"].update(
            nativeBlur="server-policy",blurredEdgeContrast=80,blurredFineContrast=79,blurredWorkspaceContrast=35)
        with self.assertRaises(RuntimeError): gate.user_native_proof(supported,source,binary)
        supported["visualComposition"]["hostEvidence"]["productType"]=3
        gate.user_native_proof(supported,source,binary)
        supported["visualComposition"]["blurredEdgeContrast"]=0
        with self.assertRaises(RuntimeError): gate.user_native_proof(supported,source,binary)
        remote=copy.deepcopy(report);remote["visualComposition"].update(
            nativeBlur="remote-session",blurredEdgeContrast=80,blurredFineContrast=79,blurredWorkspaceContrast=35)
        with self.assertRaises(RuntimeError): gate.user_native_proof(remote,source,binary)
        remote["visualComposition"]["hostEvidence"]["wtsProtocol"]=2
        gate.user_native_proof(remote,source,binary)
        sample={"mode":"fresh","success":True,"checks":dict.fromkeys(MODES["fresh"]-HOST_VISUAL_CHECKS,True)}
        self.assertEqual(scenario_reply(gate.json.dumps(sample),"fresh"),sample["checks"])
        with self.assertRaises(AssertionError): scenario_reply(gate.json.dumps(sample),"offline")
        with self.assertRaises(AssertionError): scenario_reply(gate.json.dumps(sample)+"\nextra","fresh")

    def test_candidate_runtime_never_receives_publisher_write_token(self):
        with patch.dict(os.environ,{"GH_TOKEN":"synthetic-token","NEXORA_UPDATE_SIGNING_KEY":"synthetic-key",
                                    "NEXORA_GOOGLE_DESKTOP_SECRET":"synthetic-secret","NEXORA_UPDATE_PUBLIC_KEY":"public"}):
            with patch.object(gate,"command") as run:
                gate.verify_signed_runtime("candidate")
                env=run.call_args.kwargs["env"]
                for name in ("GH_TOKEN","NEXORA_UPDATE_SIGNING_KEY","NEXORA_GOOGLE_DESKTOP_SECRET"):
                    self.assertNotIn(name,env)
                self.assertEqual(env["NEXORA_UPDATE_PUBLIC_KEY"],"public")

    def test_mutating_publish_stops_before_ref_if_approval_missing(self):
        with patch.object(gate,"api") as remote, patch.object(gate,"preflight") as pre:
            with self.assertRaises(RuntimeError):
                gate.publish("b"*64,"a"*40,12,"not approved","candidate","proof.json","legacy.json")
            pre.assert_not_called(); remote.assert_not_called()


if __name__=="__main__":
    unittest.main()
