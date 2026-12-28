# Exact RP source contracts/browser/lease only; no rebuilding the distributable.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$controller=(Get-Location).Path
$candidate=Join-Path $controller 'candidate-src'
$bind=Join-Path $controller 'packaging/rc5-native-overlays/rc5_main_qa_binding.py'
$stage=Join-Path $env:RUNNER_TEMP 'nexora-rc5-exact-prior'
if ($env:PRIOR_STAGE -cne $stage -or $env:GITHUB_SHA -cne (git rev-parse HEAD).Trim()) { throw 'Exact source gate identity differs' }
if ($env:GH_TOKEN -or $env:GITHUB_TOKEN -or $env:ACTIONS_RUNTIME_TOKEN -or $env:ACTIONS_ID_TOKEN_REQUEST_TOKEN -or $env:QA_ARTIFACT_TOKEN -or $env:NEXORA_GOOGLE_CLIENT_ID -or $env:NEXORA_GOOGLE_DESKTOP_SECRET -or $env:NEXORA_UPDATE_SIGNING_KEY) {throw 'Credential in source gates'}
if ($env:NEXORA_CLOUD_ENDPOINT -cne 'https://script.google.com/macros/s/rc5-unsigned-qa-offline/exec' -or $env:NEXORA_AI_ENDPOINT -cne 'https://example.invalid/') { throw 'Unexpected non-test endpoint' }
python -B $bind materialize --candidate $candidate
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Push-Location $candidate
try {
  python -B packaging/rc5-main-public-safe-qa.py extract --stage $stage
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  node packaging/verify-release.mjs "$stage/signed" --version 1.0.0-rc.4
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  python -m pip install --no-index --no-deps --require-hashes --no-cache-dir --force-reinstall --find-links "$stage/wheelhouse" -r "$stage/nexora-pillow.txt"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $env:NEXORA_VEXORA_PATH=Join-Path $stage 'VEXORA-0.1.0-Portable.exe'
  $env:NEXORA_VEXORA_SHA256='4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c'
  if ((Get-FileHash -LiteralPath $env:NEXORA_VEXORA_PATH -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:NEXORA_VEXORA_SHA256) {throw 'Prior verified sidecar differs'}
  if ((node --version).Trim() -cne 'v22.24.0' -or (npm --version).Trim() -cne '10.9.9') { throw 'Node/npm mismatch' }
  python -c "import sys; assert sys.version_info[:3] == (3,13,17)"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  rustup toolchain install 1.101.0 --profile minimal --target x86_64-pc-windows-msvc
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $env:RUSTUP_TOOLCHAIN='1.101.0'
  if ((rustc --version) -notmatch '^rustc 1\.101\.0 ') { throw 'Rust mismatch' }
  $metadata=(cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json)
  if ($LASTEXITCODE -ne 0 -or @($metadata.packages | Where-Object {$_.name -ceq 'nexora' -and $_.version -ceq '1.0.0-rc.5'}).Count -ne 1) { throw 'Locked Rust version differs' }
  npm --prefix ui ci --no-audit --no-fund
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  # All dependency acquisition is complete before synthetic test execution.
  npm --prefix cloud ci --ignore-scripts --no-audit --no-fund
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  cargo fetch --locked --target x86_64-pc-windows-msvc
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $env:HTTP_PROXY='http://127.0.0.1:1';$env:HTTPS_PROXY=$env:HTTP_PROXY;$env:ALL_PROXY=$env:HTTP_PROXY;$env:NO_PROXY='localhost,127.0.0.1'
  npm --prefix ui run check
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  node --experimental-strip-types --test ui/tests/*.test.mjs
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  npm --prefix ui run build
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  npm --prefix cloud test
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  node --test cloud/worker/*.test.mjs
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  python -B -m unittest discover -s packaging -p test_stable_release_gate.py -v
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  python -B -m unittest discover -s packaging -p test_stable_upgrade_rehearsal.py -v
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  node --test packaging/verify-rc13-compat.test.mjs packaging/verify-stable-upgrade.test.mjs packaging/verify-rc14-preview-upgrade.test.mjs
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  cargo test --offline --locked --all-targets
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $chrome=Join-Path $env:ProgramFiles 'Google/Chrome/Application/chrome.exe'
  if (-not (Test-Path -LiteralPath $chrome)) {throw 'Hosted Chrome missing'}
  $env:NEXORA_CHROMIUM_EXECUTABLE=$chrome
  $tests=@('achievement-notice-smoke','main-window-status-smoke','navigation-glass-smoke','assistant-layout-smoke','manual-sync-ui-smoke','identity-cosmetics-smoke','owner-admin-smoke','vexora-entitlement-smoke','about-site-smoke','static-identity-smoke','farm-jobs-smoke','friendly-workspace-smoke')
  # Built browser synthetic IPC and test-only lease retain the closed proxy.
  foreach ($n in $tests) { node "ui/tests/$n.mjs"; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE } }
  $keys=@('TEMP','TMP','LOCALAPPDATA','APPDATA')
  $saved=@{};foreach($k in $keys){$saved[$k]=[Environment]::GetEnvironmentVariable($k,'Process')}
  $p=New-Item -ItemType Directory (Join-Path $env:RUNNER_TEMP ('rc5-native-source-lease-'+[Guid]::NewGuid().ToString('N')))
  try {
    $env:TEMP=(New-Item -ItemType Directory (Join-Path $p.FullName 'temp')).FullName
    $env:TMP=$env:TEMP
    $env:LOCALAPPDATA=(New-Item -ItemType Directory (Join-Path $p.FullName 'local')).FullName
    $env:APPDATA=(New-Item -ItemType Directory (Join-Path $p.FullName 'roaming')).FullName
    $log=(& cargo test --offline --locked --bin nexora desktop::vexora::platform::native_entitlement_revokes_test_child -- --ignored --exact --test-threads=1 2>&1 | Out-String)
    $code=$LASTEXITCODE
    if ($code -ne 0 -or $log -notmatch '(?m)^running 1 test\s*$' -or $log -notmatch '1 passed; 0 failed') { throw 'Native test-only lease must pass exactly once' }
  } finally {foreach($k in $keys){[Environment]::SetEnvironmentVariable($k,$saved[$k],'Process')}}
} finally {Pop-Location}
python -B $bind verify --candidate $candidate
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$sourceEvidence=Join-Path $env:RUNNER_TEMP 'rc5-native-source-gates'
if (Test-Path -LiteralPath $sourceEvidence) { throw 'Source evidence destination must be fresh' }
$out=New-Item -ItemType Directory -Path $sourceEvidence
$source=[ordered]@{schema=1;sourceSha='6699a99e25f2aacb98e293d3efe3298ba28c7ed4';sourceTree='72fe591ac4178f3b4308270cb3d1be96ab87e1d1';controllerSha=$env:GITHUB_SHA;ui_and_rust=$true;apps_script_and_worker=$true;release_control_contracts=$true;browser_regressions=$tests;native_test_only_accepted_lease_and_revocation=$true;real_google=$false;production_deployed=$false}
$source | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $out.FullName 'source-gates.json') -Encoding utf8
$log | Set-Content -LiteralPath (Join-Path $out.FullName 'native-lease-test.log') -Encoding utf8
