import tempfile, unittest, zipfile, struct
from types import SimpleNamespace
from pathlib import Path
from rc2_build_proof import *

def pe(fill=0):
    b=bytearray([fill]*512);b[:2]=b"MZ";struct.pack_into("<I",b,0x3c,0x80)
    b[0x80:0x84]=b"PE\0\0";struct.pack_into("<H",b,0x84,0x8664)
    struct.pack_into("<HH",b,0x80+20,32,2);struct.pack_into("<H",b,0x80+24,0x20b)
    return bytes(b)

class RCTest(unittest.TestCase):
    def test_extract_exact_and_reject_dup_or_tamper(self):
        sidecar=pe(1);bundle=pe()+sidecar
        self.assertEqual(extract_sidecar(bundle,digest(sidecar),len(sidecar)),sidecar)
        for candidate in (bundle+sidecar,pe()+pe(2),pe()):
            with self.assertRaises(ValueError):extract_sidecar(candidate,digest(sidecar),len(sidecar))
    def test_unsigned_archive(self):
        sidecar=pe(1);bundle=pe()+sidecar
        with tempfile.TemporaryDirectory() as folder:
            d=Path(folder)
            payload={EXES[0]:bundle,EXES[1]:pe(2),EXES[2]:pe(2),EXES[3]:pe(3)}
            for name,data in payload.items():(d/name).write_bytes(data)
            with zipfile.ZipFile(d/PORTABLE,"w") as z:
                for name in EXES[:3]:z.writestr(name,payload[name])
            self.assertEqual(inspect_unsigned(d,digest(sidecar),len(sidecar))[EXES[0]],bundle)
            with zipfile.ZipFile(d/PORTABLE,"w") as z:
                for name in EXES[:3]:z.writestr(name,pe(9) if name==EXES[0] else payload[name])
            with self.assertRaises(ValueError):inspect_unsigned(d,digest(sidecar),len(sidecar))
            with zipfile.ZipFile(d/PORTABLE,"w") as z:
                for name in EXES[:3]:z.writestr(name,payload[name])
                z.writestr("../escape",b"bad")
            with self.assertRaises(ValueError):inspect_unsigned(d,digest(sidecar),len(sidecar))
    def test_source_qa_binding(self):
        sidecar=pe(1);bundle=pe()+sidecar;source="a"*40
        checks=dict.fromkeys(("source_tree","locked_dependencies","native_windows","browser","packaged_ocr","standalone_and_embedded_smoke","amd64_pe","vehicle_three_modes_frozen_worker","vehicle_two_frame_privacy_no_persistence_or_alert"),True)
        p={"artifact_source":"vehicle-source-build-embedded-qa","verified_build":True,"checks":checks,"source_commit":VEXORA_SOURCE,"source_tree":VEXORA_TREE,
           "dependency_lock_sha256":LOCK,"nexora_source":source,"release_published":False,"physical_game_validation":False,
           "bit_reproducible_claim":False,"sha256":digest(sidecar),"size_bytes":len(sidecar)}
        i={"nexora_source":source,"vexora_source":VEXORA_SOURCE,"vexora_tree":VEXORA_TREE,"vexora_dependency_lock_sha256":LOCK,
           "vexora_sha256":digest(sidecar),"nexora_sha256":digest(bundle),"nexora_size":len(bundle),"vexora_embedded_bytes_verified":True,"native_test_only_accepted_lease_and_revocation":True,"packaged_native_local_denial":True,"real_google_authorized_packaged_lifecycle":False,"auth_server_deployed":False,"inno_engine_version":"6.7.1","stable_native_users":True,
           "standalone_sidecar_uploaded":False,"published":False,"bit_reproducible_claim":False,"physical_game_validation":False}
        n={"sourceSha":source,"allPassed":True,"binarySha256":digest(bundle)}
        d={"bundled":True,"standaloneHandoffRequested":False,"checks":{"fresh-nexora-startup":{"normalWindowAndExit":True},"entitlement-denied-local":DENIAL_CHECKS.copy()}}
        self.assertEqual(validate_source_bundle(bundle,i,p,n,d,source),sidecar)
        for obj,key,bad in [(i,"packaged_native_local_denial",False),(i,"auth_server_deployed",True),(i,"real_google_authorized_packaged_lifecycle",True),(d["checks"]["entitlement-denied-local"],"directLaunchDenied",False),(p,"source_commit","b"*40),(n,"binarySha256","0"*64)]:
            changed=obj[key];obj[key]=bad
            with self.assertRaises(ValueError):validate_source_bundle(bundle,i,p,n,d,source)
            obj[key]=changed

    def test_freeze_requires_same_native_binary_installer_health(self):
        sidecar=pe(1);bundle=pe()+sidecar;source="a"*40
        with tempfile.TemporaryDirectory() as folder:
            root=Path(folder);dist=root/"dist";dist.mkdir()
            data={EXES[0]:bundle,EXES[1]:pe(2),EXES[2]:pe(2),EXES[3]:pe(3)}
            for name,payload in data.items():(dist/name).write_bytes(payload)
            with zipfile.ZipFile(dist/PORTABLE,"w") as z:
                for name in EXES[:3]:z.writestr(name,data[name])
            def proof(name,obj):
                p=root/(name+".json");p.write_text(json.dumps(obj));return p
            a=SimpleNamespace(source=source,build_run="123",source_run="456",dist=dist,output=root/"frozen",proof_output=root/"unsigned.json",
                sidecar=proof("sidecar",{"artifact_source":"vehicle-source-build-embedded-qa","verified_build":True,"nexora_source":"b"*40,"source_commit":VEXORA_SOURCE,"source_tree":VEXORA_TREE,"dependency_lock_sha256":LOCK,"sha256":digest(sidecar),"size_bytes":len(sidecar)}),
                native=proof("native",{"sourceSha":source,"allPassed":True,"binarySha256":digest(bundle)}),
                lifecycle=proof("lifecycle",{"bundled":True,"standaloneHandoffRequested":False,"checks":{"fresh-nexora-startup":{"normalWindowAndExit":True},"entitlement-denied-local":DENIAL_CHECKS}}),
                lease_log=root/"lease.log",
                installer=proof("installer",{"isolated_install_uninstall":"failed"}),
                health=proof("health",{"scope":"existing_profile_preview_only","source_sha":source,"initialized":True,"google_recovery":True,"owner_routing":True}),
                test_attestation=proof("attest",{"source_sha":source,"binary_sha256":digest(bundle),"installer_sha256":digest(data[EXES[3]]),
                    "ui_and_rust":True,"packaged_native_local_denial":True,"native_test_only_accepted_lease_and_revocation":True,"browser_regressions":True,"real_google_authorized_packaged_lifecycle":False,"auth_server_deployed":False,"cloud_desktop_oauth_configured":True}))
            a.lease_log.write_text("running 1 test\n1 passed; 0 failed")
            with self.assertRaises(ValueError):create_unsigned_proof(a)
            a.installer=proof("installer",{"isolated_install_uninstall":"passed"})
            create_unsigned_proof(a)
            result=strict_json(a.proof_output)
            self.assertEqual(result["files"]["Nexora.exe"]["sha256"],digest(bundle))
            self.assertEqual(set(p.name for p in a.output.iterdir()),set(RAW))

if __name__=="__main__":unittest.main()
