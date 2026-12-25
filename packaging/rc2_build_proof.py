"""RC2-only, local read-only verification of source QA bundle and unsigned build.
No execution of QA binaries, no network, no signing key. A trusted controller
must validate Actions run/artifact identities separately before invoking this.
"""
from pathlib import Path
import argparse, hashlib, json, os, re, shutil, struct, zipfile

VERSION="1.0.0-rc.2"
VEXORA_SOURCE="ef1ce3a6f2b80ae143b82ca0564634da61b2a807"
VEXORA_TREE="1d61be6198355a778ebc47c190ca5e6be2fb8ec7"
LOCK="b61d2585fd56094b60176d8fac85fbff552847edd9591964071146d0c8f6805c"
EXES=("Nexora.exe","update.exe","update-recovery.exe","Nexora-Setup.exe")
PORTABLE=f"NEXORA-Portable-{VERSION}.zip"
RAW=(*EXES,PORTABLE)
MAX_APP=120_000_000
MAX_SIDECAR=80_000_000
# Exact OAuth-configured RC2 build artifact 17871615100, native installer smoke passed.
# Inno Setup 6.7.1 emits an I386 PE32 bootstrap for the AMD64 application.
SETUP_SIZE=134_299_235
SETUP_SHA256="14d4248d2d48e22398712c7abfdf5c3e048bcdbb3ede9e8e3a310de633edb4c5"

def need(value,message):
    if not value: raise ValueError(message)

def digest(data): return hashlib.sha256(data).hexdigest()
def hexvalue(value,n): return isinstance(value,str) and re.fullmatch(f"[a-f0-9]{{{n}}}",value)
def strict_json(path):
    def no_dups(pairs):
        data={}
        for k,v in pairs:
            need(k not in data,"Duplicate JSON key")
            data[k]=v
        return data
    need(path.is_file() and not path.is_symlink() and path.stat().st_size<=1_000_000,"Invalid proof file")
    return json.loads(path.read_text(encoding="utf-8-sig"),object_pairs_hook=no_dups)

def read_file(path, maximum):
    need(path.is_file() and not path.is_symlink(),"Missing or unsafe artifact")
    before=path.stat().st_size
    need(0<before<=maximum,"Artifact size outside bounds")
    data=path.read_bytes()
    need(len(data)==before,"Artifact changed while reading")
    return data

def is_pe(data,offset=0):
    try:
        if data[offset:offset+2]!=b"MZ":return False
        pe=struct.unpack_from("<I",data,offset+0x3c)[0]+offset
        if pe<offset+0x40 or data[pe:pe+4]!=b"PE\0\0":return False
        machine=struct.unpack_from("<H",data,pe+4)[0]
        opt,chars=struct.unpack_from("<HH",data,pe+20)
        magic=struct.unpack_from("<H",data,pe+24)[0]
        return machine==0x8664 and opt>=2 and chars&2 and not chars&0x2000 and magic==0x20b
    except (struct.error,IndexError):return False

def is_reviewed_setup(data):
    # Exact approved immutable setup bytes only: no generic x86 allowance.
    if len(data)!=SETUP_SIZE or digest(data)!=SETUP_SHA256:return False
    try:
        if data[:2]!=b"MZ":return False
        pe=struct.unpack_from("<I",data,0x3c)[0]
        if pe<0x40 or data[pe:pe+4]!=b"PE\0\0":return False
        machine,sections=struct.unpack_from("<HH",data,pe+4)
        opt,chars=struct.unpack_from("<HH",data,pe+20)
        magic=struct.unpack_from("<H",data,pe+24)[0]
        return (machine==0x14c and magic==0x10b and sections==11 and opt==224
                and chars==0x102 and chars&2 and not chars&0x2000)
    except (struct.error,IndexError):return False

def extract_sidecar(bundle, expected_sha, size):
    need(hexvalue(expected_sha,64) and type(size) is int and 100<size<=MAX_SIDECAR,"Invalid sidecar proof")
    need(0<len(bundle)<=MAX_APP and is_pe(bundle),"Invalid bundled PE")
    offsets=[];at=0;hits=0
    while True:
        at=bundle.find(b"MZ",at)
        if at<0:break
        if at>0 and at+size<=len(bundle) and is_pe(bundle,at):
            hits+=1
            need(hits<=64,"Too many candidate PE headers")
            if digest(memoryview(bundle)[at:at+size])==expected_sha:offsets.append(at)
        at+=2
    need(len(offsets)==1,"Expected exactly one byte-identical embedded source sidecar")
    return bytes(memoryview(bundle)[offsets[0]:offsets[0]+size])

DENIAL_CHECKS=dict.fromkeys(("localProfileDenied","directLaunchDenied","noSidecarMaterialized","freshWebviewProfile","noSeparateNativeWindow","ledgerPreserved"),True)

