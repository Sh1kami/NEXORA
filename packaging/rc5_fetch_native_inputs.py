"""RC5 exact native QA input authentication lane, inactive review proposal.

No candidate code, executable, login, signing, publication, deployment, user-PC
operation, or remote mutation. The sole future fetch credential is GH_TOKEN in
the already protected, separately approved disposable Windows CI fetch step.
This file does NOT authorize or activate Stage2. Its binding/overlays and owner
approval remain required. Pure validators may be tested in memory offline.
"""
from __future__ import annotations
import base64, hashlib, json, os, re, shutil, stat, subprocess, sys, tempfile, types, zipfile
from pathlib import Path

INACTIVE = False
ROOT = Path(__file__).absolute().parents[1]
REPO = 'Sh1kami/NEXORA'
REPO_ID = 1493284579
WORKFLOW = '.github/workflows/rc5-protected-native-test.yml'
MARKER = 'packaging/rc5-protected-native-test-review.json'
OLD_MARKER = 'packaging/rc5-protected-build-review.json'
PINS = json.loads(r'''{
  "marker": {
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
  },
  "receipt": {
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
  },
  "source_report": {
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
  },
  "side_report": {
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
  },
  "signed_receipt": {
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
  },
  "signed_proof_size": 2316,
  "stage1_marker": {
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
  },
  "key_sha256": "33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86",
  "stage1_marker_sha256": "d9590dc4ce26d8c194b932f7799f1ab69f8693d69eceba81b1f95cd5cd1f46fa",
  "build_steps": [
    [
      1,
      "Set up job",
      "completed",
      "success"
    ],
    [
      2,
      "Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262",
      "completed",
      "success"
    ],
    [
      3,
      "Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020",
      "completed",
      "success"
    ],
    [
      4,
      "Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065",
      "completed",
      "success"
    ],
    [
      5,
      "Authenticate exact RC5 source check and original source-built sidecar",
      "completed",
      "success"
    ],
    [
      6,
      "Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262",
      "completed",
      "success"
    ],
    [
      7,
      "Verify exact source checkout and reviewed toolchain",
      "completed",
      "success"
    ],
    [
      8,
      "Install locked reviewed dependencies without OAuth",
      "completed",
      "success"
    ],
    [
      9,
      "Build OAuth-configured exact RC5 unsigned package",
      "completed",
      "success"
    ],
    [
      10,
      "Freeze exact provisional unsigned build bytes (not native QA)",
      "completed",
      "success"
    ],
    [
      11,
      "Reverify exact frozen package and receipt before limited artifact upload",
      "completed",
      "success"
    ],
    [
      12,
      "Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02",
      "completed",
      "success"
    ],
    [
      21,
      "Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262",
      "completed",
      "success"
    ],
    [
      22,
      "Post Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065",
      "completed",
      "success"
    ],
    [
      23,
      "Post Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020",
      "completed",
      "success"
    ],
    [
      24,
      "Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262",
      "completed",
      "success"
    ],
    [
      25,
      "Complete job",
      "completed",
      "success"
    ]
  ],
  "prior_steps": [
    [
      1,
      "Set up job",
      "completed",
      "success"
    ],
    [
      2,
      "Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262",
      "completed",
      "success"
    ],
    [
      3,
      "Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065",
      "completed",
      "success"
    ],
    [
      4,
      "Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020",
      "completed",
      "success"
    ],
    [
      5,
      "Authenticate independently approved successful exact QA artifact",
      "completed",
      "success"
    ],
    [
      6,
      "Reverify exact frozen unsigned bytes without credentials",
      "completed",
      "success"
    ],
    [
      7,
      "Sign detached metadata only for exact approved bytes",
      "completed",
      "success"
    ],
    [
      8,
      "Verify frozen signed bytes and signatures without signing key",
      "completed",
      "success"
    ],
    [
      9,
      "Run actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02",
      "completed",
      "success"
    ],
    [
      16,
      "Post Run actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020",
      "completed",
      "success"
    ],
    [
      17,
      "Post Run actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065",
      "completed",
      "success"
    ],
    [
      18,
      "Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262",
      "completed",
      "success"
    ],
    [
      19,
      "Complete job",
      "completed",
      "success"
    ]
  ],
  "build_artifact_name": "nexora-rc5-unsigned-build-not-a-release",
  "prior_artifact_name": "nexora-rc4-signed-candidate-not-a-release",
  "build_artifact_expiry": "2027-01-04T13:05:53Z",
  "prior_artifact_expiry": "2027-01-03T05:02:43Z"
}''')
M=PINS['marker']
BUILD=M['approved_build']
PRIOR=M['signed_prior']
STAGE1=M['controller_parent']
STAGE1_TREE=M['controller_parent_tree']
NAMES=set(BUILD['files'])
SIGNED_NAMES=set(PRIOR['assets'])
EXPECTED_PATHS=(
    WORKFLOW, MARKER, 'packaging/rc5_fetch_native_inputs.py',
    'packaging/rc5-native-source-gates.ps1','packaging/rc5-native-test-stage.ps1',
    'packaging/rc5-native-overlays/origin-pins.json',
    'packaging/rc5-native-overlays/rc5_main_qa_binding.py',
    'packaging/rc5-native-overlays/rc5-main-achievement-native-case.mjs',
    'packaging/rc5-native-overlays/rc5-main-installer-smoke.py',
    'packaging/rc5-native-overlays/rc5-main-native-user-cases.mjs',
    'packaging/rc5-native-overlays/rc5-main-native-user-smoke.py',
    'packaging/rc5-native-overlays/rc5-main-public-safe-qa.py',
    'packaging/rc5-native-overlays/reset_native_smoke.py',
    'packaging/rc5-native-overlays/reset_native_smoke.mjs',
)
def need(v,m):
    if not v: raise ValueError(m)
