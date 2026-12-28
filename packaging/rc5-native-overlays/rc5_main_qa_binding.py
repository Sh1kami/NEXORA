"""Inactive source-only proposal. Authenticated main-controller protected RC5 native QA.
Upstream exact Actions attempt/job/artifact authentication is a separate mandatory gate.
No real account/game, signing, publication or deployment. Never activate standalone.
"""
from __future__ import annotations
import argparse,base64,hashlib,io,json,math,os,re,stat,struct,subprocess,sys,types,zipfile,zlib
from dataclasses import dataclass
from pathlib import Path

INACTIVE=False
SOURCE='6699a99e25f2aacb98e293d3efe3298ba28c7ed4'
TREE='72fe591ac4178f3b4308270cb3d1be96ab87e1d1'
CANDIDATE_PARENT='47fa0a85dbcc084f2f77162e9a85317a3235899a'
TEMPLATE_COMMIT='946456f222b4528b1b501381144bd083bf947ada'
TEMPLATE_QA='62351307b4a55af0539fccf6c58d949dadda1b77'
VERSION='1.0.0-rc.5'
PRIOR_VERSION='1.0.0-rc.4'
KEY='33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86'
SIDE_SHA='4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c'
SIDE_PROOF='b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692'
SIDE_SIZE=52503275
SIDE_SOURCE='ef1ce3a6f2b80ae143b82ca0564634da61b2a807'
SIDE_TREE='1d61be6198355a778ebc47c190ca5e6be2fb8ec7'
SIDE_LOCK='b61d2585fd56094b60176d8fac85fbff552847edd9591964071146d0c8f6805c'
SIDE_QA='595f272bbced8b30e4cf7046819112831e5b2815'
EXES=('Nexora.exe','update.exe','update-recovery.exe')
SETUP='Nexora-Setup.exe'; PORTABLE=f'NEXORA-Portable-{VERSION}.zip'; NAMES=(*EXES,SETUP,PORTABLE)
OVERLAYS=('rc5-main-achievement-native-case.mjs','rc5-main-installer-smoke.py','rc5-main-native-user-cases.mjs','rc5-main-native-user-smoke.py','rc5-main-public-safe-qa.py','rc5_main_qa_binding.py','reset_native_smoke.py','reset_native_smoke.mjs')
EVIDENCE_NAMES={'installer-smoke.json','installer-diagnostics.json','installer-pe-version.json','rc4-copy-probe.json','stable-user-native-report.json','native-navigation-alpha.json','vexora-denial.json','achievement-native.json','exact-prior-proof.json','reset-native.json','visual/metrics.json'}
EVIDENCE_NAMES|={f'visual/{profile}-{pattern}-{n}.png' for profile,pattern in (('opaque','uniform'),('clear','uniform'),('clear','fine'),('blurred','uniform'),('blurred','fine'),('perimeter-clear','uniform'),('perimeter-blurred','uniform')) for n in (0,1)}
TEXT_EXT={'.py','.mjs','.ps1','.json','.iss','.rc','.txt','.md','.yml','.yaml'}

def need(ok,msg):
    if not ok: raise RuntimeError(msg)
