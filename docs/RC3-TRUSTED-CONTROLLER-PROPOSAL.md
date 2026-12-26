# NEXORA RC3 trusted controller handoff — source-only proposal, disabled

This patch is not a deployable or dispatchable controller. It adds no workflow,
no approval marker that is true, no signing/OAuth execution, no production
write, no user PC activity. The actual versioned public-safe QA passed; an
actual distributable OAuth-configured RC3 candidate is not built or approved.
This source includes the narrowly regression-tested Majestic RP glossary
qualifier and FIFO routing correction. Genuine model quality is not a claim
of this unsigned source QA proof.
Do not activate RC2's existing approval marker or reuse the QA-only binary.

## Exact candidate and tested input

Main trusted reference controller: ce9ec0513315a765e356da51534282f9e5a9420b,
tree eb0fd66a4974d3c99d39a8dcb07ad995376c0690. New versioned candidate source:
7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf, tree
c4cc1868642b58714f6478b0fd4c55e48a771880; parent product
f2bb41ffa27989e9ab4333ddb6a8510891e84227/treeb374ef84f9d31aab36036916aee92c4ef2157584
from released RC2 658a4c51db11f997d76edd955da7e3b455ece03b.
Versioned QA 0731aa50fd51bef9eb686bdc508ef9b3181cecea/tree46057f577b46236701a0441ff7732bac024198a4;
run51921694998/job160530194734 and cloud run51921694989/job160530194910,
both successful (complete exact attempt 1; all 17 Windows and all 9 cloud steps). Artifact17902142810 SHA256
fb4f4fd0b199ac1a398dd7f9af7c2e198a829cc5764ead017f55efaad757a932,
2,776,527 bytes; only evidence (11 JSON, 14 PNG), no installable bytes.
Unsigned proof SHA2a4d8a454321533cc4792e02e58eedc69a886aba80115b7d76e861e0d20c38f7.
The exact source-built VEXORA provenance is still the older reviewed vehicle
source QA run51820613020 (original source SHA595f272bbced8b30e4cf7046819112831e5b2815);
its bundle and proof IDs/digests, source/tree/dependency lock and exact sidecar
hash are copied from the trusted old controller in new
`packaging/rc3-versioned-evidence-pin.json`. Distinguish RC3 QA source proof
from VEXORA source proof. The frozen prior signed RC2 archive is also separately
pinned; both sources must be authenticated if reusing the old proof linkage.
The new pure read-only validator covers the versioned evidence archive,
per-member pin, exact six QA package hash and size records, frozen prior eight
asset hashes, actual proof cross-links, and exact ordered numbered Actions
metadata (all 17 Windows and 9 cloud steps, including post-action cleanup). It does
not authorize privileged phases. Run local regression with the supplied
authenticated archive:

    NEXORA_RC3_QA_ARCHIVE=<exact evidence.zip> python -m unittest discover -s packaging -p test_rc3_versioned_evidence.py -v
    python packaging/rc3_verify_versioned_evidence.py <exact evidence.zip>

The filename variable is for the test process only; CLI uses exact checked-in
pin, verifies local bytes, and explicitly does not claim authenticated Actions
provenance. A future trusted caller must fetch the exact Actions run/attempt,
complete jobs and exact artifact record, invoke `validate_actions_metadata`,
then download exact ZIP with bounded read-only token, remove token, and invoke
`validate_archive`. Old `rc2_actions_artifact.py` downloads to a temporary ZIP,
extracts and deletes it. Add a separate reviewed raw archive output wrapper for
this verifier rather than substituting an extracted folder or weakening the
archive digest. Reuse old authenticated API, bounded download/no secrets,
safe path and pagination checks. No candidate code on a token-bearing fetch,
signer, or publisher runner.

## Exact planned controller paths / substantive changes

Create a separate main-only workflow
`.github/workflows/rc3-signed-candidate.yml` with five distinct
`workflow_dispatch` phases, **no automatic trigger**, same repo/ref guard,
same audited pinned action versions, Node22.24.0, Python3.13.17, Rust1.101.0,
bounded hosted Windows2025, concurrency cancel-in-progress false, contents
read/actions read default. Keep RC2 workflow, marker, previous scripts/refs,
published assets, update public key and stable path immutable. A separate
`packaging/rc3-reviewed-inputs.json` activation marker starts with
`production_release_authorized:false`; independent owner review of exact
controller/source/pins and separate phase-specific approved plan is required.
No future build/test/signer IDs/digests may be guessed or substituted from QA.
The following paths are **planned**, not supplied by this small patch.
Each needs code review, pure tests, exact path/blob manifest and then actual
successful protected/credential-free proof before progressing.