def sha(raw): return hashlib.sha256(raw).hexdigest()
def file_sha(path):
    with path.open('rb') as f: return hashlib.file_digest(f,'sha256').hexdigest()
def blob(raw): return hashlib.sha1(b'blob '+str(len(raw)).encode('ascii')+b'\0'+raw).hexdigest()
def hx(v,n): return type(v) is str and re.fullmatch(r'[0-9a-f]{'+str(n)+'}',v) is not None
def equal(a,b):
    if type(a) is not type(b): return False
    if type(a) is dict: return a.keys()==b.keys() and all(equal(a[k],b[k]) for k in a)
    if type(a) is list: return len(a)==len(b) and all(equal(x,y) for x,y in zip(a,b))
    return a==b
def fields(obj,expected,label):
    need(type(obj) is dict and all(k in obj and equal(obj[k],v) for k,v in expected.items()),label)
def pairs(xs):
    out={}
    for k,v in xs:
        need(k not in out,'Duplicate JSON field')
        out[k]=v
    return out
def bad_constant(_):
    raise ValueError('Invalid JSON numeric constant')
def load_json(raw):
    need(type(raw) is bytes and 0<len(raw)<=65536,'Invalid JSON input length')
    return json.loads(raw.decode('utf-8-sig'),object_pairs_hook=pairs,parse_constant=bad_constant)
def ordinary(path,folder=False):
    s=path.lstat()
    need(not stat.S_ISLNK(s.st_mode) and not getattr(s,'st_file_attributes',0)&0x400 and
         (stat.S_ISDIR(s.st_mode) if folder else stat.S_ISREG(s.st_mode)),'Unsafe native input path')
def git(root,*args):
    return subprocess.check_output(['git','-C',str(root),*args],timeout=30)
def committed(root,head,path,pinned_blob=None):
    ordinary(root,True); target=root/path
    need(target.is_relative_to(root),'Committed path escaped root')
    for parent in target.parent.parents:
        if parent==root: break
        need(parent.is_relative_to(root),'Committed path escaped root')
        ordinary(parent,True)
    ordinary(target.parent,True); ordinary(target)
    need(target.resolve(strict=True).is_relative_to(root.resolve(strict=True)) and target.stat().st_size<=131072,'Unexpected committed input path')
    raw=git(root,'cat-file','blob',f'{head}:{path}')
    work=target.read_bytes()
    need(0<len(raw)<=65536 and (work==raw or (b'\r' not in raw and work==raw.replace(b'\n',b'\r\n'))),'Tracked input differs')
    need(pinned_blob is None or blob(raw)==pinned_blob,'Trusted helper blob changed')
    return raw