def sha(data):return hashlib.sha256(data).hexdigest()
def git_blob(data):return hashlib.sha1(b'blob '+str(len(data)).encode('ascii')+b'\0'+data).hexdigest()
def file_sha(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def hx(s,n):return isinstance(s,str) and re.fullmatch(r'[0-9a-f]{'+str(n)+'}',s) is not None
def clean_path(p):
    st=p.lstat();need(not stat.S_ISLNK(st.st_mode) and not getattr(st,'st_file_attributes',0)&getattr(stat,'FILE_ATTRIBUTE_REPARSE_POINT',0x400),'Unsafe symlink/reparse path')
    return p

def load_json(raw):
    def pairs(rows):
        d={}
        for k,v in rows:need(k not in d,'Duplicate JSON key');d[k]=v
        return d
    need(len(raw)<=1_000_000,'JSON exceeds bound')
    def nonfinite(value):
        raise RuntimeError('Nonfinite JSON number')
    return json.loads(raw.decode('utf-8-sig'),object_pairs_hook=pairs,parse_constant=nonfinite)

def disk(path,maximum):
    clean_path(path);need(path.is_file() and 0<path.stat().st_size<=maximum,'Missing or oversized input')
    raw=path.read_bytes();need(0<len(raw)<=maximum and path.stat().st_size==len(raw),'Input changed while reading');return raw

def git(repo,*args):return subprocess.check_output(['git','-C',str(repo),*args],timeout=30)
def canonical(repo,ref,name):return git(repo,'cat-file','blob',f'{ref}:{name}')
def matching_bytes(path,actual,raw):
    if actual==raw:return True
    if path.suffix.lower() not in TEXT_EXT or b'\r' in raw:return False
    try:raw.decode('utf-8')
    except UnicodeDecodeError:return False
    return actual==raw.replace(b'\n',b'\r\n')

def committed(repo,head,name):
    repo=clean_path(repo);target=repo/name
    need(target.is_relative_to(repo),'Committed controller path escaped repo')
    for parent in target.parent.parents:
        if parent==repo:break
        need(parent.is_relative_to(repo),'Committed controller parent escaped repo')
        clean_path(parent);need(parent.is_dir(),'Non-directory committed parent')
    clean_path(target.parent);need(target.parent.is_dir(),'Non-directory committed parent')
    clean_path(target);need(target.is_file() and target.resolve(strict=True).is_relative_to(repo.resolve(strict=True)),'Invalid committed file path')
    raw=canonical(repo,head,name)
    need(0<len(raw)<=262144 and matching_bytes(target,disk(target,524288),raw),'Tracked controller input differs: '+name)
    return raw

# Exact independently authenticated Stage1 receipt. Inactive owner scope.
STAGE1_CONTROLLER='a492a9b0b602adc3831478c4f00b920eec9fa4e2'
STAGE1_TREE='a332640616d46b4a27a11bdb30e52dacefd813d2'
MARKER_PATH='packaging/rc5-protected-native-test-review.json'
STAGE1_MARKER_PATH='packaging/rc5-protected-build-review.json'
STAGE1_MARKER_SHA='d9590dc4ce26d8c194b932f7799f1ab69f8693d69eceba81b1f95cd5cd1f46fa'
EXPECTED_RECEIPT=json.loads(r'''{
  "source_sha": "6699a99e25f2aacb98e293d3efe3298ba28c7ed4",
  "source_tree": "72fe591ac4178f3b4308270cb3d1be96ab87e1d1",
  "version": "1.0.0-rc.5",
  "build_revision": "6699a99e25f2",
  "controller_sha": "a492a9b0b602adc3831478c4f00b920eec9fa4e2",
  "build_run": 52293595222,
  "build_attempt": 1,
  "cloud_desktop_oauth_configured": true,
  "vexora_sha256": "4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c",
  "controller_tree": "a332640616d46b4a27a11bdb30e52dacefd813d2",
  "source_check": {
    "archive_bytes": 1032,
    "archive_sha256": "431276af5071fcdf0c0acd45f89210dda6c5c9c3c1d78c122375522964e063ec",
    "artifact_id": 18002824719,
    "attempt": 1,
    "controller_sha": "946456f222b4528b1b501381144bd083bf947ada",
    "controller_tree": "f175f012a0ab574f0cb949799774daa21b08d151",
    "job": 161352900354,
    "report_sha256": "de7f92739bad462148f8a62cb4985a2a708b999a2f72418a6ea547b1f391a60d",
    "run": 52179375762,
    "workflow": 470827544
  },
  "vexora_source_run": 51820613020,
  "vexora_size": 52503275,
  "source_sidecar_proof_sha256": "b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692",
  "files": {
    "Nexora.exe": "1a7e6d0bab97a5d1e93ef72965255e4daa420a2e8fe78f7abd8ce09373f664f7",
    "update.exe": "cfa42c479f7204214ca0d52ca485b1183c26b181bb1a381f5399ceec88d61bb4",
    "update-recovery.exe": "cfa42c479f7204214ca0d52ca485b1183c26b181bb1a381f5399ceec88d61bb4",
    "Nexora-Setup.exe": "89a01fa0925a798601aedff276af0a06086ac00589dd7b12090aeefc32aacd9b",
    "NEXORA-Portable-1.0.0-rc.5.zip": "2b3bfe8bee1f6ce5e3723017acad617462b557a75072e3f8d42ca73a87072955"
  },
  "file_sizes": {
    "Nexora.exe": 80775168,
    "update.exe": 15457280,
    "update-recovery.exe": 15457280,
    "Nexora-Setup.exe": 134352692,
    "NEXORA-Portable-1.0.0-rc.5.zip": 79751357
  },
  "signed": false,
  "published": false,
  "real_google_authorized_packaged_lifecycle": false,
  "physical_game_validation": false,
  "production_deployed": false,
  "native_qa": false
}''')
EXPECTED_BUILD=json.loads(r'''{
  "artifact": {
    "id": 18052481785,
    "sha256": "9a5847d8e5ba1abb3d146c7f25e150820c80a10a84575e6bc4a2d838880c1efe",
    "size_bytes": 293221336
  },
  "attempt": 1,
  "attestation_sha256": "232fad7a3f9060a3702b3413f9a3aa330e0416403846c07e395621e132f88dab",
  "controller_sha": "a492a9b0b602adc3831478c4f00b920eec9fa4e2",
  "controller_tree": "a332640616d46b4a27a11bdb30e52dacefd813d2",
  "file_sizes": {
    "NEXORA-Portable-1.0.0-rc.5.zip": 79751357,
    "Nexora-Setup.exe": 134352692,
    "Nexora.exe": 80775168,
    "update-recovery.exe": 15457280,
    "update.exe": 15457280
  },
  "files": {
    "NEXORA-Portable-1.0.0-rc.5.zip": "2b3bfe8bee1f6ce5e3723017acad617462b557a75072e3f8d42ca73a87072955",
    "Nexora-Setup.exe": "89a01fa0925a798601aedff276af0a06086ac00589dd7b12090aeefc32aacd9b",
    "Nexora.exe": "1a7e6d0bab97a5d1e93ef72965255e4daa420a2e8fe78f7abd8ce09373f664f7",
    "update-recovery.exe": "cfa42c479f7204214ca0d52ca485b1183c26b181bb1a381f5399ceec88d61bb4",
    "update.exe": "cfa42c479f7204214ca0d52ca485b1183c26b181bb1a381f5399ceec88d61bb4"
  },
  "job": 161722890999,
  "run": 52293595222,
  "setup_size": 134352692,
  "sidecar_proof_sha256": "b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692",
  "source_check": {
    "archive_bytes": 1032,
    "archive_sha256": "431276af5071fcdf0c0acd45f89210dda6c5c9c3c1d78c122375522964e063ec",
    "artifact_id": 18002824719,
    "attempt": 1,
    "controller_sha": "946456f222b4528b1b501381144bd083bf947ada",
    "controller_tree": "f175f012a0ab574f0cb949799774daa21b08d151",
    "job": 161352900354,
    "report_sha256": "de7f92739bad462148f8a62cb4985a2a708b999a2f72418a6ea547b1f391a60d",
    "run": 52179375762,
    "workflow": 470827544
  },
  "source_check_proof_sha256": "de7f92739bad462148f8a62cb4985a2a708b999a2f72418a6ea547b1f391a60d",
  "source_check_proof_size": 2754,
  "workflow": 471516738
}''')
EXPECTED_MARKER=json.loads(r'''{
  "approved_build": {
    "artifact": {
      "id": 18052481785,
      "sha256": "9a5847d8e5ba1abb3d146c7f25e150820c80a10a84575e6bc4a2d838880c1efe",
      "size_bytes": 293221336
    },
    "attempt": 1,
    "attestation_sha256": "232fad7a3f9060a3702b3413f9a3aa330e0416403846c07e395621e132f88dab",
    "controller_sha": "a492a9b0b602adc3831478c4f00b920eec9fa4e2",
    "controller_tree": "a332640616d46b4a27a11bdb30e52dacefd813d2",
    "file_sizes": {
      "NEXORA-Portable-1.0.0-rc.5.zip": 79751357,
      "Nexora-Setup.exe": 134352692,
      "Nexora.exe": 80775168,
      "update-recovery.exe": 15457280,
      "update.exe": 15457280
    },
    "files": {
      "NEXORA-Portable-1.0.0-rc.5.zip": "2b3bfe8bee1f6ce5e3723017acad617462b557a75072e3f8d42ca73a87072955",
      "Nexora-Setup.exe": "89a01fa0925a798601aedff276af0a06086ac00589dd7b12090aeefc32aacd9b",
      "Nexora.exe": "1a7e6d0bab97a5d1e93ef72965255e4daa420a2e8fe78f7abd8ce09373f664f7",
      "update-recovery.exe": "cfa42c479f7204214ca0d52ca485b1183c26b181bb1a381f5399ceec88d61bb4",
      "update.exe": "cfa42c479f7204214ca0d52ca485b1183c26b181bb1a381f5399ceec88d61bb4"
    },
    "job": 161722890999,
    "run": 52293595222,
    "setup_size": 134352692,
    "sidecar_proof_sha256": "b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692",
    "source_check": {
      "archive_bytes": 1032,
      "archive_sha256": "431276af5071fcdf0c0acd45f89210dda6c5c9c3c1d78c122375522964e063ec",
      "artifact_id": 18002824719,
      "attempt": 1,
      "controller_sha": "946456f222b4528b1b501381144bd083bf947ada",
      "controller_tree": "f175f012a0ab574f0cb949799774daa21b08d151",
      "job": 161352900354,
      "report_sha256": "de7f92739bad462148f8a62cb4985a2a708b999a2f72418a6ea547b1f391a60d",
      "run": 52179375762,
      "workflow": 470827544
    },
    "source_check_proof_sha256": "de7f92739bad462148f8a62cb4985a2a708b999a2f72418a6ea547b1f391a60d",
    "source_check_proof_size": 2754,
    "workflow": 471516738
  },
  "candidate_parent": "47fa0a85dbcc084f2f77162e9a85317a3235899a",
  "candidate_source": "6699a99e25f2aacb98e293d3efe3298ba28c7ed4",
  "candidate_tree": "72fe591ac4178f3b4308270cb3d1be96ab87e1d1",
  "controller_parent": "a492a9b0b602adc3831478c4f00b920eec9fa4e2",
  "controller_parent_tree": "a332640616d46b4a27a11bdb30e52dacefd813d2",
  "environment": "rc2-oauth-build",
  "environment_id": "32141185824",
  "oauth_build_approved": false,
  "production_release_authorized": false,
  "publish_approved": false,
  "purpose": "RC5_PROTECTED_EXACT_NATIVE_TEST_ONLY",
  "rehearsal_approved": false,
  "reset_harness": {
    "checks": [
      "unconfirmedAndCancelledPreserved",
      "priorProcessExitedCleanly",
      "automaticDistinctReplacement",
      "freshOnboardingRendered",
      "onlyExplicitSyntheticLocalDataPurged",
      "replacementExitedCleanly",
      "noFixtureProcessLeak"
    ],
    "mjs_sha256": "b2e56505add9b795425eaa2534d4aefda880276422365e953ad3980da18baba4",
    "mjs_size": 3263,
    "python_sha256": "ff66ff87dfc2b2d23603e14e4ad2b6c2214b7e926e48e4c5b44fe8d2cc000c52",
    "python_size": 13923
  },
  "schema": 1,
  "sign_approved": false,
  "signed_prior": {
    "artifact": {
      "id": 17956550578,
      "sha256": "dfa0ff700c18cf00426beba5766b5441d7ee4a928496cf0ca5291fc525cc6f2d",
      "size_bytes": 213272405
    },
    "assets": {
      "Nexora-Setup.exe": {
        "bytes": 134226599,
        "id": 950880740,
        "sha256": "bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e"
      },
      "Nexora.exe": {
        "bytes": 80678912,
        "id": 950879556,
        "sha256": "a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8"
      },
      "SHA256SUMS.sig": {
        "bytes": 89,
        "id": 950881345,
        "sha256": "cc14a4877e66e3e739c6039d0a2397332f2e9e21c49ae6efb3658d93ee446fad"
      },
      "SHA256SUMS.txt": {
        "bytes": 496,
        "id": 950881306,
        "sha256": "a30403cd23db033fd64debbca97374b2384989b35f3e00e13f8b7cddb5498bc9"
      },
      "update-manifest.json": {
        "bytes": 605,
        "id": 950881224,
        "sha256": "68aad84780f3aaaf06b4b98d5bd23b7ab31f390c5a9e352c2c452f6dc7a8c3a7"
      },
      "update-manifest.sig": {
        "bytes": 89,
        "id": 950881254,
        "sha256": "d89148ed70928fa378cc2d744a053c52c32a7727bee6ba82bf2b4eba3f14f88e"
      },
      "update-recovery.exe": {
        "bytes": 15457792,
        "id": 950880625,
        "sha256": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56"
      },
      "update.exe": {
        "bytes": 15457792,
        "id": 950880525,
        "sha256": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56"
      }
    },
    "attempt": 1,
    "controller_sha": "47c91e51466265b7f25a0212d7de53180333f6c8",
    "controller_tree": "d96591fde4eb1d898bcb4aa879a5dbc14d549b4e",
    "job": 160930960055,
    "release_id": 499279025,
    "run": 52047638335,
    "signed_proof_sha256": "1fcd3fcae03afc30e8a084b2f5cc69a641df88012cf10cdd3c5db3130f5ab22c",
    "source": "47fa0a85dbcc084f2f77162e9a85317a3235899a",
    "tag": "v1.0.0-rc.4",
    "tree": "5e1b278842cf6cd5ec3161647c888adf52afefbe",
    "version": "1.0.0-rc.4",
    "workflow": 469837472
  },
  "stage1_marker_sha256": "d9590dc4ce26d8c194b932f7799f1ab69f8693d69eceba81b1f95cd5cd1f46fa",
  "unsigned_test_approved": false
}''')
EXPECTED_STAGE1_MARKER=json.loads(r'''{
  "candidate_parent": "47fa0a85dbcc084f2f77162e9a85317a3235899a",
  "candidate_source": "6699a99e25f2aacb98e293d3efe3298ba28c7ed4",
  "candidate_tree": "72fe591ac4178f3b4308270cb3d1be96ab87e1d1",
  "controller_parent": "946456f222b4528b1b501381144bd083bf947ada",
  "controller_parent_tree": "f175f012a0ab574f0cb949799774daa21b08d151",
  "environment": "rc2-oauth-build",
  "environment_id": "32141185824",
  "native_test_approved": false,
  "oauth_build_approved": true,
  "production_release_authorized": false,
  "publish_approved": false,
  "purpose": "RC5_PROTECTED_UNSIGNED_OAUTH_BUILD_ONLY",
  "rehearsal_approved": false,
  "schema": 1,
  "sidecar": {
    "run": 51820613020,
    "sha256": "4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c",
    "size": 52503275,
    "source_proof_sha256": "b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692",
    "source_qa": "595f272bbced8b30e4cf7046819112831e5b2815"
  },
  "sign_approved": false,
  "source_check": {
    "archive_bytes": 1032,
    "archive_sha256": "431276af5071fcdf0c0acd45f89210dda6c5c9c3c1d78c122375522964e063ec",
    "artifact_id": 18002824719,
    "attempt": 1,
    "controller_sha": "946456f222b4528b1b501381144bd083bf947ada",
    "controller_tree": "f175f012a0ab574f0cb949799774daa21b08d151",
    "job": 161352900354,
    "report_sha256": "de7f92739bad462148f8a62cb4985a2a708b999a2f72418a6ea547b1f391a60d",
    "run": 52179375762,
    "workflow": 470827544
  },
  "version": "1.0.0-rc.5"
}''')
EXPECTED_CHECK_REPORT=json.loads(r'''{
  "schema": 1,
  "scope": "ordinary-windows-source-check-only",
  "controller_sha": "946456f222b4528b1b501381144bd083bf947ada",
  "run_id": 52179375762,
  "run_attempt": 1,
  "source_commit": "6699a99e25f2aacb98e293d3efe3298ba28c7ed4",
  "source_tree": "72fe591ac4178f3b4308270cb3d1be96ab87e1d1",
  "version": "1.0.0-rc.5",
  "compiled_windows_debug": true,
  "frontend_check_and_build": true,
  "frontend_tests_passed": [
    "cloud-session.test.mjs",
    "friendly-actions.test.mjs",
    "identity-cosmetics.test.mjs",
    "manual-sync.test.mjs",
    "service-monitor.test.mjs"
  ],
  "all_targets_passed": true,
  "tests_passed": [
    "desktop::google_drive::successful_initial_identity_does_not_depend_on_a_second_refresh",
    "desktop::google_drive::refresh_failures_do_not_confuse_outage_with_revoked_grant",
    "desktop::google_drive::google_callback_requires_the_same_state_and_expected_path",
    "desktop::google_drive::cancelled_google_attempt_does_not_start_oauth_or_cancel_next_attempt",
    "desktop::media::cloud_session_failures_do_not_claim_authentication",
    "desktop::media::unverified_session_preserves_local_data_and_staged_profile",
    "local_reset_restart::tests::restart_requires_regular_marker_at_expected_name",
    "local_reset_restart::tests::ordinary_and_tray_launches_never_wait",
    "local_reset_restart::tests::only_exact_valid_restart_arguments_are_accepted",
    "cloud_profile::session_authenticates_exact_google_owner_before_discovery"
  ],
  "binary_tests_passed": [
    "desktop::google_drive::successful_initial_identity_does_not_depend_on_a_second_refresh",
    "desktop::google_drive::refresh_failures_do_not_confuse_outage_with_revoked_grant",
    "desktop::google_drive::google_callback_requires_the_same_state_and_expected_path",
    "desktop::google_drive::cancelled_google_attempt_does_not_start_oauth_or_cancel_next_attempt",
    "desktop::media::cloud_session_failures_do_not_claim_authentication",
    "desktop::media::unverified_session_preserves_local_data_and_staged_profile",
    "local_reset_restart::tests::restart_requires_regular_marker_at_expected_name",
    "local_reset_restart::tests::ordinary_and_tray_launches_never_wait",
    "local_reset_restart::tests::only_exact_valid_restart_arguments_are_accepted"
  ],
  "library_tests_passed": [
    "cloud_profile::session_authenticates_exact_google_owner_before_discovery"
  ],
  "packaged_relaunch_verified": false,
  "real_google": false,
  "debug_exe_size": 35121152,
  "debug_exe_sha256": "34f509809a73bec64ad6158ae7fea8440dc33a22e0f7bdadc3a258a21ab9c099",
  "oauth_configured": false,
  "signing_performed": false,
  "distribution_package_created": false,
  "published": false
}''')
EXPECTED_SIDE_REPORT=json.loads(r'''{
  "artifact_source": "vehicle-source-build-embedded-qa",
  "nexora_source": "595f272bbced8b30e4cf7046819112831e5b2815",
  "nexora_base": "a8c71d73e2b5a1a5b8272685c7a5dab502e82c1e",
  "verified_build": true,
  "source_commit": "ef1ce3a6f2b80ae143b82ca0564634da61b2a807",
  "source_tree": "1d61be6198355a778ebc47c190ca5e6be2fb8ec7",
  "reviewed_base": "1815e1df34893a5a94ae45d4a1aa2738e7202fa7",
  "reviewed_base_tree": "01dfbc76889ba610f43999e2c3156781da18889f",
  "reviewed_product_tree": "12a784af05fcd1521501bac75ab44bf99deff2d9",
  "dependency_lock_sha256": "b61d2585fd56094b60176d8fac85fbff552847edd9591964071146d0c8f6805c",
  "prior_audited_dependency_lock_sha256": "da963f2489762bc1c2e6eec2459409ff974e9fdb94cc0c89e114a4617e40dba8",
  "installed_distributions": {
    "altgraph": "0.17.5",
    "annotated-doc": "0.0.7",
    "annotated-types": "0.8.0",
    "anyio": "4.16.0",
    "bottle": "0.13.5",
    "certifi": "2026.11.20",
    "cffi": "2.1.1",
    "click": "8.5.1",
    "clr-loader": "0.3.1",
    "fastapi": "0.168.4",
    "greenlet": "3.5.6",
    "h11": "0.16.0",
    "httpcore": "1.0.9",
    "httpx": "0.29.0",
    "idna": "3.22",
    "opentelemetry-api": "1.46.2",
    "packaging": "26.4",
    "pefile": "2024.8.26",
    "pillow": "13.0.0",
    "pip": "26.0.1",
    "playwright": "1.62.0",
    "proxy-tools": "0.1.0",
    "pycparser": "3.12",
    "pydantic": "2.14.4",
    "pydantic-core": "2.50.5",
    "pyee": "13.0.1",
    "pyinstaller": "6.22.3",
    "pyinstaller-hooks-contrib": "2026.11",
    "pystray": "0.19.5",
    "pythonnet": "3.2.1",
    "pywebview": "6.2.1",
    "pywin32-ctypes": "0.2.3",
    "setuptools": "84.2.1",
    "six": "1.17.0",
    "starlette": "1.11.2",
    "tesserocr": "2.13.0",
    "typing-extensions": "4.16.0",
    "typing-inspection": "0.4.5",
    "tzdata": "2026.6",
    "uvicorn": "0.58.0",
    "wheel": "0.46.3"
  },
  "toolchain": {
    "python": "3.12.10",
    "node": "24.24.0",
    "npm": "11.21.3",
    "pip": "26.0.1",
    "pyinstaller": "6.22.3",
    "runner": "windows-2025"
  },
  "size_bytes": 52503275,
  "sha256": "4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c",
  "python_isolation": "private CPython copy, no host site-packages",
  "runner_image": "win25-vs2026",
  "runner_image_version": "20261213.340.1",
  "standalone_artifact_uploaded": false,
  "release_published": false,
  "physical_game_validation": false,
  "bit_reproducible_claim": false,
  "checks": {
    "source_tree": true,
    "locked_dependencies": true,
    "native_windows": true,
    "browser": true,
    "packaged_ocr": true,
    "standalone_and_embedded_smoke": true,
    "amd64_pe": true,
    "vehicle_three_modes_frozen_worker": true,
    "vehicle_two_frame_privacy_no_persistence_or_alert": true
  }
}''')
EXPECTED_PRIOR=json.loads(r'''{
  "artifact": {
    "id": 17956550578,
    "sha256": "dfa0ff700c18cf00426beba5766b5441d7ee4a928496cf0ca5291fc525cc6f2d",
    "size_bytes": 213272405
  },
  "assets": {
    "Nexora-Setup.exe": {
      "bytes": 134226599,
      "id": 950880740,
      "sha256": "bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e"
    },
    "Nexora.exe": {
      "bytes": 80678912,
      "id": 950879556,
      "sha256": "a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8"
    },
    "SHA256SUMS.sig": {
      "bytes": 89,
      "id": 950881345,
      "sha256": "cc14a4877e66e3e739c6039d0a2397332f2e9e21c49ae6efb3658d93ee446fad"
    },
    "SHA256SUMS.txt": {
      "bytes": 496,
      "id": 950881306,
      "sha256": "a30403cd23db033fd64debbca97374b2384989b35f3e00e13f8b7cddb5498bc9"
    },
    "update-manifest.json": {
      "bytes": 605,
      "id": 950881224,
      "sha256": "68aad84780f3aaaf06b4b98d5bd23b7ab31f390c5a9e352c2c452f6dc7a8c3a7"
    },
    "update-manifest.sig": {
      "bytes": 89,
      "id": 950881254,
      "sha256": "d89148ed70928fa378cc2d744a053c52c32a7727bee6ba82bf2b4eba3f14f88e"
    },
    "update-recovery.exe": {
      "bytes": 15457792,
      "id": 950880625,
      "sha256": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56"
    },
    "update.exe": {
      "bytes": 15457792,
      "id": 950880525,
      "sha256": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56"
    }
  },
  "attempt": 1,
  "controller_sha": "47c91e51466265b7f25a0212d7de53180333f6c8",
  "controller_tree": "d96591fde4eb1d898bcb4aa879a5dbc14d549b4e",
  "job": 160930960055,
  "release_id": 499279025,
  "run": 52047638335,
  "signed_proof_sha256": "1fcd3fcae03afc30e8a084b2f5cc69a641df88012cf10cdd3c5db3130f5ab22c",
  "source": "47fa0a85dbcc084f2f77162e9a85317a3235899a",
  "tag": "v1.0.0-rc.4",
  "tree": "5e1b278842cf6cd5ec3161647c888adf52afefbe",
  "version": "1.0.0-rc.4",
  "workflow": 469837472
}''')
EXPECTED_PRIOR_SIGNED_PROOF=json.loads(r'''{
  "schema": 1,
  "version": "1.0.0-rc.4",
  "source_sha": "47fa0a85dbcc084f2f77162e9a85317a3235899a",
  "source_tree": "5e1b278842cf6cd5ec3161647c888adf52afefbe",
  "build_run": 52033211291,
  "test_run": 52043963969,
  "test_attempt": 1,
  "test_controller_sha": "62351307b4a55af0539fccf6c58d949dadda1b77",
  "test_controller_tree": "45a23b8d642dd07511731beccd1a5a16a512f3b0",
  "test_artifact_id": 17950505211,
  "test_artifact_sha256": "7a5c77bdd6d1311d26d3f1117174d54db969cfa84d6526d91593d31151666b51",
  "native_proof_sha256": "a17ce183ae11acebc15d61411bed9df417b7a60dacc93ecc3330f3ab7d50da50",
  "vexora_source_run": 51820613020,
  "source_check": {
    "archive_bytes": 794,
    "archive_sha256": "ef139316300209712e7a59c58c65f1d502b49786b6edc8187d73a7ee73cb7e66",
    "artifact_id": 17941669629,
    "attempt": 1,
    "controller_sha": "3704a89226b4dbc2c707f1929c85651f48cb62c5",
    "controller_tree": "4128caf526ae66e8d8a8ea145374bbcb96be56aa",
    "job": 160844703407,
    "report_sha256": "cf651ae2010b67794286662f03f4792d09938c23ba7bc024d905d1d1518c5741",
    "run": 52020873753,
    "workflow": 469678832
  },
  "source_sidecar_proof_sha256": "b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692",
  "unsigned_proof_sha256": "911cc3952f6d541401dbf866cb0ac9ffe5271526cb579c5e31b6e069e9c5e16d",
  "controller_sha": "47c91e51466265b7f25a0212d7de53180333f6c8",
  "sign_run": 52047638335,
  "sign_attempt": 1,
  "candidate": {
    "Nexora.exe": "a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8",
    "update.exe": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56",
    "update-recovery.exe": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56",
    "Nexora-Setup.exe": "bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e",
    "update-manifest.json": "68aad84780f3aaaf06b4b98d5bd23b7ab31f390c5a9e352c2c452f6dc7a8c3a7",
    "update-manifest.sig": "d89148ed70928fa378cc2d744a053c52c32a7727bee6ba82bf2b4eba3f14f88e",
    "SHA256SUMS.txt": "a30403cd23db033fd64debbca97374b2384989b35f3e00e13f8b7cddb5498bc9",
    "SHA256SUMS.sig": "cc14a4877e66e3e739c6039d0a2397332f2e9e21c49ae6efb3658d93ee446fad"
  },
  "published": false,
  "production_deployed": false,
  "real_google": false,
  "physical_game": false,
  "hardware_blur": false
}''')
PRIOR_SIGNED_PROOF_SIZE=2316
ORIGIN_ENTRIES=json.loads(r'''{
  "rc5-main-achievement-native-case.mjs": {
    "kind": "rc4-controller-derived",
    "template_path": "packaging/rc4-native-overlays/rc4-main-achievement-native-case.mjs",
    "template_blob": "072d13520b3520fd6c8b58701ae18365c311575c",
    "template_sha256": "76771008b008d0384b0b369c56fcdfb0e5599ae764dd8f52faa66b4ba6488019",
    "source_path": "packaging/rc3-achievement-native-case.mjs",
    "source_blob": "072d13520b3520fd6c8b58701ae18365c311575c",
    "source_sha256": "76771008b008d0384b0b369c56fcdfb0e5599ae764dd8f52faa66b4ba6488019"
  },
  "rc5-main-installer-smoke.py": {
    "kind": "rc4-controller-derived",
    "template_path": "packaging/rc4-native-overlays/rc4-main-installer-smoke.py",
    "template_blob": "a90266b1e2a0ffd02d0dcaa55b9f34e8b64fbfbd",
    "template_sha256": "ac8a51f69eef0d3aa55933f7ef5599f87f5d1f5b3958570e2fbdf23d992b25dc",
    "source_path": "packaging/rc3-run-installer-smoke.py",
    "source_blob": "fb11fe8221d201235004f845d7b57a2bf46f194a",
    "source_sha256": "ceea0d7fe7883e80b26bd98e2fe2d601798409e166ab4b442390262ac34bc1a6"
  },
  "rc5-main-native-user-cases.mjs": {
    "kind": "rc4-controller-derived",
    "template_path": "packaging/rc4-native-overlays/rc4-main-native-user-cases.mjs",
    "template_blob": "4c4c94ff975b80c9b91987189101284cceef3989",
    "template_sha256": "fc0b8ef0a72365f16c6d672fbd60568313817a621783be03fac0b0e5f1f8bfcf",
    "source_path": "packaging/stable_native_user_cases.mjs",
    "source_blob": "5e352111ce171c69ffa678543d763b19e08fc300",
    "source_sha256": "40c2362e4c6b761a941b42f5f9f61e96e3af7c6a218ad21735fdffe8e6161699"
  },
  "rc5-main-native-user-smoke.py": {
    "kind": "rc4-controller-derived",
    "template_path": "packaging/rc4-native-overlays/rc4-main-native-user-smoke.py",
    "template_blob": "ea3d43f58fc070e77d5f2cafaf24c7d6f14069c5",
    "template_sha256": "9871d80e8aed74e6229f134acf7677a07def0abd5dc486dbc82bfae729f5254b",
    "source_path": "packaging/stable_native_user_smoke.py",
    "source_blob": "db5b2bce81bcee1220bfeab686fc3637a40b0d8f",
    "source_sha256": "6144708b01a27f93bdf59f764622a1bdb01376725aabee140f4b901d6ef4830e"
  },
  "rc5-main-public-safe-qa.py": {
    "kind": "rc4-controller-derived",
    "template_path": "packaging/rc4-native-overlays/rc4-main-public-safe-qa.py",
    "template_blob": "610033a128a20dfdc7617a6a1ada85c157b0230d",
    "template_sha256": "e25cdae658d8144dee0dec0266518a3a71e9d26e6119ad915c48b0563e2ad96e",
    "source_path": "packaging/rc3-public-safe-qa.py",
    "source_blob": "94e333dc2abf18f750d7b925e64712af916d3dcb",
    "source_sha256": "4f9ab5ff8301905b479f07acdf96c621f50b8b884691c524476f7576a5f52f4c"
  },
  "reset_native_smoke.py": {
    "kind": "private-reviewed-reset-harness",
    "archive_sha256": "2475cc9b37dcf38c8ba07dd7c85ab56bfbbd193e876c1f983b916e4bc285fa14",
    "archive_bytes": 6833,
    "source_name": "reset_native_smoke.py",
    "source_size": 13923,
    "source_sha256": "ff66ff87dfc2b2d23603e14e4ad2b6c2214b7e926e48e4c5b44fe8d2cc000c52"
  },
  "reset_native_smoke.mjs": {
    "kind": "private-reviewed-reset-harness",
    "archive_sha256": "2475cc9b37dcf38c8ba07dd7c85ab56bfbbd193e876c1f983b916e4bc285fa14",
    "archive_bytes": 6833,
    "source_name": "reset_native_smoke.mjs",
    "source_size": 3263,
    "source_sha256": "b2e56505add9b795425eaa2534d4aefda880276422365e953ad3980da18baba4"
  }
}''')
PACKAGING_PINS_DIGEST='f704cdaba802bb00ec0a0c39c9bc9d6c532239e1457a64aa8ab773f6b7349d10'
EXPECTED_PATHS=(
 '.github/workflows/rc5-protected-native-test.yml',MARKER_PATH,'packaging/rc5_fetch_native_inputs.py',
 'packaging/rc5-native-source-gates.ps1','packaging/rc5-native-test-stage.ps1',
 'packaging/rc5-native-overlays/origin-pins.json',
 *('packaging/rc5-native-overlays/'+n for n in OVERLAYS),
)

def review_marker(marker,active=True):
    expected=dict(EXPECTED_MARKER,unsigned_test_approved=active)
    need(type(active) is bool and equal(marker,expected),'Exact stage-2-only marker or actual approved-build scope differs')
    return EXPECTED_BUILD.copy()

def receipt_fields(receipt):
    need(equal(receipt,EXPECTED_RECEIPT),'Exact actual protected stage-1 receipt fields differ')
    return EXPECTED_RECEIPT['files'].copy()

def source_check_fields(p):
    need(equal(p,EXPECTED_CHECK_REPORT),'Exact RC5 Windows source-check proof differs')

def side_fields(p):
    need(equal(p,EXPECTED_SIDE_REPORT),'Exact original independently pinned source-sidecar proof differs')

def setup_pe(data,expected_hash,expected_size):
    if len(data)!=expected_size or sha(data)!=expected_hash:return False
    try:
        pe=struct.unpack_from('<I',data,0x3c)[0]
        machine,sections=struct.unpack_from('<HH',data,pe+4)
        opt,chars=struct.unpack_from('<HH',data,pe+20)
        magic=struct.unpack_from('<H',data,pe+24)[0]
        return data[:2]==b'MZ' and pe>=0x40 and data[pe:pe+4]==b'PE\0\0' and (machine,sections,opt,chars,magic)==(0x14c,11,224,0x102,0x10b)
    except (ValueError,struct.error,IndexError):return False

def require_active():
    need(not INACTIVE,'INACTIVE RC5 binding: native QA not approved/active')

def hosted(token=False):
    require_active()
    expected={'GITHUB_REPOSITORY':'Sh1kami/NEXORA','GITHUB_REF':'refs/heads/main','GITHUB_ACTIONS':'true','RUNNER_ENVIRONMENT':'github-hosted','GITHUB_WORKFLOW_REF':'Sh1kami/NEXORA/.github/workflows/rc5-protected-native-test.yml@refs/heads/main','GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_RUN_ATTEMPT':'1','PYTHONDONTWRITEBYTECODE':'1','GITHUB_REPOSITORY_ID':'1493284579'}
    need(os.name=='nt' and __debug__ and sys.dont_write_bytecode and all(os.environ.get(k)==v for k,v in expected.items()),'Disposable exact trusted main test only; Python -B required')
    forbidden=('NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_UPDATE_SIGNING_KEY','GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','QA_ARTIFACT_TOKEN')
    need(not token and not any(os.environ.get(k) for k in forbidden),'Unexpected credential in native QA')
    key=base64.b64decode(os.environ.get('NEXORA_UPDATE_PUBLIC_KEY',''),validate=True)
    need(len(key)==32 and sha(key)==KEY,'Production verification public key differs')
    head=os.environ.get('GITHUB_SHA','')
    need(hx(head,40) and head not in (SOURCE,TEMPLATE_QA,STAGE1_CONTROLLER,TEMPLATE_COMMIT) and
         head==os.environ.get('RC5_APPROVED_CONTROLLER_SHA')==os.environ.get('GITHUB_WORKFLOW_SHA'),'Missing separate actual approved controller identity')
    return head

@dataclass(frozen=True)
class Binding:
    controller:Path; controller_sha:str; candidate:Path; package:Path; evidence:Path; build:dict; files:dict
    def identity(self):return {'sourceSha':SOURCE,'sourceTree':TREE,'controllerSha':self.controller_sha}

def inspect_package(binding):
    require_active()
    # Reuse the exact trusted existing helper via explicit committed path, not candidate imports.
    helper=binding.controller/'packaging/rc2_build_proof.py';raw=committed(binding.controller,binding.controller_sha,'packaging/rc2_build_proof.py')
    need(git_blob(raw)=='d9ccea3a7ce8b39b27a991a6bdee23ebd51c6b55' and sha(raw)=='d425b47be51eee11b96273132864c1697e8ceaffc1abf2cdcee6a0f62cf76f40','Trusted RC2 PE helper differs')
    mod=types.ModuleType('trusted_rc2_read_only_pe');mod.__file__=str(helper)
    exec(compile(raw,str(helper),'exec'),mod.__dict__)
    pkg=clean_path(binding.package);need({p.name for p in pkg.iterdir()}==set(NAMES),'Unexpected protected package contents')
    files={name:disk(pkg/name,250_000_000 if name in (SETUP,PORTABLE) else 120_000_000) for name in NAMES}
    need(all(sha(data)==binding.files[name] and len(data)==binding.build['file_sizes'][name] for name,data in files.items()),'Protected package bytes or sizes differ from approved receipt')
    need(all(mod.is_pe(files[name]) for name in EXES) and files['update.exe']==files['update-recovery.exe'],'Unexpected app/updater PE or recovery bytes')
    need(setup_pe(files[SETUP],binding.files[SETUP],binding.build['setup_size']),'Exact approved setup PE/hash/size differs')
    mod.extract_sidecar(files['Nexora.exe'],SIDE_SHA,SIDE_SIZE)
    with zipfile.ZipFile(io.BytesIO(files[PORTABLE])) as z:
        entries=z.infolist();need(len(entries)==3 and {i.filename for i in entries}==set(EXES),'Unexpected/duplicate portable members')
        for i in entries:
            need(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.flag_bits&1 and i.file_size==len(files[i.filename]) and i.file_size<=120_000_000,'Unsafe portable member')
            need(z.read(i)==files[i.filename],'Portable executable differs')
    return {name:{'size':len(data),'sha256':sha(data)} for name,data in files.items()}

def validate_prior_input():
    """Recheck exact raw separately fetched prior and any extracted signed members.
    Credential-free; no executable launches. The upstream fetch lane also
    verifies both detached signatures with the pinned historical public key.
    """
    require_active()
    temp=clean_path(Path(os.environ['RUNNER_TEMP']));stage=clean_path(Path(os.environ['PRIOR_STAGE']))
    need(temp.is_absolute() and temp.resolve(strict=True)==temp and
         stage.is_dir() and stage.resolve(strict=True)==temp/'nexora-rc5-exact-prior',
         'Unexpected disposable signed prior stage')
    archive=clean_path(stage/'prior.zip');pin=EXPECTED_PRIOR['artifact']
    need(archive.is_file() and archive.stat().st_size==pin['size_bytes'] and file_sha(archive)==pin['sha256'],'Exact raw signed RC4 prior differs')
    with zipfile.ZipFile(archive) as z:
        expected={'signed/'+n for n in EXPECTED_PRIOR['assets']}|{'signed-proof.json'}
        infos=z.infolist()
        need(len(infos)==len(expected) and {i.filename for i in infos}==expected,'Unexpected signed prior inventory')
        for i in infos:
            size=PRIOR_SIGNED_PROOF_SIZE if i.filename=='signed-proof.json' else EXPECTED_PRIOR['assets'][i.filename[7:]]['bytes']
            need(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.flag_bits&1 and i.file_size==size,'Unsafe signed prior member')
        proof=z.read('signed-proof.json')
        need(len(proof)==PRIOR_SIGNED_PROOF_SIZE and sha(proof)==EXPECTED_PRIOR['signed_proof_sha256'] and equal(load_json(proof),EXPECTED_PRIOR_SIGNED_PROOF),'Exact prior signer receipt differs')
    # Extraction is performed by the independently reviewed public-safe helper.
    # If it has happened, no partial/extra/symlink or wrong-byte signed files
    # can pass any subsequent guard before a paired prior process or final freeze.
    signed=stage/'signed'
    if signed.exists() or signed.is_symlink():
        clean_path(signed);need(signed.is_dir() and {p.name for p in signed.iterdir()}==set(EXPECTED_PRIOR['assets']),'Unexpected extracted signed prior inventory')
        for n,q in EXPECTED_PRIOR['assets'].items():
            path=clean_path(signed/n)
            need(path.is_file() and path.stat().st_size==q['bytes'] and file_sha(path)==q['sha256'],'Extracted exact signed RC4 prior differs')
    return stage

def guard(candidate,token=False,materialized=True,inspect=False):
    head=hosted(token);candidate=clean_path(candidate.absolute()).resolve(strict=True);controller=clean_path(candidate.parent).resolve(strict=True)
    need(candidate==controller/'candidate-src','Unexpected disposable candidate path')
    need(git(controller,'rev-parse','HEAD').decode().strip()==head,'Controller HEAD differs from actual GITHUB_SHA')
    need(git(candidate,'rev-parse','HEAD').decode().strip()==SOURCE and git(candidate,'rev-parse','HEAD^{tree}').decode().strip()==TREE,'Candidate source/tree differs')
    for repo in (controller,candidate):
        need(not git(repo,'diff','--name-only','HEAD'),'Tracked working tree differs')
    untracked=git(controller,'status','--porcelain','--untracked-files=normal').decode('utf-8').splitlines()
    need(set(untracked).issubset({'?? candidate-src/','?? build-transfer/','?? frozen-transfer/'}),'Unexpected controller untracked path')
    need(git(controller,'rev-list','--parents','-n','1','HEAD').decode().split()==[head,STAGE1_CONTROLLER]
         and git(controller,'rev-parse',STAGE1_CONTROLLER+'^{tree}').decode().strip()==STAGE1_TREE
         and git(controller,'rev-list','--parents','-n','1',STAGE1_CONTROLLER).decode().split()==[STAGE1_CONTROLLER,EXPECTED_STAGE1_MARKER['controller_parent']]
         and git(controller,'rev-parse',EXPECTED_STAGE1_MARKER['controller_parent']+'^{tree}').decode().strip()==EXPECTED_STAGE1_MARKER['controller_parent_tree']
         and git(controller,'rev-parse',EXPECTED_PRIOR['controller_sha']+'^{tree}').decode().strip()==EXPECTED_PRIOR['controller_tree'],
         'Controller must directly extend exact successful Stage1; signed prior ancestry differs')
    need(git(candidate,'rev-list','--parents','-n','1','HEAD').decode().split()==[SOURCE,CANDIDATE_PARENT],'Candidate exact parent differs')
    need(sorted(git(controller,'diff','--name-status',STAGE1_CONTROLLER,head).decode().splitlines())==sorted('A\t'+x for x in EXPECTED_PATHS),'Only exact reviewed stage-2 additions permitted')
    approved_marker=committed(controller,head,MARKER_PATH);old_marker=committed(controller,head,STAGE1_MARKER_PATH)
    need(sha(approved_marker)==os.environ.get('RC5_APPROVED_MARKER_SHA256') and
         sha(old_marker)==STAGE1_MARKER_SHA and equal(load_json(old_marker),EXPECTED_STAGE1_MARKER),
         'Owner-reviewed stage 2 marker or prior stage 1 marker differs')
    b=review_marker(load_json(approved_marker))
    transfer=clean_path(controller/'build-transfer');need(transfer.is_dir() and {p.name for p in transfer.iterdir()}=={'build-attestation.json','verified-source-sidecar.json','windows-source-check-proof.json','package'},'Unexpected protected transfer contents')
    rr=disk(transfer/'build-attestation.json',2014);sr=disk(transfer/'verified-source-sidecar.json',2843)
    need(len(rr)==2014 and len(sr)==2843 and sha(rr)==b['attestation_sha256'] and sha(sr)==b['sidecar_proof_sha256'],'Approved attestation/sidecar proof bytes differ')
    check=disk(transfer/'windows-source-check-proof.json',b['source_check_proof_size'])
    need(len(check)==b['source_check_proof_size'] and sha(check)==b['source_check_proof_sha256'],'Windows source check proof differs')
    files=receipt_fields(load_json(rr));side_fields(load_json(sr));source_check_fields(load_json(check))
    binding=Binding(controller,head,candidate,transfer/'package',controller/'frozen-transfer'/'evidence',b,files)
    validate_harness(binding,materialized)
    validate_prior_input()
    if inspect:inspect_package(binding)
    else:
        pkg=clean_path(binding.package);need(pkg.is_dir() and {p.name for p in pkg.iterdir()}==set(NAMES),'Unexpected protected package contents')
        for name in NAMES:
            p=clean_path(binding.package/name);need(p.is_file() and p.stat().st_size==b['file_sizes'][name] and file_sha(p)==files[name],'Protected package hash or size changed: '+name)
    return binding

def validate_origin_manifest(manifest):
    keys(manifest,{'schema','source','source_tree','template_commit','template_qa','candidate_packaging','origins'},'native origin manifest')
    need(integer(manifest['schema'],2,2) and manifest['source']==SOURCE and manifest['source_tree']==TREE and
         manifest['template_commit']==TEMPLATE_COMMIT and manifest['template_qa']==TEMPLATE_QA,'Native origin lineage differs')
    expected=manifest['candidate_packaging']
    need(type(expected) is dict and len(expected)==74,'Candidate packaging inventory differs')
    for path,pin in expected.items():
        need(type(path) is str and re.fullmatch(r'[A-Za-z0-9_./-]+',path) and not any(part in ('','.','..') for part in path.split('/')),'Invalid candidate packaging path')
        keys(pin,{'blob','sha256'},'candidate packaging pin')
        need(hx(pin['blob'],40) and hx(pin['sha256'],64),'Invalid candidate packaging digest')
    digest=sha(json.dumps(expected,sort_keys=True,ensure_ascii=True,allow_nan=False,separators=(',',':')).encode('utf-8'))
    need(digest==PACKAGING_PINS_DIGEST,'Exact authenticated 74-file candidate packaging inventory changed')
    origins=manifest['origins'];keys(origins,ORIGIN_ENTRIES,'complete native overlay origins')
    for name,origin in origins.items():
        pin=ORIGIN_ENTRIES[name]
        keys(origin,set(pin)|{'overlay_sha256'},'origin '+name)
        need(equal({k:origin[k] for k in pin},pin) and hx(origin['overlay_sha256'],64),'Exact origin or incomplete overlay hash differs: '+name)
        if pin['kind']=='private-reviewed-reset-harness':
            need(origin['overlay_sha256']==pin['source_sha256'],'Private reviewed reset overlay bytes must be unmodified')
    return expected,origins

def validate_harness(binding,materialized):
    root=clean_path(binding.controller/'packaging/rc5-native-overlays')
    manifest=load_json(committed(binding.controller,binding.controller_sha,'packaging/rc5-native-overlays/origin-pins.json'))
    candidate_pins,origins=validate_origin_manifest(manifest)
    need(root.is_dir() and {p.name for p in root.iterdir()}=={'origin-pins.json',*OVERLAYS},'Controller native overlay inventory differs')
    p=binding.candidate/'packaging';clean_path(p)
    expected=set(candidate_pins);seen=set();inspected=[]
    for d,dirs,files in os.walk(p,followlinks=False):
        for x in dirs:
            dp=clean_path(Path(d)/x);need(dp.relative_to(p).as_posix() in {str(Path(q).parent).replace('\\','/') for q in expected},'Unexpected packing directory/import shadow')
        for x in files:
            fp=clean_path(Path(d)/x);relative=fp.relative_to(p).as_posix();seen.add(relative)
            need(fp.is_file() and (relative in expected or (materialized and relative in OVERLAYS)),'Untracked harness/import shadow: '+relative)
    need(seen==expected|(set(OVERLAYS) if materialized else set()),'Missing tracked packaging or unexpected overlays')
    for name,pin in candidate_pins.items():
        path=p/name;raw=canonical(binding.candidate,SOURCE,'packaging/'+name)
        need(sha(raw)==pin['sha256'] and git_blob(raw)==pin['blob'] and git(binding.candidate,'rev-parse',SOURCE+':packaging/'+name).decode().strip()==pin['blob'],'Candidate harness pin differs')
        actual=path.read_bytes();need(matching_bytes(path,actual,raw),'Candidate file bytes differ: '+name)
        inspected.append((path,raw,actual))
    overlay=[]
    for name in OVERLAYS:
        raw=committed(binding.controller,binding.controller_sha,'packaging/rc5-native-overlays/'+name)
        if name in origins:
            origin=origins[name]
            need(sha(raw)==origin['overlay_sha256'],'Derived native overlay bytes differ')
            if origin['kind']=='rc4-controller-derived':
                # source_path/blob/hash are historical RC3 origins preserved from
                # the independently reviewed RC4 manifest, not an assertion of
                # an identical current candidate file. The actual RC4 controller
                # template bytes are verified here, plus current 74-file source
                # inventory above. Final transformed bytes are committed/reviewed.
                template=canonical(binding.controller,TEMPLATE_COMMIT,origin['template_path'])
                need(git_blob(template)==origin['template_blob'] and sha(template)==origin['template_sha256'],'Exact reviewed RC4 overlay template differs')
            else:
                need(len(raw)==origin['source_size'] and sha(raw)==origin['source_sha256'],'Exact separately reviewed reset harness bytes differ')
        out=p/name
        if materialized:need(out.read_bytes()==raw,'Materialized overlay differs: '+name)
        overlay.append((out,raw))
    return inspected,overlay

def evidence_path(b,name):
    need(name in EVIDENCE_NAMES,'Invalid native evidence filename');return b.evidence/name

# Independent parts of the public-safe native report contract. These are
# semantic gates, not evidence authentication; the exact protected build,
# controller identity, and actual runner must be independently verified.
PRIOR_APP='a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8'
PRIOR_SETUP='bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e'
PRIOR_UPDATE='3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56'
PRIOR_PROOF=json.loads(r'''{
  "run": 52047638335,
  "artifact": 17956550578,
  "archive_sha256": "dfa0ff700c18cf00426beba5766b5441d7ee4a928496cf0ca5291fc525cc6f2d",
  "signed_proof_sha256": "1fcd3fcae03afc30e8a084b2f5cc69a641df88012cf10cdd3c5db3130f5ab22c",
  "source": "47fa0a85dbcc084f2f77162e9a85317a3235899a",
  "sidecar_sha256": "4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c",
  "sidecar_size": 52503275,
  "source_binaries": {
    "Nexora.exe": "a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8",
    "update.exe": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56",
    "update-recovery.exe": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56",
    "Nexora-Setup.exe": "bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e",
    "update-manifest.json": "68aad84780f3aaaf06b4b98d5bd23b7ab31f390c5a9e352c2c452f6dc7a8c3a7",
    "update-manifest.sig": "d89148ed70928fa378cc2d744a053c52c32a7727bee6ba82bf2b4eba3f14f88e",
    "SHA256SUMS.txt": "a30403cd23db033fd64debbca97374b2384989b35f3e00e13f8b7cddb5498bc9",
    "SHA256SUMS.sig": "cc14a4877e66e3e739c6039d0a2397332f2e9e21c49ae6efb3658d93ee446fad"
  },
  "signer_proof_published": false,
  "published_release_id": 499279025,
  "published_release_tag": "v1.0.0-rc.4"
}''')
RESET_CHECKS=frozenset(EXPECTED_MARKER['reset_harness']['checks'])
INSTALL_GATES={'isolated_install_uninstall','corrupt_database_unmodified_on_startup','legacy_migration_and_backup','tray_game_start_exit','portable_upgrade','installed_upgrade'}
NATIVE_MEASUREMENTS={'single_window','tray_background','with_widgets','repeat_with_widgets'}
HOST_FIELDS={'desktopMode','explorerTrayPresent'}
INSTALL_SHARED={'widgetGeometryPair','installerVersionPair','priorOriginalSequence','priorOriginalExternalProbes','originalExternalProbes'}
GEOMETRY={'rect','size','dpi','monitor','workArea','monitorFlags','style','extendedStyle'}
MODES={
 'fresh':{'languageBeforeServer','startupReadable','recoveryView','localOnboarding','pendingStatic','financeForms','noDonationNavigation','mainWindowGeometry','mainWindowControls','desktopTransparencySettings','appearancePersisted','noGame','offline','nativeBlurVerifiedOrUnsupported','desktopComposition'},
 'upgrade':{'legacyProfile','legacyBalance','legacyStaticUnconfirmed','noGame','offline'},
 'offline':{'localOnboarding','pendingStatic','offlineSyncQueue','offlineMedia','goalStockRental','noGame','offline'},
 'farm-rules':{'localOnboarding','pendingStatic','perJobCalibration','manualCaptureRejected','hunterMethodsSeparate','offlineRules','exactArticleAndUncertainty','cloudAiRejected','noGame','offline'},
 'resources-admin':{'localOnboarding','pendingStatic','resourceUiCount','resourceReplayAndBounds','finishedReadOnly','noFinancialMutation','adminUnauthorized','noGame','offline'},
 'resources-reopen':{'resourceRestartPersistence','noFinancialMutation','noGame','offline'}}
DENIAL={'localProfileDenied','directLaunchDenied','noSidecarMaterialized','freshWebviewProfile','noSeparateNativeWindow','ledgerPreserved'}
ACHIEVEMENT={'actualLocalUnlock','separateTopmostNoActivateWindow','ownedForegroundUnchanged','nativeMouseActivateRejected','timeout','noDuplicateRecross','durableUnlock','sqliteIntegrity'}

def keys(value, expected, label):
    need(type(value) is dict and set(value)==set(expected),'Invalid '+label+' fields')
def equal(a,b):
    # JSON equality preserves exact primitive types (bool != int).
    return json.dumps(a,sort_keys=True,ensure_ascii=True,allow_nan=False,separators=(',',':')) == json.dumps(b,sort_keys=True,ensure_ascii=True,allow_nan=False,separators=(',',':'))
def integer(v,lo,hi):
    return type(v) is int and lo<=v<=hi
def number(v,lo,hi):
    return type(v) in (int,float) and math.isfinite(v) and lo<=v<=hi
def vector(v,n,fn):
    return type(v) is list and len(v)==n and all(fn(x) for x in v)
def all_true(v,expected,label):
    keys(v,expected,label)
    need(all(x is True for x in v.values()),'Failed '+label)
def rect(v):
    return vector(v,4,lambda x:integer(x,-100000,100000)) and v[0]<v[2] and v[1]<v[3]
def dimensions(g):
    need(rect(g['rect']) and vector(g['size'],2,lambda x:integer(x,1,100000)) and g['size']==[g['rect'][2]-g['rect'][0],g['rect'][3]-g['rect'][1]],'Invalid widget rect/size')
    need(rect(g['monitor']) and rect(g['workArea']) and integer(g['dpi'],1,960) and integer(g['monitorFlags'],0,0xffffffff) and integer(g['style'],0,0xffffffff) and not g['style']&0x40000 and integer(g['extendedStyle'],0,0xffffffff),'Invalid fixed widget monitor/DPI/styles')
def geometry(g,zoom=None):
    keys(g,GEOMETRY if zoom is None else GEOMETRY|{'elapsedMs'},'widget geometry')
    dimensions(g)
    if zoom is not None:
        expected=[round(340*zoom*g['dpi']/96),round(230*zoom*g['dpi']/96)]
        need(integer(g['elapsedMs'],0,120000) and all(abs(a-b)<=1 for a,b in zip(g['size'],expected)),'Fixed widget zoom differs')
def same_context(a,b,styles=True,origin=True):
    attrs=['dpi','monitor','workArea','monitorFlags']
    if styles:attrs+=['style','extendedStyle']
    return all(equal(a[k],b[k]) for k in attrs) and (not origin or a['rect'][:2]==b['rect'][:2])
def validate_external(p,original=False):
    expected={'before','requested','setWindowPosResult','flags','callElapsedMs','samples','after','outcome','elapsedMs','final','finalOutcome'}
    if original:expected.add('firstVisibleToCallMs')
    keys(p,expected,'external widget probe')
    before=p['before'];geometry(before)
    need(all(abs(a-b)<=1 for a,b in zip(before['size'],[round(340*before['dpi']/96),round(230*before['dpi']/96)])),'Prior fixed widget size differs')
    need(p['setWindowPosResult'] is True and integer(p['flags'],22,22) and integer(p['callElapsedMs'],0,120000) and vector(p['requested'],2,lambda x:integer(x,1,100000)) and p['requested']==[before['size'][0]+40,before['size'][1]+20],'External probe call differs')
    if original:need(integer(p['firstVisibleToCallMs'],0,120000),'Invalid original visibility time')
    samples=p['samples'];need(type(samples) is list and len(samples)==5,'Missing five external samples')
    elapsed=-1
    for sample,t in zip(samples,(0,100,400,1000,2000)):
        keys(sample,{'targetMs','elapsedMs','geometry'},'external sample')
        need(integer(sample['targetMs'],t,t) and integer(sample['elapsedMs'],max(0,t-2),2250) and sample['elapsedMs']>=elapsed,'External sample timing differs')
        if t in (400,2000):need(sample['elapsedMs']<=t+250,'External sample observation outside threshold')
        elapsed=sample['elapsedMs'];geometry(sample['geometry'])
        need(same_context(before,sample['geometry']),'External sample changed monitor/DPI/position/style')
    need(equal(p['after'],samples[2]['geometry']) and equal(p['final'],samples[4]['geometry']),'Probe results not linked to samples')
    for state,outcome in (('after','outcome'),('final','finalOutcome')):
        size=p[state]['size'];expected='retained' if size==before['size'] else 'enlarged' if size==p['requested'] else None
        need(expected is not None and p[outcome]==expected,'External probe outcome differs from dimensions')
    need(integer(p['elapsedMs'],max(0,samples[2]['elapsedMs']+p['callElapsedMs']-2),120000),'External aggregate timing differs')
def verify_pair(a,b):
    need(equal(a['before']['size'],b['before']['size']) and same_context(a['before'],b['before'],origin=False),'Same-host initial context differs')
    for state,outcome in (('after','outcome'),('final','finalOutcome')):
        need(a[outcome]==b[outcome] and equal(a[state]['size'],b[state]['size']) and equal(a[state]['style'],b[state]['style']) and equal(a[state]['extendedStyle'],b[state]['extendedStyle']),'Same-host outcome/styles differ')
def validate_fixture(v,context,phase):
    expected={'close_to_tray','cloud_disabled','game_hotkey','ui_fx_enabled','widgets','gameProcessKind','schema'}
    if context=='postGame':expected.add('game_widgets')
    if phase!='beforeProbe':expected.add('syntheticProbeAlive')
    keys(v,expected,'original fixture context')
    need(v['close_to_tray']=='0' and v['cloud_disabled']=='1' and v['game_hotkey']=='' and v['ui_fx_enabled']=='0' and integer(v['schema'],21,21),'Original synthetic fixture flags differ')
    need(v['gameProcessKind']==('synthetic-ping' if context=='postGame' else 'fixture-disabled'),'Original game context differs')
    if context=='postGame':need(v['game_widgets']=='1','Missing synthetic game widgets')
    if phase!='beforeProbe':need(v['syntheticProbeAlive'] is False,'Unexpected active synthetic process')
    widgets=v['widgets'];need(type(widgets) is list and len(widgets)==2,'Original fixture widget count differs')
    for i,w in enumerate(widgets):
        keys(w,{'enabled','pinned','passthrough','opacity','zoom','background','outline','blur','size','position'},'original fixture widget')
        need(all(w[k] is True for k in ('enabled','pinned','background','outline')) and w['passthrough'] is (i==0) and integer(w['opacity'],245,245) and number(w['zoom'],1,1) and w['blur'] is None,'Original fixture widget preference differs')
        expected_size=[340,180] if context=='postGame' and i==0 else [340,230]
        need(vector(w['size'],2,lambda x:number(x,1,10000)) and w['size']==expected_size,'Original fixture logical dimensions differ')
        need((w['position'] is None if context=='initial' else vector(w['position'],2,lambda x:number(x,-100000,100000))),'Original fixture position differs')
def native_measurements(v):
    for mode in NATIVE_MEASUREMENTS:
        item=v[mode];tray=mode=='tray_background'
        keys(item,{'working_set_mib','idle_cpu_total_percent'} if tray else {'working_set_mib','idle_cpu_total_percent','idle_cpu_one_core_percent','first_windows_ms','windows'},'native measurement '+mode)
        need(number(item['working_set_mib'],0,1e6) and number(item['idle_cpu_total_percent'],0,1e6),'Invalid native resource measurement')
        if not tray:
            windows=['NEXORA'] if mode=='single_window' else ['NEXORA','NEXORA · Баланс','NEXORA · Цели']
            need(type(item['windows']) is list and len(item['windows'])==len(windows) and set(item['windows'])==set(windows) and integer(item['first_windows_ms'],0,120000) and number(item['idle_cpu_one_core_percent'],0,1e6),'Native window/resource measurement differs')
def host_fields(r):
    need(r['desktopMode']=='hosted-interactive-default' and r['explorerTrayPresent'] is True,'Hosted interactive desktop proof missing')
def validate_reset_report(report,candidate):
    keys(report,{'candidateSha256','checks','passed'}|HOST_FIELDS,'reset/relaunch lifecycle')
    need(hx(candidate,64) and report['candidateSha256']==candidate and report['passed'] is True,'Reset lifecycle binary or success differs')
    host_fields(report)
    all_true(report['checks'],RESET_CHECKS,'reset/relaunch isolated packaged checks')

def validate_reports(b,reports,composition_valid):
    need(hx(b.controller_sha,40) and b.controller_sha not in (SOURCE,TEMPLATE_QA,STAGE1_CONTROLLER,TEMPLATE_COMMIT),'Separate controller identity required')
    keys(reports,{x for x in EVIDENCE_NAMES if x.endswith('.json')},'native report set')
    identity=b.identity();ident=set(identity)
    for name in ('installer-smoke.json','rc4-copy-probe.json','stable-user-native-report.json','native-navigation-alpha.json','achievement-native.json'):
        need(all(reports[name].get(k)==v for k,v in identity.items()),'Source/tree/controller mismatch in '+name)
    candidate=b.files['Nexora.exe'];setup=b.files[SETUP]
    need(hx(candidate,64) and hx(setup,64),'Protected report binary identity missing')
    inst=reports['installer-smoke.json'];diag=reports['installer-diagnostics.json']
    keys(inst,INSTALL_GATES|NATIVE_MEASUREMENTS|{'sqlite_schema'}|HOST_FIELDS|INSTALL_SHARED|ident,'installer smoke')
    keys(diag,HOST_FIELDS|INSTALL_SHARED,'installer diagnostics')
    need(all(inst[k]=='passed' for k in INSTALL_GATES) and integer(inst['sqlite_schema'],21,21),'Missing installer/migration gate')
    host_fields(inst);host_fields(diag);native_measurements(inst)
    need(all(equal(inst[k],diag[k]) for k in HOST_FIELDS|INSTALL_SHARED),'Installer smoke/diagnostics crosslink differs')
    pair=inst['widgetGeometryPair'];keys(pair,{'seedSha256','cases','pairedExternalOutcome','allPassed'},'widget pair')
    need(pair['allPassed'] is True and hx(pair['seedSha256'],64),'Missing paired seed/success proof')
    cases=pair['cases'];keys(cases,{'prior','candidate'},'paired cases')
    for label,binary in (('prior',PRIOR_APP),('candidate',candidate)):
        case=cases[label];keys(case,{'binarySha256','firstWindowsMs','externalProbe','widget-zoom-130','widget-zoom-100','supportedZoomPassed'},'paired '+label)
        need(case['binarySha256']==binary and case['supportedZoomPassed'] is True and integer(case['firstWindowsMs'],0,120000),'Paired binary/zoom proof differs')
        validate_external(case['externalProbe'])
        for zoomname,scale in (('widget-zoom-130',1.3),('widget-zoom-100',1.0)):
            z=case[zoomname];geometry(z,scale)
            need(same_context(case['externalProbe']['before'],z,styles=False),'Supported zoom changed context')
    verify_pair(cases['prior']['externalProbe'],cases['candidate']['externalProbe'])
    need(pair['pairedExternalOutcome']==cases['prior']['externalProbe']['outcome'],'Paired result summary differs')
    seq=inst['priorOriginalSequence'];keys(seq,NATIVE_MEASUREMENTS|{'schema','binarySha256'},'prior original sequence')
    need(integer(seq['schema'],21,21) and seq['binarySha256']==PRIOR_APP,'Exact signed prior sequence differs');native_measurements(seq)
    p,c=inst['priorOriginalExternalProbes'],inst['originalExternalProbes']
    need(type(p) is list and type(c) is list and len(p)==len(c)==2,'Original probe pair missing')
    for prior,cur,ctx,measurement in zip(p,c,('initial','postGame'),('with_widgets','repeat_with_widgets')):
        for item,measurements in ((prior,seq),(cur,inst)):
            keys(item,{'context','firstWindowsMs','beforeLaunch','beforeProbe','afterProbe','probe'},'original probe')
            need(item['context']==ctx and integer(item['firstWindowsMs'],0,120000) and item['firstWindowsMs']==measurements[measurement]['first_windows_ms'],'Original context/startup crosslink differs')
            for phase in ('beforeLaunch','beforeProbe','afterProbe'):validate_fixture(item[phase],ctx,phase)
            validate_external(item['probe'],original=True)
        for phase in ('beforeLaunch','beforeProbe','afterProbe'):need(equal(prior[phase],cur[phase]),'Original synthetic context differs')
        verify_pair(prior['probe'],cur['probe'])
    version_pair=inst['installerVersionPair'];pe=reports['installer-pe-version.json']
    keys(version_pair,{'prior','candidate'},'installed versions');keys(pe,{'prior','candidate'},'installer PE versions')
    for label,version,setup_hash,app_hash in (('prior',PRIOR_VERSION,PRIOR_SETUP,PRIOR_APP),('candidate',VERSION,setup,candidate)):
        original=version_pair[label];entry=pe[label]
        keys(original,{'displayVersion','registryViews','setupSha256','installedBinarySha256'},'installed '+label)
        keys(entry,{'semantic','raw_length','trailing_ascii_spaces','numeric_file','numeric_product','setup_sha256','installed_display_version','installed_binary_sha256','registry_views'},'PE '+label)
        need(entry['semantic']==entry['installed_display_version']==original['displayVersion']==version and entry['numeric_file']==entry['numeric_product']=='1.0.0.0','Actual semantic/numeric installed version differs')
        need(integer(entry['trailing_ascii_spaces'],0,64-len(version)) and integer(entry['raw_length'],len(version),64) and entry['raw_length']==len(version)+entry['trailing_ascii_spaces'],'PE ASCII padding length differs')
        need(entry['setup_sha256']==original['setupSha256']==setup_hash and entry['installed_binary_sha256']==original['installedBinarySha256']==app_hash,'Installer binary hash differs')
        registry=entry['registry_views'];need(type(registry) is list and 1<=len(registry)<=2 and all(type(x) is int and x in (0x100,0x200) for x in registry) and len(set(registry))==len(registry) and equal(registry,original['registryViews']),'Installer registry views differ')
    mig=reports['rc4-copy-probe.json'];keys(mig,ident|{'schema','prior','candidate','prior_version','candidate_version','updater_versions','actual_prior_probe','actual_unsigned_candidate_probe','source_db_and_media_untouched','signed_apply_verified'},'migration')
    expected_updaters={label:{x:version for x in ('update.exe','update-recovery.exe')} for label,version in (('prior',PRIOR_VERSION),('candidate',VERSION))}
    need(integer(mig['schema'],21,21) and mig['prior']==PRIOR_APP and mig['candidate']==candidate and mig['prior_version']==PRIOR_VERSION and mig['candidate_version']==VERSION and equal(mig['updater_versions'],expected_updaters),'Migration source/version identities differ')
    need(all(mig[x] is True for x in ('actual_prior_probe','actual_unsigned_candidate_probe','source_db_and_media_untouched')) and mig['signed_apply_verified'] is False,'Incomplete unsigned migration proof')
    native=reports['stable-user-native-report.json'];keys(native,ident|HOST_FIELDS|{'schema','binarySha256','checks','visualComposition','allPassed'},'stable native')
    host_fields(native);need(integer(native['schema'],1,1) and native['binarySha256']==candidate and native['allPassed'] is True,'Stable native source/success differs')
    keys(native['checks'],MODES,'stable modes')
    for mode,checks in MODES.items():
        proof=native['checks'][mode];keys(proof,{'scenario','cleanNativeExit','dbIntegrity','noCloudIdentity','freshWebviewProfile','legacyBackupVerified'},'stable mode '+mode)
        all_true(proof['scenario'],checks,'stable scenario '+mode)
        need(all(proof[k] is True for k in ('cleanNativeExit','dbIntegrity','noCloudIdentity','freshWebviewProfile')) and proof['legacyBackupVerified'] is (mode=='upgrade'),'Stable mode integrity/upgrade evidence differs')
    visual=reports['visual/metrics.json']
    need(equal(native['visualComposition'],visual) and composition_valid(visual) is True,'Visual composition report differs or fails pinned semantic gate')
    nav=reports['native-navigation-alpha.json'];keys(nav,ident|{'appVersion','buildRevision','windowAlpha','bottom','sidebar'},'navigation')
    need(nav['appVersion']==VERSION and nav['buildRevision']==SOURCE[:12] and number(nav['windowAlpha'],.65,.65),'Actual app revision/opacity differs')
    for label,selector in (('bottom','.bottom-nav'),('sidebar','.sidebar')):
        surf=nav[label];keys(surf,{'selector','alpha','dpr','opticalHost','backdropFilter'},'navigation '+label)
        need(surf['selector']==selector and vector(surf['alpha'],9,lambda x:integer(x,160,223)) and number(surf['dpr'],0.01,100) and surf['opticalHost'] is False and surf['backdropFilter']=='none','Native navigation alpha proof incomplete')
    denial=reports['vexora-denial.json'];keys(denial,HOST_FIELDS|{'bundled','standaloneHandoffRequested','checks'},'VEXORA denial')
    host_fields(denial);need(denial['bundled'] is True and denial['standaloneHandoffRequested'] is False,'VEXORA bundled/standalone scope differs')
    checks=denial['checks'];keys(checks,{'fresh-nexora-startup','entitlement-denied-local'},'VEXORA scopes')
    all_true(checks['fresh-nexora-startup'],{'normalWindowAndExit'},'VEXORA startup')
    all_true(checks['entitlement-denied-local'],DENIAL,'VEXORA local denial')
    achievement=reports['achievement-native.json'];keys(achievement,ident|HOST_FIELDS|{'binarySha256','physicalGame','hardwareBlur','checks'},'achievement')
    host_fields(achievement);need(achievement['binarySha256']==candidate and achievement['physicalGame'] is False and achievement['hardwareBlur'] is False,'Achievement binary/scope differs')
    all_true(achievement['checks'],ACHIEVEMENT,'achievement lifecycle')
    validate_reset_report(reports['reset-native.json'],candidate)
    need(equal(reports['exact-prior-proof.json'],PRIOR_PROOF),'Frozen exact signed RC4 prior proof differs')

def png_header(raw):
    # Do not claim independent pixel-metric recomputation. Verify PNG member
    # identity shape, first IHDR length/magic/CRC and bounded dimensions.
    if len(raw)<33 or raw[:8]!=b'\x89PNG\r\n\x1a\n' or raw[8:16]!=b'\x00\x00\x00\rIHDR':return False
    width,height=struct.unpack_from('>II',raw,16)
    return 1<=width<=8192 and 1<=height<=8192 and zlib.crc32(raw[12:29])==struct.unpack_from('>I',raw,29)[0]

def exact_visual_validator(b):
    name='packaging/native_main_visual.py';path=b.candidate/name;raw=canonical(b.candidate,SOURCE,name)
    need(git_blob(raw)=='291c60c2cdb13667aa25bb68133301cf3e1a18fe' and sha(raw)=='33f7bdd76dd27bae951fbc4fcf34c9d43b91fb74b448df50a3fe1696b3acf745' and matching_bytes(path,disk(path,1_000_000),raw),'Exact visual proof helper differs')
    namespace={'__name__':'nexora_pinned_native_main_visual','__file__':str(path)}
    exec(compile(raw,str(path),'exec'),namespace)
    return namespace['composition_proof_valid']


def bounded_tree(root,expected):
    seen=set();clean_path(root);need(root.is_dir(),'Missing bounded result directory')
    for d,dirs,files in os.walk(root,followlinks=False):
        for name in dirs:
            p=clean_path(Path(d)/name)
            need(any(x.startswith(p.relative_to(root).as_posix()+'/') for x in expected),'Unexpected result directory')
        for name in files:
            p=clean_path(Path(d)/name);need(p.is_file(),'Nonregular result file')
            seen.add(p.relative_to(root).as_posix())
    need(seen==set(expected),'Missing or unexpected bounded result paths')
    return {name:disk(root/name,8_000_000 if name.endswith('.png') else 1_000_000) for name in sorted(seen)}

def validate_evidence_inventory(raw):
    need(type(raw) is dict and set(raw)==EVIDENCE_NAMES and all(type(data) is bytes and 0<len(data)<=(8_000_000 if name.endswith('.png') else 1_000_000) for name,data in raw.items()),'Exact bounded native evidence inventory differs')

def native_proof(b,raw):
    require_active()
    validate_evidence_inventory(raw)
    reports={name:load_json(content) for name,content in raw.items() if name.endswith('.json')}
    validate_reports(b,reports,exact_visual_validator(b))
    need(all(png_header(content) for name,content in raw.items() if name.endswith('.png')),'Invalid bounded screenshot PNG header')
    data=inspect_package(b)
    return {**b.identity(),'version':VERSION,'source_check':EXPECTED_RECEIPT['source_check'],'hashes':data,'approved_build':b.build,'evidence_sha256':{name:sha(content) for name,content in raw.items()},'native_qa':True,'reset_native_qa':True,'signed':False,'published':False,'production_deployed':False,'real_google':False,'physical_game':False,'hardware_blur':False}

def finalize(b):
    require_active()
    raw=bounded_tree(b.evidence,EVIDENCE_NAMES)
    proof=native_proof(b,raw)
    with (b.evidence/'native-rc5-proof.json').open('x',encoding='utf-8',newline='\n') as out:json.dump(proof,out,indent=2);out.write('\n')

BROWSER=['achievement-notice-smoke','main-window-status-smoke','navigation-glass-smoke','assistant-layout-smoke','manual-sync-ui-smoke','identity-cosmetics-smoke','owner-admin-smoke','vexora-entitlement-smoke','about-site-smoke','static-identity-smoke','farm-jobs-smoke','friendly-workspace-smoke']
EXTRA={'source-gates.json','native-lease-test.log','build-attestation.json','verified-source-sidecar.json','windows-source-check-proof.json'}
NATIVE_WITH_PROOF=EVIDENCE_NAMES|{'native-rc5-proof.json'}

def source_gates(b):
    folder=Path(os.environ['RUNNER_TEMP'])/'rc5-native-source-gates'
    raw=bounded_tree(folder,{'source-gates.json','native-lease-test.log'})
    expected={'schema':1,**b.identity(),'ui_and_rust':True,'apps_script_and_worker':True,'release_control_contracts':True,'browser_regressions':BROWSER,'native_test_only_accepted_lease_and_revocation':True,'real_google':False,'production_deployed':False}
    need(equal(load_json(raw['source-gates.json']),expected),'Actual source gate receipt differs')
    log=raw['native-lease-test.log'].decode('utf-8-sig')
    need(re.search(r'(?m)^running 1 test\s*$',log) is not None and '1 passed; 0 failed' in log,'Actual synthetic native lease log differs')
    return raw

def frozen_evidence(b,verify=False):
    require_active()
    expected=NATIVE_WITH_PROOF|EXTRA if verify else NATIVE_WITH_PROOF
    raw=bounded_tree(b.evidence,expected)
    native=load_json(raw['native-rc5-proof.json'])
    need(equal(native,native_proof(b,{name:raw[name] for name in EVIDENCE_NAMES})),'Native proof changed after semantic validation')
    extra=source_gates(b)
    for n,expected_hash in (('build-attestation.json',b.build['attestation_sha256']),('verified-source-sidecar.json',b.build['sidecar_proof_sha256']),('windows-source-check-proof.json',b.build['source_check_proof_sha256'])):
        data=disk(b.package.parent/n,1_000_000);need(sha(data)==expected_hash,'Build receipt/side proof changed before freeze')
        ({'build-attestation.json':receipt_fields,'verified-source-sidecar.json':side_fields,'windows-source-check-proof.json':source_check_fields}[n])(load_json(data))
        extra[n]=data
    if verify:
        need(all(raw[n]==data for n,data in extra.items()),'Copied source evidence differs')
    else:
        for n,data in extra.items():
            with (b.evidence/n).open('xb') as f:f.write(data)
        raw.update(extra)
    return raw,native

def unsigned_summary(b,raw,native):
    require_active()
    runid=os.environ.get('GITHUB_RUN_ID','')
    need(re.fullmatch(r'[1-9][0-9]{0,15}',runid) is not None,'Missing actual native test run ID')
    tree=git(b.controller,'rev-parse','HEAD^{tree}').decode().strip()
    need(hx(tree,40),'Missing actual native test controller tree')
    return {'schema':1,'version':VERSION,'source_sha':SOURCE,'source_tree':TREE,
        'controller_sha':b.controller_sha,'controller_tree':tree,'test_run':int(runid),'test_attempt':1,
        'source_check':EXPECTED_RECEIPT['source_check'],'approved_build':b.build,'build_run':b.build['run'],
        'build_attestation_sha256':b.build['attestation_sha256'],'source_sidecar_proof_sha256':SIDE_PROOF,
        'vexora_source_run':51820613020,'vexora_sha256':SIDE_SHA,
        'candidate':native['hashes'],'native_proof_sha256':sha(raw['native-rc5-proof.json']),
        'evidence_sha256':{name:sha(data) for name,data in sorted(raw.items())},
        'ui_and_rust':True,'apps_script_and_worker':True,'browser_regressions':True,
        'native_test_only_accepted_lease_and_revocation':True,'native_qa':True,'reset_native_qa':True,
        'cloud_desktop_oauth_configured':True,'real_google_authorized_packaged_lifecycle':False,
        'signed':False,'published':False,'production_deployed':False,'physical_game':False,'hardware_blur':False}

def freeze(b):
    require_active()
    root=clean_path(b.evidence.parent);need({x.name for x in root.iterdir()}=={'evidence'},'Unexpected freeze output root')
    raw,native=frozen_evidence(b);output=root/'unsigned';output.mkdir(exist_ok=False)
    for name in NAMES:
        data=disk(b.package/name,250_000_000);pin=native['hashes'][name]
        need(len(data)==pin['size'] and sha(data)==pin['sha256'],'Source distribution differs before copy')
        with (output/name).open('xb') as f:f.write(data)
    proof=unsigned_summary(b,raw,native)
    with (root/'unsigned-proof.json').open('x',encoding='utf-8',newline='\n') as f:json.dump(proof,f,indent=2);f.write('\n')
    verify_frozen(b)

def verify_frozen(b):
    require_active()
    root=clean_path(b.evidence.parent)
    need({p.name for p in root.iterdir()}=={'evidence','unsigned','unsigned-proof.json'},'Unexpected frozen result members')
    raw,native=frozen_evidence(b,verify=True)
    output=clean_path(root/'unsigned');need({p.name for p in output.iterdir()}==set(NAMES),'Unexpected copied package members')
    for name,pin in native['hashes'].items():
        data=disk(output/name,250_000_000)
        need(len(data)==pin['size'] and sha(data)==pin['sha256'],'Copied package changed before upload')
    proof=load_json(disk(root/'unsigned-proof.json',1_000_000))
    need(equal(proof,unsigned_summary(b,raw,native)),'Frozen unsigned summary or evidence changed')

def validate_failure_diagnostic(b,raw):
    report=load_json(raw)
    keys(report,{'schema','gate','phase','version','binarySha256','deadlineMs','elapsedMs','processState','exitCode','mainVisible','balanceVisible','goalsVisible','otherVisibleTitleCount','syntheticFixtureReadable','schema21','activeServerPhoenix','cloudDisabled','widgetLayoutAtLeastTwo','balanceEnabled','goalsEnabled','balancePassThrough','goalsPassThrough'},'paired-window failure diagnostic')
    need(integer(report['schema'],1,1) and report['gate']=='paired-app-owned-windows' and report['phase'] in ('prior','candidate'),'Diagnostic phase differs')
    phase=report['phase'];expected_version=PRIOR_VERSION if phase=='prior' else VERSION
    expected_binary=PRIOR_APP if phase=='prior' else b.files['Nexora.exe']
    need(report['version']==expected_version and report['binarySha256']==expected_binary and integer(report['deadlineMs'],20000,20000) and integer(report['elapsedMs'],20000,120000),'Bounded diagnostic identity/deadline differs')
    need(report['processState'] in ('running','exited','unavailable'),'Unexpected diagnostic process state')
    need(report['exitCode'] is None or (report['processState']=='exited' and integer(report['exitCode'],0,0xffffffff)),'Unexpected diagnostic exit code')
    need(report['otherVisibleTitleCount'] is None or integer(report['otherVisibleTitleCount'],0,100),'Unexpected bounded title count')
    fields=('mainVisible','balanceVisible','goalsVisible','schema21','activeServerPhoenix','cloudDisabled','widgetLayoutAtLeastTwo','balanceEnabled','goalsEnabled','balancePassThrough','goalsPassThrough')
    need(type(report['syntheticFixtureReadable']) is bool and all(report[k] is None or type(report[k]) is bool for k in fields),'Unexpected synthetic diagnostic fields')
    return report

def verify_failure_diagnostic(b):
    require_active()
    temp=clean_path(Path(os.environ['RUNNER_TEMP']).resolve(strict=True))
    path=temp/'rc5-paired-widget-failure.json'
    verified=temp/'rc5-paired-widget-failure-verified.json'
    need(not verified.exists() and not verified.is_symlink(),'Failure diagnostic destination must be fresh')
    if not path.exists():
        need(not path.is_symlink(),'Unexpected failure diagnostic symlink')
        print('No paired-window failure diagnostic emitted; original failure remains.')
        return
    raw=disk(path,4096)
    report=validate_failure_diagnostic(b,raw)
    # Canonical JSON from strict allowlist; only this verified file may be uploaded.
    with verified.open('x',encoding='utf-8',newline='\n') as f:
        json.dump(report,f,sort_keys=True,separators=(',',':'));f.write('\n')
    print('Bounded synthetic paired-window failure diagnostic verified; original native gate remains failed.')

def main():
    a=argparse.ArgumentParser();a.add_argument('command',choices=['materialize','verify','finalize','freeze','verify-frozen','verify-failure-diagnostic']);a.add_argument('--candidate',type=Path,required=True);x=a.parse_args()
    b=guard(x.candidate,materialized=x.command!='materialize',inspect=x.command!='verify-failure-diagnostic')
    if x.command=='verify-failure-diagnostic':
        verify_failure_diagnostic(b);return
    if x.command=='materialize':
        originals,overlay=validate_harness(b,False)
        for path,raw,actual in originals:
            if actual!=raw:path.write_bytes(raw)
        for path,raw in overlay:
            with path.open('xb') as f:f.write(raw)
        validate_harness(b,True)
    elif x.command=='finalize':finalize(b)
    elif x.command=='freeze':freeze(b)
    elif x.command=='verify-frozen':verify_frozen(b)
    print('Exact protected native QA inputs verified; no release action.')
if __name__=='__main__':main()