def validate_denial(denial):
    need(denial.get("bundled") is True and denial.get("standaloneHandoffRequested") is False,"Unexpected authorized or standalone claim")
    need(denial.get("checks")=={"fresh-nexora-startup":{"normalWindowAndExit":True},"entitlement-denied-local":DENIAL_CHECKS},"Missing exact local-only native denial evidence")

def validate_source_bundle(bundle, integration, sidecar, native, denial, source):
    need(hexvalue(source,40),"Invalid source QA SHA")
    checks={"source_tree":True,"locked_dependencies":True,"native_windows":True,"browser":True,"packaged_ocr":True,"standalone_and_embedded_smoke":True,"amd64_pe":True,"vehicle_three_modes_frozen_worker":True,"vehicle_two_frame_privacy_no_persistence_or_alert":True}
    need(sidecar.get("artifact_source")=="vehicle-source-build-embedded-qa" and sidecar.get("verified_build") is True and sidecar.get("checks")==checks,"Incomplete source-sidecar QA")
    need(sidecar.get("source_commit")==VEXORA_SOURCE and sidecar.get("source_tree")==VEXORA_TREE and sidecar.get("dependency_lock_sha256")==LOCK,"Unexpected VEXORA source or dependencies")
    need(sidecar.get("nexora_source")==source and integration.get("nexora_source")==source and native.get("sourceSha")==source,"Mismatched QA source")
    need(sidecar.get("release_published") is False and sidecar.get("physical_game_validation") is False and sidecar.get("bit_reproducible_claim") is False,"Unsupported QA claim")
    need(integration.get("vexora_source")==VEXORA_SOURCE and integration.get("vexora_tree")==VEXORA_TREE and integration.get("vexora_dependency_lock_sha256")==LOCK,"Mismatched integration provenance")
    expected=sidecar.get("sha256");size=sidecar.get("size_bytes")
    need(integration.get("vexora_sha256")==expected,"Mismatched sidecar digest")
    need(integration.get("nexora_sha256")==digest(bundle) and integration.get("nexora_size")==len(bundle),"Mismatched QA bundle")
    need(native.get("allPassed") is True and native.get("binarySha256")==digest(bundle),"Missing matching native user proof")
    validate_denial(denial)
    need(integration.get("inno_engine_version")=="6.7.1" and all(integration.get(k) is True for k in ("vexora_embedded_bytes_verified","native_test_only_accepted_lease_and_revocation","packaged_native_local_denial","stable_native_users")) and all(integration.get(k) is False for k in ("real_google_authorized_packaged_lifecycle","auth_server_deployed","standalone_sidecar_uploaded","published","bit_reproducible_claim","physical_game_validation")),"Incomplete or invalid integration proof")
    return extract_sidecar(bundle,expected,size)

def inspect_unsigned(dist, sidecar_sha, sidecar_size):
    files={}
    for name in RAW:
        files[name]=read_file(dist/name,250_000_000 if name in (EXES[-1],PORTABLE) else MAX_APP)
    need(all(is_pe(files[name]) for name in EXES[:3]),"Application or updater is not AMD64 PE32+ executable")
    need(is_reviewed_setup(files["Nexora-Setup.exe"]),"Setup differs from exact reviewed Inno PE32 installer")
    need(files["update.exe"]==files["update-recovery.exe"],"Recovery updater differs")
    extract_sidecar(files["Nexora.exe"],sidecar_sha,sidecar_size)
    with zipfile.ZipFile(dist/PORTABLE) as z:
        names=z.namelist()
        need(sorted(names)==sorted(EXES[:3]),"Portable ZIP has missing/duplicate/unexpected members")
        for name in names:
            item=z.getinfo(name)
            need(item.file_size==len(files[name]) and item.file_size<=MAX_APP and not item.flag_bits&1,"Unsafe portable member")
            need(z.read(item)==files[name],"Portable ZIP differs from tested EXE")
    return files