def module(root,head,path,expected_blob):
    raw=committed(root,head,path,expected_blob)
    name='controller_'+Path(path).stem
    mod=types.ModuleType(name);mod.__file__=str(root/path);sys.modules[name]=mod
    exec(compile(raw,mod.__file__,'exec'),mod.__dict__)
    return mod

def expected_run(prior=False):
    pin=PRIOR if prior else BUILD
    return {'id':pin['run'],'head_sha':pin['controller_sha'],'head_branch':'main',
            'path':'.github/workflows/rc4-signed-candidate.yml' if prior else '.github/workflows/rc5-protected-oauth-build.yml',
            'workflow_id':pin['workflow'],'event':'workflow_dispatch','run_attempt':1,'status':'completed','conclusion':'success'}
def expected_job(prior=False):
    pin=PRIOR if prior else BUILD
    return {'id':pin['job'],'name':'sign' if prior else 'build','run_id':pin['run'],'head_sha':pin['controller_sha'],
            'head_branch':'main','run_attempt':1,'status':'completed','conclusion':'success'}
def expected_artifact(prior=False):
    pin=PRIOR if prior else BUILD; art=pin['artifact']
    return {'id':art['id'],'name':PINS['prior_artifact_name' if prior else 'build_artifact_name'],
            'size_in_bytes':art['size_bytes'],'digest':'sha256:'+art['sha256'],'expired':False,
            'expires_at':PINS['prior_artifact_expiry' if prior else 'build_artifact_expiry']}
def expected_artifact_run(prior=False):
    pin=PRIOR if prior else BUILD
    return {'id':pin['run'],'head_sha':pin['controller_sha'],'head_branch':'main','repository_id':REPO_ID,'head_repository_id':REPO_ID}

def validate_meta(run,jobs,artifact,prior=False):
    fields(run,expected_run(prior),'Exact input run identity differs')
    for name in ('repository','head_repository'):
        fields(run.get(name),{'id':REPO_ID,'full_name':REPO},'Unexpected repository/fork')
    need(type(jobs) is dict and equal(jobs.get('total_count'),1) and type(jobs.get('jobs')) is list and len(jobs['jobs'])==1,'Incomplete exact job inventory')
    job=jobs['jobs'][0]
    fields(job,expected_job(prior),'Exact input job identity differs')
    steps=job.get('steps')
    need(type(steps) is list and all(type(s) is dict for s in steps),'Invalid ordered steps')
    tuples=[[s.get('number'),s.get('name'),s.get('status'),s.get('conclusion')] for s in steps]
    need(equal(tuples,PINS['prior_steps' if prior else 'build_steps']),'Exact ordered input steps differ')
    fields(artifact,expected_artifact(prior),'Exact artifact metadata differs/expired')
    fields(artifact.get('workflow_run'),expected_artifact_run(prior),'Exact artifact provenance differs')

def validate_artifact_inventory(listing,prior=False):
    need(type(listing) is dict and equal(listing.get('total_count'),1) and
         type(listing.get('artifacts')) is list and len(listing['artifacts'])==1,'Unexpected input artifact inventory')
    item=listing['artifacts'][0]
    fields(item,expected_artifact(prior),'Exact sole artifact inventory differs')
    fields(item.get('workflow_run'),expected_artifact_run(prior),'Exact sole artifact provenance differs')

def verify_public_prior(release,tagref):
    fields(release,{'id':PRIOR['release_id'],'tag_name':PRIOR['tag'],'target_commitish':PRIOR['source'],'prerelease':True,'draft':False},'Published RC4 release identity differs')
    fields(tagref,{'ref':'refs/tags/'+PRIOR['tag']},'Published RC4 tag ref differs')
    fields(tagref.get('object'),{'type':'commit','sha':PRIOR['source']},'Published RC4 direct tag identity differs')
    assets=release.get('assets')
    need(type(assets) is list and len(assets)==len(SIGNED_NAMES) and all(type(x) is dict for x in assets) and {x.get('name') for x in assets}==SIGNED_NAMES,'Published RC4 asset inventory differs')
    for a in assets:
        n=a['name']; q=PRIOR['assets'][n]
        fields(a,{'id':q['id'],'size':q['bytes'],'digest':'sha256:'+q['sha256'],'state':'uploaded',
                  'browser_download_url':f'https://github.com/{REPO}/releases/download/{PRIOR["tag"]}/{n}'},'Published RC4 asset differs')