### 1. Protected build
- New RC3 workflow build phase adapts exact
  `.github/workflows/rc2-signed-candidate.yml` build steps. Authenticate RP QA
  and the original source-built VEXORA source bundle+proof via old
  `rc2_actions_artifact.py` and old source-only read/extract predicates.
  The exact prior sidecar proof digest from prior approved marker is
  b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692.
  Keep exact source-built VEXORA bytes SHA4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c
  size52,503,275; do not pretend RP QA evidence ZIP contains a sidecar or app.
- Verify exact version-source commit and tree 7ba01ca/c4cc186 (not QA controller
  0731aa50/tree46057f) in isolated checkout, exact lock and old key, metadata RC3,
  actual audited Inno executable SHA
  eb6f4410c8db367a5f74127e8025ad2ccacc0afabbe783959d237df3050f97fb
  and engine6.7.1. Keep prior signed archive available for later test; blank
  all auth secrets during artifact download/static extraction.
- Only build phase uses protected OAuth environment approved by owner
  (existing `rc2-oauth-build` only if independently verified and explicitly
  authorized for RC3, otherwise create equally protected RC3 environment
  with required owner review and main-only deployment). Require existing
  Google OAuth config and production endpoints without exposing values.
  Signing key always absent. Build actual RC3 package from exact reviewed
  candidate source; no runtime login or deployment. Pin build archive,
  attestation and source sidecar proof.
- New approved-build marker after actual successful build: controller_sha,
  run, attempt, artifact id/digest, attestation SHA, sidecar proof SHA,
  setup_size (unknown now). Build attestation mirrors old exact fields:
  source_sha, version, cloud_desktop_oauth_configured=true, vexora_sha256,
  source_qa_sha=0731aa50..., separately original sidecar provenance, files mapping
  exactly Nexora.exe, update.exe, update-recovery.exe, Nexora-Setup.exe,
  NEXORA-Portable-1.0.0-rc.3.zip to SHA256. Exact PE32 bootstrap size/hash bind
  only after independent review, not generic allowance.

### 2. Credential-free actual exact OAuth-built test
- Adapt `packaging/rc2-reviewed-test-stage.ps1`,
  `rc2_verify_checkout_harness.py`, `rc2_run_installer_smoke.py` to separate
  new RC3 controller files. Authenticate exact completed build archive and
  review marker; no signing/OAuth secrets or GitHub token in any candidate,
  old updater, legacy harness, native app or test child.
- Keep true controller GITHUB_SHA/REF/WORKFLOW_REF; explicit candidate-source
  context and true build revision. RP QA helpers use QA branch and
  GITHUB_SHA==QA checkout HEAD; do not spoof that. Bind exact approved
  version-source and exact independently reviewed RP QA harness blobs, with
  explicit trusted-main workflow guard and separately passed candidate path.
  Verify both canonical pinned original Git harnesses and working bytes
  exact LF/whole-file CRLF before materialization; immutable product source.
- Re-run **all** versioned RP gates on actual OAuth-built package, not the
  QA-only binary or rebuilt substitute: original Rust & Worker/Apps Script
  plus expanded browser, real VEXORA test-only lease and packaged denial,
  exact prior signed RC2 installer/portable migrations and copied DB/media
  probes, both updater statuses, semantic/numeric PE plus actual installed
  registry versions, supported zoom + strict paired initial/postGame .4/2s,
  original six native scenarios, actual Today optical host, WebView alpha,
  DWM composition/radii, actual achievement nofocus/timeout/dedup/integrity.
  Preserve exact package file hashes before/after, transparent reports tied
  to actual source/revision and binary SHA. Compiled revision 7ba01ca... differs
  from 0731aa50 QA-only revision by design. Use actual prior signed RC2 artifact
  and sidecar proof as data.