def create_unsigned_proof(a):
    need(hexvalue(a.source,40) and re.fullmatch(r"\d+",a.build_run) and re.fullmatch(r"\d+",a.source_run),"Invalid source/run identifier")
    sidecar=strict_json(a.sidecar)
    need(sidecar["source_commit"]==VEXORA_SOURCE and sidecar["source_tree"]==VEXORA_TREE and sidecar["dependency_lock_sha256"]==LOCK,"Unexpected reviewed VEXORA")
    need(hexvalue(sidecar.get("nexora_source"),40) and sidecar.get("artifact_source")=="vehicle-source-build-embedded-qa" and sidecar.get("verified_build") is True,"Unauthenticated source QA proof")
    files=inspect_unsigned(a.dist,sidecar["sha256"],sidecar["size_bytes"])
    app_hash=digest(files["Nexora.exe"])
    native=strict_json(a.native);lifecycle=strict_json(a.lifecycle);installer=strict_json(a.installer);health=strict_json(a.health)
    need(native.get("allPassed") is True and native.get("sourceSha")==a.source and native.get("binarySha256")==app_hash,"Native proof not bound to release candidate")
    validate_denial(lifecycle)
    lease_log=read_file(a.lease_log,1_000_000).decode("utf-8-sig")
    need("running 1 test" in lease_log and "1 passed; 0 failed" in lease_log,"Exact native synthetic lease/revocation fixture did not execute")
    # Fresh tester wrapper records exact EXE/installer hashes before/after the existing smoke scripts.
    test=strict_json(a.test_attestation)
    need(test.get("source_sha")==a.source and test.get("binary_sha256")==app_hash and test.get("installer_sha256")==digest(files["Nexora-Setup.exe"]),"Test attestation hashes differ")
    need(test.get("ui_and_rust") is True and test.get("packaged_native_local_denial") is True and test.get("native_test_only_accepted_lease_and_revocation") is True and test.get("browser_regressions") is True and test.get("real_google_authorized_packaged_lifecycle") is False and test.get("auth_server_deployed") is False and test.get("cloud_desktop_oauth_configured") is True,"Release build/test config missing")
    need(installer.get("isolated_install_uninstall")=="passed","Installer smoke did not pass")
    need(health.get("scope")=="existing_profile_preview_only" and health.get("source_sha")==a.source and health.get("initialized") is True and health.get("google_recovery") is True and health.get("owner_routing") is True,"Production cloud health not verified")
    a.output.mkdir(exist_ok=False)
    for name, data in files.items():
        with (a.output/name).open("xb") as target:target.write(data)
    proof={"schema":1,"version":VERSION,"source_sha":a.source,"build_run":a.build_run,"vexora_source_run":a.source_run,
           "source_qa_sha":sidecar["nexora_source"],"vexora_source_proof_sha256":digest(a.sidecar.read_bytes()),
           "evidence_sha256":{name:digest(path.read_bytes()) for name,path in (("native",a.native),("entitlement_denial",a.lifecycle),("native_lease_test",a.lease_log),("installer",a.installer),("cloud",a.health),("test_attestation",a.test_attestation))},
           "cloud_desktop_oauth_configured":True,"vexora_source":VEXORA_SOURCE,"vexora_tree":VEXORA_TREE,"vexora_dependency_lock_sha256":LOCK,
           "vexora_sha256":sidecar["sha256"],"vexora_size":sidecar["size_bytes"],"native_source_sha":a.source,"native_binary_sha256":app_hash,
           "files":{name:{"sha256":digest(data),"size":len(data)} for name,data in files.items()},
           "checks":{"unsigned_build":True,"ui_and_rust":True,"native_user":True,"packaged_native_local_denial":True,"native_test_only_accepted_lease_and_revocation":True,"browser_regressions":True,"real_google_authorized_packaged_lifecycle":False,"auth_server_deployed":False,"installer_install_uninstall":True,
                     "portable_zip_exact":True,"production_cloud_health":True,"no_release_publication":True}}
    with a.proof_output.open("x",encoding="utf-8") as out:json.dump(proof,out,indent=2);out.write("\n")

def main():
    parser=argparse.ArgumentParser();sub=parser.add_subparsers(dest="command",required=True)
    ext=sub.add_parser("extract")
    for field in ("bundle","integration","sidecar","native","denial","output"):ext.add_argument("--"+field,type=Path,required=True)
    ext.add_argument("--source",required=True)
    build=sub.add_parser("freeze")
    for field in ("dist","sidecar","native","lifecycle","lease-log","installer","health","test-attestation","output","proof-output"):build.add_argument("--"+field,type=Path,required=True)
    for field in ("source","build-run","source-run"):build.add_argument("--"+field,required=True)
    args=parser.parse_args()
    need(os.environ.get("GITHUB_ACTIONS")=="true" and os.environ.get("RUNNER_ENVIRONMENT")=="github-hosted","Hosted QA only")
    need(not os.environ.get("NEXORA_UPDATE_SIGNING_KEY") and not os.environ.get("NEXORA_GOOGLE_DESKTOP_SECRET"),"No credentials while testing or extracting")
    if args.command=="extract":
        data=validate_source_bundle(read_file(args.bundle,MAX_APP),strict_json(args.integration),strict_json(args.sidecar),strict_json(args.native),strict_json(args.denial),args.source)
        need(args.output.name=="VEXORA-0.1.0-Portable.exe","Unexpected VEXORA filename")
        with args.output.open("xb") as out:out.write(data)
    else:create_unsigned_proof(args)

if __name__=="__main__":main()