def review_marker(raw,active):
    expected=dict(M,unsigned_test_approved=active)
    need(type(active) is bool and equal(load_json(raw),expected),'Stage2-only marker exact scope differs')
    return expected
def validate_json_proof(raw,expected,expected_size,expected_sha):
    need(len(raw)==expected_size and sha(raw)==expected_sha,'Exact proof byte size/hash differs')
    need(equal(load_json(raw),expected),'Exact typed proof fields differ')

def input_members(prior=False):
    if prior:
        result={'signed/'+n:(q['bytes'],q['sha256']) for n,q in PRIOR['assets'].items()}
        result['signed-proof.json']=(PINS['signed_proof_size'],PRIOR['signed_proof_sha256'])
        return result
    result={'package/'+n:(BUILD['file_sizes'][n],BUILD['files'][n]) for n in NAMES}
    result.update({
        'build-attestation.json':(2014,BUILD['attestation_sha256']),
        'verified-source-sidecar.json':(2843,BUILD['sidecar_proof_sha256']),
        'windows-source-check-proof.json':(BUILD['source_check_proof_size'],BUILD['source_check_proof_sha256']),
    })
    return result
def proof_members(prior=False):
    if prior:return {'signed-proof.json':PINS['signed_receipt']}
    return {'build-attestation.json':PINS['receipt'],'verified-source-sidecar.json':PINS['side_report'],
            'windows-source-check-proof.json':PINS['source_report']}
def validate_inventory(infos,expected):
    need(len(infos)==len(expected) and {i.filename for i in infos}==set(expected),'Exact archive members differ')
    for i in infos:
        need(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and
             not i.flag_bits&1 and i.file_size==expected[i.filename][0] and 0<i.file_size<=250_000_000,'Unsafe member or size differs')
def archive_identity(path,pin):
    ordinary(path)
    need(path.stat().st_size==pin['size_bytes'] and file_sha(path)==pin['sha256'],'Exact raw archive differs')
def validate_archive(path,prior=False):
    pin=(PRIOR if prior else BUILD)['artifact']; archive_identity(path,pin)
    expected=input_members(prior); proofs=proof_members(prior)
    with zipfile.ZipFile(path) as z:
        infos=z.infolist();validate_inventory(infos,expected)
        for i in infos:
            size,digest=expected[i.filename]
            if i.filename in proofs:
                validate_json_proof(z.read(i),proofs[i.filename],size,digest)
            else:
                with z.open(i) as inp:
                    need(hashlib.file_digest(inp,'sha256').hexdigest()==digest,'Frozen input member hash differs')
        # Full verified streaming above reads every member to EOF and verifies CRC.
    archive_identity(path,pin)

def validate_extracted(transfer):
    ordinary(transfer,True); ordinary(transfer/'package',True)
    expected=input_members(False)
    need({p.name for p in transfer.iterdir()}=={'package',*proof_members(False)} and
         {p.name for p in (transfer/'package').iterdir()}==NAMES,'Unexpected extracted inventory')
    for n,(size,digest) in expected.items():
        path=transfer/n;ordinary(path)
        need(path.resolve(strict=True).is_relative_to(transfer.resolve(strict=True)) and path.stat().st_size==size and file_sha(path)==digest,'Extracted input differs')
        if n in proof_members(False):validate_json_proof(path.read_bytes(),proof_members(False)[n],size,digest)

def public_key():
    raw=base64.b64decode(os.environ.get('NEXORA_UPDATE_PUBLIC_KEY',''),validate=True)
    need(len(raw)==32 and sha(raw)==PINS['key_sha256'],'Historical verification public key differs')
    return raw

