# NEXORA 0.6.0 — one-shot stable release gate

This source-only change does **not** create a release marker, tag, GitHub Release, signed package, cloud migration, or payment activation.

The existing RC13 marker/controller and preview publisher are not used for stable. Existing RC dispatch remains the default `candidate_channel=preview` and produces `signed-release-candidate` only. A stable build deliberately uses a distinct `signed-stable-candidate` artifact, and tag pushes can no longer trigger an automatic release. The generic preview helper refuses stable tags.

## Before approving

1. Prepare the actual 0.6.0 release tree (semver manifests, lock files, release notes, production UI without monetization or donation prompts). Include these gate workflows/scripts and the separately reviewed frozen RC13 compatibility script/tests in the tested tree. Do not add the real stable marker yet.
2. Run `vexora-integration.yml` on `preview/stable-0.6.0` at precisely that final stable source. Require the successful hosted Windows build, UI and Rust tests, SHA-pinned VEXORA asset checks, real app startup and embedded/standalone native handoff report. Note the exact commit SHA, run ID and successful attempt.
3. Complete actual Google test-account QA with the reviewed client/source: sign-in, existing-profile recovery, cloud sync, Drive restore, cancellation/offline and unchanged legacy workflow. Verify the **production** Apps Script migration with backup/rollback evidence, immutable static support, old-profile compatibility, and smoke checks. No real donation provider, payment link or monetization may be enabled. Keep the actual sanitized reports in approved private evidence storage and record their SHA-256 digests. These are explicit **human review attestations**, not tests the gate magically performs: never invent evidence or claim production verification based on mocked tests.
4. Verify that the production repository variables point to the intended endpoints and installed Google client/secret are configured. The controller checks production public Apps Script health (initialized, static_locking, Google recovery and owner routing, AI profile grants), tightly limits Google redirect, and checks that the production Worker public supporters response exposes no provider links. This does not prove a real OAuth sign-in or tax/payment setup; the actual reviewed QA/backup evidence above is required. Do not add secrets, raw reports, personal account details or Google tokens to the marker.
5. Merge/fast-forward the exact tested source commit into main (it must be an ancestor of the final marker commit). The final main diff from the reviewed integration commit may only add the stable marker, with the optional newly added reviewed stable controller workflow. No other changed file is allowed: publisher/build/gate scripts and version/notes belong in the independently tested stable source. If source changes, run exact integration QA again.
6. Confirm previous latest stable exactly `v0.5.3`, with no existing `v0.6.0` tag, release or draft. The read-only command below prints the required prior stable identity. Use existing authorized read-only access; never put credentials into files or workflow input.

   `python packaging/stable_release_gate.py snapshot-stable`

   The command expects a scoped `GH_TOKEN` in the **environment** (not a CLI parameter or committed data). It queries only GitHub release/latest and the old tag. The fingerprint excludes volatile download counts; it hashes canonical JSON of release identity/name/body/creation/publish/draft/prerelease/target/immutable and sorted asset ID/name/size/digest/state/create/update metadata. It protects against an old release being modified without changing its tag.

## Intentional one-shot marker (template only — do not commit until fully verified)

Create `packaging/stable-release-request.json` **only after explicit authorization to publish 0.6.0 stable and all above checks**. Prefer a single marker-only commit on main after merging the exact tested source. An intentional two-parent merge commit is also supported if previous main is the first parent, the exact tested integration commit the second parent, the only change relative to that tested source is the new marker (optionally the new reviewed controller), and neither parent contained the marker. Later modification of an existing marker is never an automatic retry. Placeholders/false/unknown values are invalid. An ordinary code commit, old preview marker or RC release will not wake this controller.

```json
{
  "schema": 1,
  "version": "0.6.0",
  "approval": "PUBLISH v0.6.0",
  "integration_run_id": 0,
  "integration_run_attempt": 0,
  "integration_source_sha": "<exact successful integration commit, 40 lowercase hex>",
  "expected_stable": {
    "tag": "v0.5.3",
    "release_id": 0,
    "ref_sha": "<exact previous tag ref, 40 lowercase hex>",
    "ref_type": "<commit or tag>",
    "fingerprint": "<64 lowercase hex from snapshot-stable>"
  },
  "production_review": {
    "source_sha": "<same exact integration source>",
    "reviewed_at": "<actual recent UTC timestamp ending Z>",
    "google_report_sha256": "<actual sanitized real Google QA evidence SHA-256>",
    "migration_report_sha256": "<actual verified migration/rollback evidence SHA-256>",
    "production_endpoint_sha256": "<SHA-256 of exact trimmed configured production Apps Script URL>",
    "google_signin": false,
    "google_recovery": false,
    "google_cloud_sync": false,
    "google_drive_restore": false,
    "google_cancel_and_offline": false,
    "production_backup": false,
    "production_static_migration": false,
    "production_legacy_compatibility": false,
    "production_smoke": false,
    "donations_disabled": false,
    "monetization_disabled": false
  }
}
```