- New `rc3_build_proof.py` (adapt old exact freeze, don't weaken): old
  `is_reviewed_setup` hard-pins RC2 installer size and SHA; require **new
  independently approved OAuth-build setup size/hash** and exact PE32 I386
  characteristics, versioned semantic/registry proof, AMD64 app/updaters,
  companion byte equality, exact portable ZIP members & bytes, actual
  embedded VEXORA SHA and provenance. Preserve source/native hashes,
  production cloud health (scope existing-profile preview only, read-only
  unauthenticated permitted health checks, not real OAuth), and all new
  RP evidence hashes, before/after binary checks. Freeze exactly 5 raw
  package files and evidence + unsigned-proof.json. No secret fields in
  proofs. Independently approve exact test run/job/attempt/artifact/unsigned
  proof SHA and build binding. If any gate fails, stop.

### 3. Protected detached signer
- New `rc3-preview-candidate.mjs` and tests adapted from exact RC2
  signer. Read-only authenticated test artifact only; no candidate checkout,
  subprocess, network in sign function or candidate/legacy execution.
  Verify approved exact build+test provenance, expanded RP proof fields,
  evidence hashes, all package hashes and exact pin (not QA app SHA).
  Protected separate signer owner approval in equally guarded main-only
  `rc2-signing` if explicitly approved for RC3, otherwise new equivalent
  environment. Signing key only in detached write step; OAuth and write
  token absent. No signing during build/test. Keep public key ID unchanged,
  SHA256SUMS and Ed25519 manifest format identical, RC3 version,
  schema21 max input/output, minimum updater0.5.0, Windows17763,
  architecture x86_64, obsolete=[], updater max120MB. Exact eight signed
  published assets, unchanged binary bytes, separate signed proof:
  schema1, version, source_sha, build_run, vexora_source_run (51820613020
  original source-built run), source_qa_sha (0731aa50 RC3 QA), sidecar proof SHA
  (b31f... only with exact authenticated prior proof), unsigned_proof_sha256,
  controller_sha, candidate map of exact eight hashes, published=false.
  Freeze signed artifact ID/digest, no publication.

### 4. Credential-free signed updater rehearsals
- Separate new RC3-specific `verify-rc*-rc3-upgrade.mjs`, rehearsal Python
  wrappers, exact pin JSON for prior released RC2/RC1/RC14. Adapt old
  `verify-rc1-rc2-upgrade.mjs`, `verify-rc14-rc2-upgrade.mjs`,
  old historical pin files and stable_upgrade_rehearsal.run_one; retain
  old files unchanged. Verify exact signed proof and prior release/tag IDs,
  all eight asset IDs/length/digest (RC2 release497811614 tag658a...),
  detached metadata signatures, manifest constraints, exact candidate bytes.
  Use actual old recovery updater and app against copied synthetic profiles;
  apply signed RC3, verify schema21/DB/media/history/backup, recovery and
  tamper/signature rejection. No credentials/token, no publication, no real
  user profile. Exactly 3 independently verified direction reports; require
  each exact signed candidate source/controller & proof SHA.
  Existing RC2 rehearsal output cannot substitute for any RC3 edge.

### 5. Independently authorized RC3 prerelease publication
- New `rc3-publish-verified.mjs` and tests adapted from old trusted
  `rc2-publish-verified.mjs`: exact approved sign and 3 rehearsal run/attempt/
  artifact/complete required steps and output report hashes; explicit separate
  final publish plan/owner authorization. No sign key/OAuth/real runtime in
  publisher. Only publisher gets scoped contents write. Verify exact detached
  signatures and eight exact asset bytes; independently verify unchanged
  frozen prior RC2/RC1/RC14 and stable latest ID481014827/tagv0.5.3. New tag
  strictly v1.0.0-rc.3 target 7ba01ca...; absent tag or exact own draft only,
  no force/mutation of prior assets, draft first then verified all eight IDs/
  sizes/digests; publish prerelease=true make_latest=false only. Do not use
  stable controller, old RC2 marker/phase or any automatic publication trigger.
  Stop on mismatch and leave existing immutable refs untouched.

## Owner approval / next work
This local patch alone does not create a workflow, approval record or build.
Current actual versioned QA ready; release-control adaptation, independent
review of all substantive new controller paths and phase tests still needed.
Verify current repository environment settings live (owner reviewer required,
main-only deployment, no administrative bypass, intended secrets and token
scope); obtain actual owner's separate protected build and signing approvals.
Review exact protected build and exact actual-test output pins separately.
Signed rehearsals and independent final publish decision follow. A real
Google/Drive/account, cloud/model inference, physical GTA and workstation blur
test require user consent/acceptance later; no claims here. Private owner and
character source remains excluded. No production deployment or stable tag.