def verify_prior_detached(archive,key):
    # This is verification only using independently pinned *public* key.
    # No candidate executable or script is imported/launched. The setup-node
    # pinned action supplies the trusted Node executable. Its subprocess gets
    # only the runtime environment allowlist; GH_TOKEN and OAuth never inherited.
    need(type(key) is bytes and len(key)==32 and sha(key)==PINS['key_sha256'],'Public key pin differs')
    archive_identity(archive,PRIOR['artifact'])
    with zipfile.ZipFile(archive) as z:
        pairs=[]
        for name,sig in (('update-manifest.json','update-manifest.sig'),('SHA256SUMS.txt','SHA256SUMS.sig')):
            d=z.read('signed/'+name); s=z.read('signed/'+sig)
            for n,d0 in ((name,d),(sig,s)):
                q=PRIOR['assets'][n];need(len(d0)==q['bytes'] and sha(d0)==q['sha256'],'Signed metadata differs')
            signature=base64.b64decode(s.strip(),validate=True)
            need(len(signature)==64,'Invalid detached signature length')
            pairs.append([base64.b64encode(d).decode('ascii'),base64.b64encode(signature).decode('ascii')])
    payload=json.dumps({'key':base64.b64encode(key).decode('ascii'),'pairs':pairs},separators=(',',':')).encode('ascii')
    js="""const fs=require('node:fs');const c=require('node:crypto');
const x=JSON.parse(fs.readFileSync(0,'utf8'));const key=Buffer.from(x.key,'base64');
if(key.length!==32||x.pairs.length!==2)process.exit(1);
const spki=Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),key]);
const pk=c.createPublicKey({key:spki,format:'der',type:'spki'});
for(const p of x.pairs){const raw=Buffer.from(p[0],'base64'),sig=Buffer.from(p[1],'base64');
if(sig.length!==64||!c.verify(null,raw,pk,sig))process.exit(2);}
process.stdout.write('verified');"""
    exe=shutil.which('node.exe' if os.name=='nt' else 'node')
    need(bool(exe) and Path(exe).is_absolute(),'Trusted setup-node missing')
    # Strictly keep runtime variables needed by the OS and no credential variables.
    env={k:v for k,v in os.environ.items() if k.upper() in {'SYSTEMROOT','WINDIR','PATH','PATHEXT','TEMP','TMP'}}
    result=subprocess.run([exe,'-e',js],input=payload,capture_output=True,timeout=30,env=env,cwd=ROOT)
    need(result.returncode==0 and result.stdout==b'verified' and result.stderr==b'','Historical detached signature verification failed')
    archive_identity(archive,PRIOR['artifact'])

def context(root):
    need(not INACTIVE,'INACTIVE reviewed input lane: no fetch, no native execution')
    expected={'GITHUB_REPOSITORY':REPO,'GITHUB_REPOSITORY_ID':str(REPO_ID),'GITHUB_REF':'refs/heads/main',
              'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_ACTIONS':'true','RUNNER_ENVIRONMENT':'github-hosted',
              'GITHUB_RUN_ATTEMPT':'1','GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@refs/heads/main','PYTHONDONTWRITEBYTECODE':'1'}
    need(os.name=='nt' and __debug__ and sys.dont_write_bytecode and sys.flags.isolated and
         all(os.environ.get(k)==v for k,v in expected.items()),'Exact hosted stage2 fetch context required')
    forbidden=('NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_UPDATE_SIGNING_KEY',
               'ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','GITHUB_TOKEN','QA_ARTIFACT_TOKEN')
    need(bool(os.environ.get('GH_TOKEN')) and os.environ.get('GH_HOST')=='github.com' and
         not any(os.environ.get(k) for k in forbidden),'Only scoped read-only fetch credential permitted')
    need(re.fullmatch(r'[1-9][0-9]*',os.environ.get('GITHUB_RUN_ID','')) is not None,'Missing hosted run ID')
    ordinary(root,True)
    need(root.resolve(strict=True)==root and git(root,'rev-parse','--show-toplevel').decode().strip().replace('\\','/').casefold()==root.as_posix().casefold(),'Unexpected controller root')
    head=os.environ.get('GITHUB_SHA')
    need(hx(head,40) and head==os.environ.get('RC5_APPROVED_CONTROLLER_SHA')==os.environ.get('GITHUB_WORKFLOW_SHA') and
         git(root,'rev-parse','HEAD').decode().strip()==head and
         git(root,'rev-list','--parents','-n','1','HEAD').decode().split()==[head,STAGE1] and
         git(root,'rev-parse',STAGE1+'^{tree}').decode().strip()==STAGE1_TREE and
         git(root,'rev-list','--parents','-n','1',STAGE1).decode().split()==[STAGE1,PINS['stage1_marker']['controller_parent']] and
         git(root,'rev-parse',PINS['stage1_marker']['controller_parent']+'^{tree}').decode().strip()==PINS['stage1_marker']['controller_parent_tree'] and
         git(root,'rev-parse',PRIOR['controller_sha']+'^{tree}').decode().strip()==PRIOR['controller_tree'],
         'Exact main child/stage1/signed-prior ancestry differs')
    need(sorted(git(root,'diff','--name-status',STAGE1,head).decode().splitlines())==sorted('A\t'+x for x in EXPECTED_PATHS),
         'Only exact reviewed Stage2 additions permitted')
    need(not git(root,'status','--porcelain','--untracked-files=all').strip(),'Controller not clean before fetch')
    committed(root,head,'packaging/rc5_fetch_native_inputs.py')
    old=committed(root,head,OLD_MARKER)
    need(sha(old)==PINS['stage1_marker_sha256'] and equal(load_json(old),PINS['stage1_marker']),'Prior approved Stage1 marker changed')
    actual=committed(root,head,MARKER)
    need(sha(actual)==os.environ.get('RC5_APPROVED_MARKER_SHA256'),'Owner-reviewed marker digest differs')
    review_marker(actual,True)
    return head,public_key()