Replace all invalid placeholders with real verified evidence; each review flag is required true only after that check actually passed. The review must be no older than seven days. The exact **committed marker blob** SHA-256 (not a Windows working-tree newline transformation) binds both dispatches. Real QA/migration evidence digests are references to operator-reviewed private files; multiplying booleans is not a substitute for inspecting the files. The controller validates hosted integration reports itself and checks the public production health before doing any work.

## What the controller performs

- The distinct marker-path push triggers `stable-release-controller.yml` with read-only repo content and actions-write permission only. It validates the exact source tree, marker, prior stable identity, integration workflow/run/attempt/branch/hosted Windows job and required steps, exact pinned artifact/native QA evidence and production health. Missing/changed/ambiguous inputs stop.
- It dispatches `release.yml` on exactly current main with `candidate_channel=stable` and `stable_marker_sha=<committed file digest>`. It checks exactly one attributable dispatch, never retries uncertainty, then waits for success. No tag or release is created by the signing workflow. Stable build explicitly fails without configured Google installed-client ID + secret, intended production endpoints and valid Ed25519 public key. It repeats integration, Rust, cloud and UI checks, actual native VEXORA lifecycle, checks that the tested binary is byte-identical after the smoke, signs and runtime-verifies the package. Evidence binds the exact source, run and attempt, marker, pin, native report hash, tested exe and eight candidate asset hashes. No secrets in evidence.
- The controller validates the exact signed run evidence and dispatches the separate `publish-verified-stable.yml` with explicit corresponding approval. The Windows publisher independently repeats gate/provenance checks, downloads only the uniquely attributed signed stable candidate, checks all eight file bytes, validates the production Ed25519/SHA-256 and updater runtime, and runs the independently pinned original RC13 updater in verification-only mode. The RC13 report must bind the exact signed manifest. A separate native legacy-upgrade rehearsal must then apply the exact signed local candidate with the independently pinned original v0.5.3 and RC13 recovery binaries on a disposable hosted runner (synthetic historical SQLite schemas 20/21 only). It must reject a tampered manifest without changing old files/data, prove the actual update succeeds, verify the preserved database and its independent backup, exact new binaries, recovery refresh, history and unchanged media. The publisher checks both complete reports and the digests of all eight candidate files before creating any tag/ref. The new rehearsal cannot be inferred from the original verification-only check.
- Only after these checks, the publisher rechecks production health, main and old stable, and absence of both target tag and target release/draft. It atomically creates the lightweight v0.6.0 ref (a conflict fails), creates a new draft with make_latest false, uploads exactly the verified assets and validates GitHub's asset SHA-256 digests. Before flipping latest it checks production health/main/previous stable again, exact new target tag and unchanged signed run attempt. Final release is non-draft, non-prerelease and latest; the controller verifies the observed tag commit and latest release identity.

If an interruption occurs **after** tag or draft creation but before final publication, the old stable remains latest, and the incomplete target tag/draft remains for manual review. No retry, replacement, force-update, cleanup, rollback or deletion is attempted automatically. A new one-shot run at the same source refuses an existing dispatch/tag/draft. Do not manually move an old or new tag/start a release to work around this gate.

## Offline checks and limitations

`python -m unittest discover -s packaging -p test_stable_release_gate.py -v` mocks all remote write paths. Also run `python -m unittest discover -s packaging -p test_stable_upgrade_rehearsal.py -v` and `node --test packaging/verify-rc13-compat.test.mjs packaging/verify-stable-upgrade.test.mjs`. The exact hosted integration and signed-build workflows require those offline contract tests. Parse the workflow YAML files, compile the Python helpers and syntax-check the Node helpers. Source-only QA cannot claim a real hosted Windows run, real Google login, production migration, signature validity of a future build or actual release publication; those gates must run on the exact candidate.

For the separately targeted 1.0 stable milestone, see [v1.0 readiness criteria](V1_STABLE_READINESS.md). This one-shot v0.6.0 controller cannot authorize v1.0.0 or any different tag.
