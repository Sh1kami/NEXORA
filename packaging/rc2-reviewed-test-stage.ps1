# Reviewed-source proposal: disabled manifest until activation approval.
# Run only on fresh GitHub-hosted Windows with authenticated package inputs.
param(
 [Parameter(Mandatory)][string]$CandidateSource,
 [Parameter(Mandatory)][long]$BuildRun,
 [Parameter(Mandatory)][long]$SourceRun,
 [Parameter(Mandatory)][string]$PackageRoot,
 [Parameter(Mandatory)][string]$CandidateRoot,
 [Parameter(Mandatory)][string]$Output
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_REPOSITORY -cne 'Sh1kami/NEXORA' -or $env:GITHUB_REF -cne 'refs/heads/main' -or $env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or $env:GITHUB_WORKFLOW_REF -cne 'Sh1kami/NEXORA/.github/workflows/rc2-signed-candidate.yml@refs/heads/main') { throw 'Trusted hosted controller only' }
if ($env:NEXORA_UPDATE_SIGNING_KEY -or $env:NEXORA_GOOGLE_DESKTOP_SECRET -or $env:NEXORA_GOOGLE_CLIENT_ID -or $env:GH_TOKEN -or $env:GITHUB_TOKEN) { throw 'Credentials forbidden during QA execution' }
$controller=(Get-Location).Path
$packageRoot=(Resolve-Path -LiteralPath $PackageRoot).Path
$candidate=(Resolve-Path -LiteralPath $CandidateRoot).Path
$dist=Join-Path $packageRoot 'package'
if ($CandidateSource -cnotmatch '^[a-f0-9]{40}$' -or (git -C $candidate rev-parse HEAD).Trim() -cne $CandidateSource -or $BuildRun -le 0 -or $SourceRun -le 0) { throw 'Exact source and run IDs required' }
$approved=Get-Content (Join-Path $controller 'packaging/rc2-reviewed-inputs.json') -Raw | ConvertFrom-Json
if ($approved.production_release_authorized -ne $true -or $approved.candidate_source -cne $CandidateSource) { throw 'Unreviewed source or approval missing' }
$receipt=Get-Content (Join-Path $packageRoot 'build-attestation.json') -Raw|ConvertFrom-Json
$sidecarPath=Join-Path $packageRoot 'verified-source-sidecar.json'
$sidecar=Get-Content $sidecarPath -Raw|ConvertFrom-Json
if ($receipt.source_sha -cne $CandidateSource -or $receipt.version -cne '1.0.0-rc.2' -or $receipt.cloud_desktop_oauth_configured -ne $true -or $receipt.vexora_sha256 -cne $sidecar.sha256 -or $receipt.source_qa_sha -cne $approved.source_qa_sha -or $sidecar.nexora_source -cne $approved.source_qa_sha) { throw 'Authenticated build/QA provenance differs' }
$names=@('Nexora.exe','update.exe','update-recovery.exe','Nexora-Setup.exe','NEXORA-Portable-1.0.0-rc.2.zip')
if (@($receipt.files.PSObject.Properties.Name).Count -ne $names.Count) { throw 'Unexpected build receipt files' }
$before=[ordered]@{}
foreach($name in $names){
 $p=Join-Path $dist $name
 $before[$name]=(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant()
 if ($before[$name] -cne $receipt.files.$name) { throw "Build digest differs: $name" }
}
$evidenceRoot=New-Item -ItemType Directory -Path $Output
$evidence=New-Item -ItemType Directory -Path (Join-Path $evidenceRoot.FullName 'evidence')
$ephemeral=New-Item -ItemType Directory (Join-Path $env:RUNNER_TEMP ('rc2-vexora-'+[Guid]::NewGuid().ToString('N')))
$sidecarExe=Join-Path $ephemeral.FullName 'VEXORA-0.1.0-Portable.exe'
# Read the already authenticated production bundle as data; no execution.
$env:PYTHONPATH=Join-Path $controller 'packaging'
python -c "import sys; from pathlib import Path; from rc2_build_proof import read_file,extract_sidecar; b=read_file(Path(sys.argv[1]),120000000); data=extract_sidecar(b,sys.argv[2],int(sys.argv[3])); Path(sys.argv[4]).open('xb').write(data)" (Join-Path $dist 'Nexora.exe') $sidecar.sha256 $sidecar.size_bytes $sidecarExe
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Remove-Item Env:PYTHONPATH
$req=Join-Path $ephemeral.FullName 'nexora-pillow.txt'
'pillow==13.0.0 --hash=sha256:9dda0788a9932776a75d8bcc020076edc308ce2508b51f6739a45e3158b3fc42' | Set-Content -Encoding ascii -LiteralPath $req
python -m pip install --only-binary=:all: --no-deps --require-hashes --no-cache-dir -r $req
if ($LASTEXITCODE) { exit $LASTEXITCODE }
if ((node --version).Trim() -cne 'v22.24.0') { throw 'Unexpected Node version' }
python -c "import sys; assert sys.version_info[:3] == (3,13,17)"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
rustup toolchain install 1.101.0 --profile minimal --target x86_64-pc-windows-msvc
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$env:RUSTUP_TOOLCHAIN='1.101.0'
# Exact candidate native denial/browser fixtures, no patched legacy harness.
$pin=Get-Content (Join-Path $controller 'packaging/rc2-source-bundle-pin.json') -Raw | ConvertFrom-Json
$harnessVerifier=Join-Path $controller 'packaging/rc2_verify_checkout_harness.py'
$harnessPins=Join-Path $controller 'packaging/rc2-source-bundle-pin.json'
$reviewPath=Join-Path $controller 'packaging/rc2-reviewed-inputs.json'
function Confirm-ExactHarnesses {
 python $harnessVerifier $candidate $harnessPins $reviewPath
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
Confirm-ExactHarnesses
$env:NEXORA_VEXORA_PATH=$sidecarExe
$env:NEXORA_VEXORA_SHA256=$sidecar.sha256
$native=Join-Path $evidence.FullName 'stable-user-native-report.json'
$lifecycle=Join-Path $evidence.FullName 'native-entitlement-denial.json'
$lease=Join-Path $evidence.FullName 'native-lease-test.log'
$installer=Join-Path $evidence.FullName 'installer-smoke.json'
$health=Join-Path $evidence.FullName 'cloud-health.json'
$attestation=Join-Path $evidence.FullName 'test-attestation.json'
$originalSha=$env:GITHUB_SHA
Push-Location $candidate
try {
 # Fail fast on the immutable installer package before the expensive full QA.
 # All subsequent native/browser/Rust checks remain required before freeze.
 Confirm-ExactHarnesses
 $installerDiagnostics=Join-Path $evidence.FullName 'installer-desktop-diagnostics.json'
 python (Join-Path $controller 'packaging/rc2_run_installer_smoke.py') $candidate $dist $installer $installerDiagnostics
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
 npm --prefix ui ci --no-audit --no-fund
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
 npm --prefix ui run check
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
 npm --prefix ui run build
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
 node --experimental-strip-types --test ui/tests/identity-cosmetics.test.mjs ui/tests/service-monitor.test.mjs ui/tests/manual-sync.test.mjs ui/tests/friendly-actions.test.mjs
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
 npm --prefix cloud ci --no-audit --no-fund
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
 npm --prefix cloud test
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
 node --test cloud/worker/*.test.mjs
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
 cargo test --locked --all-targets
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
 $chrome=Join-Path $env:ProgramFiles 'Google/Chrome/Application/chrome.exe'
 if (-not (Test-Path -LiteralPath $chrome)) { throw 'Disposable hosted Chromium unavailable' }
 $env:NEXORA_CHROMIUM_EXECUTABLE=$chrome
 $env:NEXORA_TEST_CHROMIUM=$chrome
 $env:NEXORA_EXPECT_FRIENDLY_NAV='1'
 Confirm-ExactHarnesses
 foreach($script in @('ui/tests/vexora-entitlement-smoke.mjs','ui/tests/friendly-workspace-smoke.mjs','ui/tests/main-window-status-smoke.mjs','packaging/vexora_embed_test.mjs')) {
   node $script
   if ($LASTEXITCODE) { exit $LASTEXITCODE }
 }
 # Independently exercise accepted synthetic lease + revocation, isolated from the network.
 $keys=@('TEMP','TMP','LOCALAPPDATA','APPDATA','HTTP_PROXY','HTTPS_PROXY','ALL_PROXY','NO_PROXY')
 $saved=@{};foreach($k in $keys){$saved[$k]=[Environment]::GetEnvironmentVariable($k,'Process')}
 $profile=New-Item -ItemType Directory (Join-Path $ephemeral.FullName 'native-lease-test')
 try {
   $env:TEMP=(New-Item -ItemType Directory (Join-Path $profile.FullName 'temp')).FullName
   $env:TMP=$env:TEMP
   $env:LOCALAPPDATA=(New-Item -ItemType Directory (Join-Path $profile.FullName 'local')).FullName
   $env:APPDATA=(New-Item -ItemType Directory (Join-Path $profile.FullName 'roaming')).FullName
   $env:HTTP_PROXY='http://127.0.0.1:1';$env:HTTPS_PROXY='http://127.0.0.1:1';$env:ALL_PROXY='http://127.0.0.1:1';$env:NO_PROXY='localhost,127.0.0.1'
   $log=(& cargo test --offline --locked --bin nexora desktop::vexora::platform::native_entitlement_revokes_test_child -- --ignored --exact --test-threads=1 2>&1 | Out-String)
   $code=$LASTEXITCODE
   if ($code -ne 0 -or $log -notmatch 'running 1 test' -or $log -notmatch '1 passed; 0 failed') { throw 'Exact synthetic native lease fixture must execute and pass once' }
   $log | Set-Content -Encoding utf8 -LiteralPath $lease
 } finally {
   foreach($k in $keys){[Environment]::SetEnvironmentVariable($k,$saved[$k],'Process')}
 }
 # Native harness binds source SHA explicitly. Restore controller identity
 # before invoking trusted controller health/freeze logic.
 Confirm-ExactHarnesses
 $env:GITHUB_SHA=$CandidateSource
 python packaging/vexora_native_smoke.py (Join-Path $dist 'Nexora.exe') $lifecycle --entitlement-denial-only
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
 python packaging/stable_native_user_smoke.py (Join-Path $dist 'Nexora.exe') $native
 if ($LASTEXITCODE) { exit $LASTEXITCODE }
} finally {
 $env:GITHUB_SHA=$originalSha
 Pop-Location
}
node packaging/rc2-cloud-health.mjs $CandidateSource (Join-Path $candidate 'cloud/endpoint.txt') $health
if ($LASTEXITCODE) { exit $LASTEXITCODE }
foreach($name in $names){
 if ((Get-FileHash -LiteralPath (Join-Path $dist $name) -Algorithm SHA256).Hash.ToLowerInvariant() -cne $before[$name]) { throw "Test execution changed exact distribution file: $name" }
}
[ordered]@{source_sha=$CandidateSource; approved_build_controller_sha=$approved.approved_build.controller_sha; approved_build_artifact_id=$approved.approved_build.artifact.id; approved_build_artifact_sha256=$approved.approved_build.artifact.sha256; approved_build_attestation_sha256=$approved.approved_build.attestation_sha256; binary_sha256=$before['Nexora.exe']; installer_sha256=$before['Nexora-Setup.exe']; ui_and_rust=$true; packaged_native_local_denial=$true; native_test_only_accepted_lease_and_revocation=$true; browser_regressions=$true; real_google_authorized_packaged_lifecycle=$false; auth_server_deployed=$false; cloud_desktop_oauth_configured=$receipt.cloud_desktop_oauth_configured} | ConvertTo-Json | Set-Content -Encoding utf8 $attestation
Copy-Item -LiteralPath $sidecarPath -Destination $evidence.FullName
python packaging/rc2_build_proof.py freeze --source $CandidateSource --build-run $BuildRun --source-run $SourceRun --dist $dist --sidecar $sidecarPath --native $native --lifecycle $lifecycle --lease-log $lease --installer $installer --health $health --test-attestation $attestation --output (Join-Path $evidenceRoot.FullName 'unsigned') --proof-output (Join-Path $evidenceRoot.FullName 'unsigned-proof.json')
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Remove-Item -Recurse -Force -LiteralPath $ephemeral.FullName
Remove-Item Env:NEXORA_VEXORA_PATH,Env:NEXORA_VEXORA_SHA256 -ErrorAction SilentlyContinue