def fetch(root):
    head,key=context(root)
    actions=module(root,head,'packaging/rc2_actions_artifact.py','b1eca145f3c256b99501fc02f5797f8df8403312')
    downloader=module(root,head,'packaging/rc3_fetch_build_inputs.py','30bdf4d581d561ea47ae0f4dd16f9cbd039957d9')
    api=actions.api; base=f'repos/{REPO}/actions'
    for prior in (False,True):
        pin=PRIOR if prior else BUILD; rid=pin['run']; aid=pin['artifact']['id']
        validate_meta(api(f'{base}/runs/{rid}'),api(f'{base}/runs/{rid}/attempts/1/jobs?per_page=100'),
                      api(f'{base}/artifacts/{aid}'),prior)
        validate_artifact_inventory(api(f'{base}/runs/{rid}/artifacts?per_page=100'),prior)
    verify_public_prior(api(f'repos/{REPO}/releases/{PRIOR["release_id"]}'),api(f'repos/{REPO}/git/ref/tags/{PRIOR["tag"]}'))
    temp=Path(os.environ['RUNNER_TEMP']);ordinary(temp,True)
    need(temp.is_absolute() and temp.resolve(strict=True)==temp,'Unsafe runner temp')
    transfer=root/'build-transfer'; stage=temp/'nexora-rc5-exact-prior'
    need(not transfer.exists() and not transfer.is_symlink() and not stage.exists() and not stage.is_symlink(),'Input destinations must be fresh')
    with tempfile.TemporaryDirectory(prefix='rc5-native-fetch-',dir=temp) as tmp:
        build=Path(tmp)/'build.zip'; prior=Path(tmp)/'prior.zip'
        for path,pin in ((build,BUILD),(prior,PRIOR)):
            pin=pin['artifact'];downloader.download_archive(path,pin['id'],pin['sha256'],pin['size_bytes'])
        validate_archive(build,False);validate_archive(prior,True)
        verify_prior_detached(prior,key)
        actions.unzip(build,transfer,['package',*proof_members(False)],list(input_members(False)))
        archive_identity(build,BUILD['artifact']);validate_extracted(transfer)
        stage.mkdir(exist_ok=False); target=stage/'prior.zip'
        with target.open('xb') as out,prior.open('rb') as inp:
            for chunk in iter(lambda:inp.read(1048576),b''):out.write(chunk)
        archive_identity(target,PRIOR['artifact'])
    print('Exact unsigned RC5 and separately signed RC4 predecessor inputs verified. No candidate execution.')

if __name__=='__main__':
    fetch(ROOT)
