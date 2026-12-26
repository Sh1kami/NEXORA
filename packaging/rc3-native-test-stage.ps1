# Exact credential-free actual-package native stage. Local proposal only.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$env:PYTHONDONTWRITEBYTECODE='1'
$controller=(Get-Location).Path
$candidateSource='7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf'
$candidateTree='c4cc1868642b58714f6478b0fd4c55e48a771880'
$candidate=Join-Path $controller 'candidate-src'
$package=Join-Path $controller 'build-transfer/package'
$evidenceRoot=Join-Path $controller 'frozen-transfer/evidence'
$bind=Join-Path $controller 'packaging/rc3-native-overlays/rc3_main_qa_binding.py'
if ($env:GITHUB_SHA -cne (git -C $controller rev-parse HEAD).Trim()) { throw 'True controller HEAD differs' }
if ($env:PRIOR_STAGE -cne (Join-Path $env:RUNNER_TEMP 'nexora-rc3-exact-prior')) { throw 'Unexpected frozen prior path' }
python -B $bind verify --candidate $candidate
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
# Static exact prior identity and signature verification before any prior process runs.
$prior=@{'Nexora.exe'='9a4190e98e68824d3726f8ad58eec27d981467ae8ea74799b48143b3d0b01744';'update.exe'='e6975e3bdf55293baad85aa71b22312e7b2de58d80e16b32291bc895ec9211f0';'update-recovery.exe'='e6975e3bdf55293baad85aa71b22312e7b2de58d80e16b32291bc895ec9211f0';'Nexora-Setup.exe'='14d4248d2d48e22398712c7abfdf5c3e048bcdbb3ede9e8e3a310de633edb4c5'}
foreach ($name in $prior.Keys) { if ((Get-FileHash -LiteralPath "$env:PRIOR_STAGE/signed/$name" -Algorithm SHA256).Hash.ToLowerInvariant() -cne $prior[$name]) { throw 'Exact signed RC2 prior differs' } }
node (Join-Path $candidate 'packaging/verify-release.mjs') "$env:PRIOR_STAGE/signed" --version 1.0.0-rc.2
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if (Test-Path -LiteralPath $evidenceRoot) { throw 'Evidence destination must be fresh' }
New-Item -ItemType Directory -Path (Join-Path $controller 'frozen-transfer') | Out-Null
Push-Location $candidate
try {
  # Credentials should never reach the test process; fail instead of clearing them silently.
  if ($env:ACTIONS_RUNTIME_TOKEN -or $env:ACTIONS_ID_TOKEN_REQUEST_TOKEN -or $env:GH_TOKEN -or $env:GITHUB_TOKEN -or $env:QA_ARTIFACT_TOKEN -or $env:NEXORA_GOOGLE_CLIENT_ID -or $env:NEXORA_GOOGLE_DESKTOP_SECRET -or $env:NEXORA_UPDATE_SIGNING_KEY) { throw 'Unexpected native-stage credential' }
  $env:HTTP_PROXY='http://127.0.0.1:1';$env:HTTPS_PROXY=$env:HTTP_PROXY;$env:ALL_PROXY=$env:HTTP_PROXY;$env:NO_PROXY='localhost,127.0.0.1'
  $out=New-Item -ItemType Directory -Path $evidenceRoot
  python -B packaging/rc3-main-installer-smoke.py "$PWD" "$package" "$env:PRIOR_STAGE/signed" "$($out.FullName)/installer-smoke.json" "$($out.FullName)/installer-diagnostics.json"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $r=Get-Content "$($out.FullName)/installer-smoke.json" -Raw|ConvertFrom-Json
  if ($r.installed_upgrade -ne 'passed' -or $r.portable_upgrade -ne 'passed' -or $r.sqlite_schema -ne 21 -or $r.legacy_migration_and_backup -ne 'passed') { throw 'Actual RC2 to RC3 migration evidence missing' }
  if ($r.widgetGeometryPair.allPassed -ne $true -or $r.widgetGeometryPair.cases.prior.supportedZoomPassed -ne $true -or $r.widgetGeometryPair.cases.candidate.supportedZoomPassed -ne $true -or $r.originalExternalProbes.Count -ne 2 -or $r.priorOriginalExternalProbes.Count -ne 2 -or $r.priorOriginalSequence.schema -ne 21 -or $r.priorOriginalSequence.binarySha256 -cne '9a4190e98e68824d3726f8ad58eec27d981467ae8ea74799b48143b3d0b01744') { throw 'Same-host prior/candidate widget geometry proof missing' }
  if ($r.widgetGeometryPair.cases.prior.binarySha256 -cne '9a4190e98e68824d3726f8ad58eec27d981467ae8ea74799b48143b3d0b01744' -or $r.widgetGeometryPair.cases.candidate.binarySha256 -cne (Get-FileHash "$package/Nexora.exe" -Algorithm SHA256).Hash.ToLowerInvariant() -or $r.widgetGeometryPair.cases.prior.externalProbe.outcome -cne $r.widgetGeometryPair.cases.candidate.externalProbe.outcome) { throw 'Paired geometry binary or outcome mismatch' }
  for ($i=0;$i -lt 2;$i++){
    $p=$r.priorOriginalExternalProbes[$i];$c=$r.originalExternalProbes[$i]
    if ($p.context -cne $c.context -or $p.probe.outcome -cne $c.probe.outcome -or $p.probe.finalOutcome -cne $c.probe.finalOutcome -or $p.probe.samples.Count -ne 5 -or $c.probe.samples.Count -ne 5) { throw 'Exact same-context original widget sequence proof missing' }
  }
  python -B packaging/rc3-main-public-safe-qa.py migration --stage "$env:PRIOR_STAGE" --candidate "$package/Nexora.exe" --report "$($out.FullName)/rc2-copy-probe.json"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  python -B packaging/rc3-main-native-user-smoke.py "$package/Nexora.exe" "$($out.FullName)/stable-user-native-report.json"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $copy=Get-Content "$($out.FullName)/rc2-copy-probe.json" -Raw | ConvertFrom-Json
  if ($copy.prior_version -cne '1.0.0-rc.2' -or $copy.candidate_version -cne '1.0.0-rc.3' -or $copy.actual_prior_probe -ne $true -or $copy.actual_unsigned_candidate_probe -ne $true -or $copy.source_db_and_media_untouched -ne $true -or $copy.signed_apply_verified -ne $false -or $copy.candidate -cne (Get-FileHash "$package/Nexora.exe" -Algorithm SHA256).Hash.ToLowerInvariant()) { throw 'Actual prior/candidate versioned copy proof differs' }
  foreach($bin in @('update.exe','update-recovery.exe')){
    if ($copy.updater_versions.prior.$bin -cne '1.0.0-rc.2' -or $copy.updater_versions.candidate.$bin -cne '1.0.0-rc.3') { throw 'Actual versioned updater status differs' }
  }
  $native=Get-Content "$($out.FullName)/stable-user-native-report.json" -Raw|ConvertFrom-Json
  if ($native.allPassed -ne $true -or $native.sourceSha -cne $candidateSource -or $native.sourceTree -cne $candidateTree -or $native.controllerSha -cne $env:GITHUB_SHA -or $native.binarySha256 -cne (Get-FileHash "$package/Nexora.exe" -Algorithm SHA256).Hash.ToLowerInvariant()) { throw 'Native source proof incomplete' }
  $navAlpha=Get-Content "$($out.FullName)/native-navigation-alpha.json" -Raw|ConvertFrom-Json
  if ($navAlpha.sourceSha -cne $candidateSource -or $navAlpha.sourceTree -cne $candidateTree -or $navAlpha.controllerSha -cne $env:GITHUB_SHA -or $navAlpha.appVersion -cne '1.0.0-rc.3' -or $navAlpha.buildRevision -cne $candidateSource.Substring(0,12) -or $navAlpha.windowAlpha -ne 0.65 -or $navAlpha.bottom.selector -cne '.bottom-nav' -or $navAlpha.sidebar.selector -cne '.sidebar') { throw 'Native navigation raster provenance mismatch' }
  foreach ($surface in @($navAlpha.bottom,$navAlpha.sidebar)) {
    if ($surface.alpha.Count -ne 9 -or @($surface.alpha|Where-Object {$_ -lt 160 -or $_ -ge 224}).Count -ne 0 -or $surface.opticalHost -ne $false -or $surface.backdropFilter -cne 'none') { throw 'Native navigation raster alpha proof incomplete' }
  }
  python -B packaging/vexora_native_smoke.py "$package/Nexora.exe" "$($out.FullName)/vexora-denial.json" --entitlement-denial-only
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $v=Get-Content "$($out.FullName)/vexora-denial.json" -Raw|ConvertFrom-Json
  $d=$v.checks.'entitlement-denied-local'
  if ($v.bundled -ne $true -or $d.localProfileDenied -ne $true -or $d.directLaunchDenied -ne $true -or $d.noSidecarMaterialized -ne $true -or $d.ledgerPreserved -ne $true) { throw 'Native local-only VEXORA evidence missing' }
  python -B packaging/rc3-main-public-safe-qa.py achievement --stage "$env:PRIOR_STAGE" --candidate "$package/Nexora.exe" --report "$($out.FullName)/achievement-native.json"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $a=Get-Content "$($out.FullName)/achievement-native.json" -Raw|ConvertFrom-Json
  foreach($name in @('actualLocalUnlock','separateTopmostNoActivateWindow','ownedForegroundUnchanged','nativeMouseActivateRejected','timeout','noDuplicateRecross','durableUnlock','sqliteIntegrity')){
    if ($a.checks.$name -ne $true) { throw "Missing achievement native gate: $name" }
  }
  if ($a.sourceSha -cne $candidateSource -or $a.sourceTree -cne $candidateTree -or $a.controllerSha -cne $env:GITHUB_SHA -or $a.binarySha256 -cne $native.binarySha256) { throw 'Achievement source proof mismatch' }
  Copy-Item "$env:PRIOR_STAGE/exact-prior-proof.json" "$($out.FullName)/exact-prior-proof.json"
  $hashes=[ordered]@{}
  foreach($f in @('Nexora.exe','update.exe','update-recovery.exe','Nexora-Setup.exe','NEXORA-Portable-1.0.0-rc.3.zip')){
    $file=Get-Item -LiteralPath "$package/$f";$hashes[$f]=@{size=$file.Length;sha256=(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
  }
  if ($hashes['Nexora.exe'].size -gt 120000000 -or $hashes['update.exe'].sha256 -cne $hashes['update-recovery.exe'].sha256) { throw 'Update limit or companion mismatch' }
  # Inno Setup reserves space in VERSIONINFO string fields. The exact
  # released RC2 PE has ProductVersion "1.0.0-rc.2" + 40 ASCII spaces.
  # Normalize only literal trailing spaces, not any other suffix.
  $peVersions=[ordered]@{}
  foreach($case in @(@{label='prior';path="$env:PRIOR_STAGE/signed/Nexora-Setup.exe";expected='1.0.0-rc.2'},@{label='candidate';path="$package/Nexora-Setup.exe";expected='1.0.0-rc.3'})){
    $info=(Get-Item -LiteralPath $case.path).VersionInfo
    $raw=$info.ProductVersion
    $numericFile="$($info.FileMajorPart).$($info.FileMinorPart).$($info.FileBuildPart).$($info.FilePrivatePart)"
    $numericProduct="$($info.ProductMajorPart).$($info.ProductMinorPart).$($info.ProductBuildPart).$($info.ProductPrivatePart)"
    $matched=$null -ne $raw -and $raw.Length -le 64 -and $raw -cmatch ('\A'+[regex]::Escape($case.expected)+'[ ]*\z')
    $entry=[ordered]@{semantic=if ($matched) {$case.expected} else {$null};raw_length=if ($null -ne $raw) {$raw.Length} else {0};trailing_ascii_spaces=if ($matched) {$raw.Length-$case.expected.Length} else {$null};numeric_file=$numericFile;numeric_product=$numericProduct;setup_sha256=(Get-FileHash -LiteralPath $case.path -Algorithm SHA256).Hash.ToLowerInvariant();installed_display_version=$r.installerVersionPair.($case.label).displayVersion;installed_binary_sha256=$r.installerVersionPair.($case.label).installedBinarySha256;registry_views=$r.installerVersionPair.($case.label).registryViews}
    $peVersions[$case.label]=$entry
    $peVersions | ConvertTo-Json -Depth 8 | Set-Content "$($out.FullName)/installer-pe-version.json" -Encoding utf8
    if (-not $matched -or $numericFile -cne '1.0.0.0' -or $numericProduct -cne '1.0.0.0' -or $entry.installed_display_version -cne $case.expected -or $entry.setup_sha256 -cne $r.installerVersionPair.($case.label).setupSha256 -or @($entry.registry_views).Count -lt 1) { throw 'Actual installer semantic, numeric or installed version differs' }
  }
  if ($peVersions.prior.setup_sha256 -cne '14d4248d2d48e22398712c7abfdf5c3e048bcdbb3ede9e8e3a310de633edb4c5' -or $peVersions.prior.installed_binary_sha256 -cne '9a4190e98e68824d3726f8ad58eec27d981467ae8ea74799b48143b3d0b01744' -or $peVersions.candidate.setup_sha256 -cne $hashes['Nexora-Setup.exe'].sha256 -or $peVersions.candidate.installed_binary_sha256 -cne $hashes['Nexora.exe'].sha256) { throw 'Installer version proof binary identity differs' }
} finally { Pop-Location }
# No success proof until actual package/receipt, source/controller/harness bytes,
# precise evidence allowlist and cross-links have been verified after runtime.
python -B $bind finalize --candidate $candidate
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
