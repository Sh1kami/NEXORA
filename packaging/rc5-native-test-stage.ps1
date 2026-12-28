# Exact credential-free actual-package native stage. Local proposal only.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$env:PYTHONDONTWRITEBYTECODE='1'
$controller=(Get-Location).Path
$candidateSource='6699a99e25f2aacb98e293d3efe3298ba28c7ed4'
$candidateTree='72fe591ac4178f3b4308270cb3d1be96ab87e1d1'
$candidate=Join-Path $controller 'candidate-src'
$package=Join-Path $controller 'build-transfer/package'
$evidenceRoot=Join-Path $controller 'frozen-transfer/evidence'
$bind=Join-Path $controller 'packaging/rc5-native-overlays/rc5_main_qa_binding.py'
if ($env:GITHUB_SHA -cne (git -C $controller rev-parse HEAD).Trim()) { throw 'True controller HEAD differs' }
if ($env:PRIOR_STAGE -cne (Join-Path $env:RUNNER_TEMP 'nexora-rc5-exact-prior')) { throw 'Unexpected frozen prior path' }
if ($env:GH_TOKEN -or $env:GITHUB_TOKEN -or $env:ACTIONS_RUNTIME_TOKEN -or $env:ACTIONS_ID_TOKEN_REQUEST_TOKEN -or $env:QA_ARTIFACT_TOKEN -or $env:NEXORA_GOOGLE_CLIENT_ID -or $env:NEXORA_GOOGLE_DESKTOP_SECRET -or $env:NEXORA_UPDATE_SIGNING_KEY) { throw 'Unexpected native-stage credential' }
if ($env:NEXORA_CLOUD_ENDPOINT -cne 'https://script.google.com/macros/s/rc5-unsigned-qa-offline/exec' -or $env:NEXORA_AI_ENDPOINT -cne 'https://example.invalid/') { throw 'Unexpected non-test endpoint' }
python -B $bind verify --candidate $candidate
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
# Strict exact input map checks before prior/candidate process launch.
function Assert-ExactFiles {
  param([string]$Root,[System.Collections.IDictionary]$Expected,[string]$Label)
  $rootItem=Get-Item -LiteralPath $Root
  if (-not $rootItem.PSIsContainer -or ($rootItem.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Invalid $Label root" }
  $items=@(Get-ChildItem -LiteralPath $Root -Force)
  if ($items.Count -ne $Expected.Count -or @(Compare-Object @($Expected.Keys) @($items.Name) -CaseSensitive).Count -ne 0) { throw "Unexpected $Label file inventory" }
  foreach ($item in $items) {
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Unsafe $Label input" }
    $pin=$Expected[$item.Name]
    if ($item.Length -ne $pin.size -or (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $pin.sha256) { throw "Exact $Label file differs: $($item.Name)" }
  }
}
function Assert-ExactProperties {
  param([object]$Object,[string[]]$Names,[string]$Label)
  if ($null -eq $Object) { throw "Missing $Label" }
  $properties=@($Object.PSObject.Properties)
  if ($properties.Count -ne $Names.Count -or @(Compare-Object @($Names) @($properties.Name) -CaseSensitive).Count -ne 0) { throw "Unexpected $Label fields" }
}
function Assert-TrueFields {
  param([object]$Object,[string[]]$Names,[string]$Label)
  Assert-ExactProperties -Object $Object -Names $Names -Label $Label
  foreach ($name in $Names) {
    $value=$Object.PSObject.Properties[$name].Value
    if ($value -isnot [bool] -or -not $value) { throw "Failed $Label field: $name" }
  }
}

$expectedPrior=[ordered]@{
  'Nexora-Setup.exe'=@{size=134226599;sha256='bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e'}
  'Nexora.exe'=@{size=80678912;sha256='a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8'}
  'SHA256SUMS.sig'=@{size=89;sha256='cc14a4877e66e3e739c6039d0a2397332f2e9e21c49ae6efb3658d93ee446fad'}
  'SHA256SUMS.txt'=@{size=496;sha256='a30403cd23db033fd64debbca97374b2384989b35f3e00e13f8b7cddb5498bc9'}
  'update-manifest.json'=@{size=605;sha256='68aad84780f3aaaf06b4b98d5bd23b7ab31f390c5a9e352c2c452f6dc7a8c3a7'}
  'update-manifest.sig'=@{size=89;sha256='d89148ed70928fa378cc2d744a053c52c32a7727bee6ba82bf2b4eba3f14f88e'}
  'update-recovery.exe'=@{size=15457792;sha256='3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56'}
  'update.exe'=@{size=15457792;sha256='3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56'}
}
$expectedCandidate=[ordered]@{
  'NEXORA-Portable-1.0.0-rc.5.zip'=@{size=79751357;sha256='2b3bfe8bee1f6ce5e3723017acad617462b557a75072e3f8d42ca73a87072955'}
  'Nexora-Setup.exe'=@{size=134352692;sha256='89a01fa0925a798601aedff276af0a06086ac00589dd7b12090aeefc32aacd9b'}
  'Nexora.exe'=@{size=80775168;sha256='1a7e6d0bab97a5d1e93ef72965255e4daa420a2e8fe78f7abd8ce09373f664f7'}
  'update-recovery.exe'=@{size=15457280;sha256='cfa42c479f7204214ca0d52ca485b1183c26b181bb1a381f5399ceec88d61bb4'}
  'update.exe'=@{size=15457280;sha256='cfa42c479f7204214ca0d52ca485b1183c26b181bb1a381f5399ceec88d61bb4'}
}
Assert-ExactFiles -Root "$env:PRIOR_STAGE/signed" -Expected $expectedPrior -Label 'signed RC4 predecessor'
Assert-ExactFiles -Root $package -Expected $expectedCandidate -Label 'unsigned RC5 candidate'
# Independently verify the detached signed predecessor metadata with the
# historical public key, not a signing key, before any native process runs.
node (Join-Path $candidate 'packaging/verify-release.mjs') "$env:PRIOR_STAGE/signed" --version 1.0.0-rc.4
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if (Test-Path -LiteralPath (Join-Path $controller 'frozen-transfer')) { throw 'Evidence destination must be fresh' }
New-Item -ItemType Directory -Path (Join-Path $controller 'frozen-transfer') | Out-Null
Push-Location $candidate
try {
  # Credentials should never reach the test process; fail instead of clearing them silently.
  if ($env:ACTIONS_RUNTIME_TOKEN -or $env:ACTIONS_ID_TOKEN_REQUEST_TOKEN -or $env:GH_TOKEN -or $env:GITHUB_TOKEN -or $env:QA_ARTIFACT_TOKEN -or $env:NEXORA_GOOGLE_CLIENT_ID -or $env:NEXORA_GOOGLE_DESKTOP_SECRET -or $env:NEXORA_UPDATE_SIGNING_KEY) { throw 'Unexpected native-stage credential' }
  $env:HTTP_PROXY='http://127.0.0.1:1';$env:HTTPS_PROXY=$env:HTTP_PROXY;$env:ALL_PROXY=$env:HTTP_PROXY;$env:NO_PROXY='localhost,127.0.0.1'
  $out=New-Item -ItemType Directory -Path $evidenceRoot
  python -B packaging/rc5-main-installer-smoke.py "$PWD" "$package" "$env:PRIOR_STAGE/signed" "$($out.FullName)/installer-smoke.json" "$($out.FullName)/installer-diagnostics.json"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $r=Get-Content "$($out.FullName)/installer-smoke.json" -Raw|ConvertFrom-Json
  if ($r.installed_upgrade -ne 'passed' -or $r.portable_upgrade -ne 'passed' -or $r.sqlite_schema -ne 21 -or $r.legacy_migration_and_backup -ne 'passed') { throw 'Actual RC4 to RC5 migration evidence missing' }
  if ($r.widgetGeometryPair.allPassed -ne $true -or $r.widgetGeometryPair.cases.prior.supportedZoomPassed -ne $true -or $r.widgetGeometryPair.cases.candidate.supportedZoomPassed -ne $true -or $r.originalExternalProbes.Count -ne 2 -or $r.priorOriginalExternalProbes.Count -ne 2 -or $r.priorOriginalSequence.schema -ne 21 -or $r.priorOriginalSequence.binarySha256 -cne 'a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8') { throw 'Same-host prior/candidate widget geometry proof missing' }
  if ($r.widgetGeometryPair.cases.prior.binarySha256 -cne 'a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8' -or $r.widgetGeometryPair.cases.candidate.binarySha256 -cne (Get-FileHash "$package/Nexora.exe" -Algorithm SHA256).Hash.ToLowerInvariant() -or $r.widgetGeometryPair.cases.prior.externalProbe.outcome -cne $r.widgetGeometryPair.cases.candidate.externalProbe.outcome) { throw 'Paired geometry binary or outcome mismatch' }
  for ($i=0;$i -lt 2;$i++){
    $p=$r.priorOriginalExternalProbes[$i];$c=$r.originalExternalProbes[$i]
    if ($p.context -cne $c.context -or $p.probe.outcome -cne $c.probe.outcome -or $p.probe.finalOutcome -cne $c.probe.finalOutcome -or $p.probe.samples.Count -ne 5 -or $c.probe.samples.Count -ne 5) { throw 'Exact same-context original widget sequence proof missing' }
  }
  python -B packaging/rc5-main-public-safe-qa.py migration --stage "$env:PRIOR_STAGE" --candidate "$package/Nexora.exe" --report "$($out.FullName)/rc4-copy-probe.json"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  python -B packaging/rc5-main-native-user-smoke.py "$package/Nexora.exe" "$($out.FullName)/stable-user-native-report.json"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $copy=Get-Content "$($out.FullName)/rc4-copy-probe.json" -Raw | ConvertFrom-Json
  if ($copy.prior_version -cne '1.0.0-rc.4' -or $copy.candidate_version -cne '1.0.0-rc.5' -or $copy.actual_prior_probe -ne $true -or $copy.actual_unsigned_candidate_probe -ne $true -or $copy.source_db_and_media_untouched -ne $true -or $copy.signed_apply_verified -ne $false -or $copy.candidate -cne (Get-FileHash "$package/Nexora.exe" -Algorithm SHA256).Hash.ToLowerInvariant()) { throw 'Actual prior/candidate versioned copy proof differs' }
  foreach($bin in @('update.exe','update-recovery.exe')){
    if ($copy.updater_versions.prior.$bin -cne '1.0.0-rc.4' -or $copy.updater_versions.candidate.$bin -cne '1.0.0-rc.5') { throw 'Actual versioned updater status differs' }
  }
  $native=Get-Content "$($out.FullName)/stable-user-native-report.json" -Raw|ConvertFrom-Json
  if ($native.allPassed -ne $true -or $native.sourceSha -cne $candidateSource -or $native.sourceTree -cne $candidateTree -or $native.controllerSha -cne $env:GITHUB_SHA -or $native.binarySha256 -cne (Get-FileHash "$package/Nexora.exe" -Algorithm SHA256).Hash.ToLowerInvariant()) { throw 'Native source proof incomplete' }
  $navAlpha=Get-Content "$($out.FullName)/native-navigation-alpha.json" -Raw|ConvertFrom-Json
  if ($navAlpha.sourceSha -cne $candidateSource -or $navAlpha.sourceTree -cne $candidateTree -or $navAlpha.controllerSha -cne $env:GITHUB_SHA -or $navAlpha.appVersion -cne '1.0.0-rc.5' -or $navAlpha.buildRevision -cne $candidateSource.Substring(0,12) -or $navAlpha.windowAlpha -ne 0.65 -or $navAlpha.bottom.selector -cne '.bottom-nav' -or $navAlpha.sidebar.selector -cne '.sidebar') { throw 'Native navigation raster provenance mismatch' }
  foreach ($surface in @($navAlpha.bottom,$navAlpha.sidebar)) {
    if ($surface.alpha.Count -ne 9 -or @($surface.alpha|Where-Object {$_ -lt 160 -or $_ -ge 224}).Count -ne 0 -or $surface.opticalHost -ne $false -or $surface.backdropFilter -cne 'none') { throw 'Native navigation raster alpha proof incomplete' }
  }
  python -B packaging/vexora_native_smoke.py "$package/Nexora.exe" "$($out.FullName)/vexora-denial.json" --entitlement-denial-only
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $v=Get-Content "$($out.FullName)/vexora-denial.json" -Raw|ConvertFrom-Json
  Assert-ExactProperties -Object $v -Names @('desktopMode','explorerTrayPresent','bundled','standaloneHandoffRequested','checks') -Label 'VEXORA denial report'
  if ($v.desktopMode -cne 'hosted-interactive-default' -or $v.explorerTrayPresent -isnot [bool] -or -not $v.explorerTrayPresent -or $v.bundled -isnot [bool] -or -not $v.bundled -or $v.standaloneHandoffRequested -isnot [bool] -or $v.standaloneHandoffRequested) { throw 'Native local-only VEXORA scope differs' }
  Assert-ExactProperties -Object $v.checks -Names @('fresh-nexora-startup','entitlement-denied-local') -Label 'VEXORA denial scopes'
  Assert-TrueFields -Object $v.checks.'fresh-nexora-startup' -Names @('normalWindowAndExit') -Label 'VEXORA fresh startup'
  Assert-TrueFields -Object $v.checks.'entitlement-denied-local' -Names @('localProfileDenied','directLaunchDenied','noSidecarMaterialized','ledgerPreserved','noSeparateNativeWindow','freshWebviewProfile') -Label 'VEXORA entitlement denial'
  # Exact disposable local purge/relaunch, independent of real Google and user data.
  # Scripts are byte-authenticated overlays from the private source proposal.
  python -B packaging/reset_native_smoke.py "$package/Nexora.exe" "$($out.FullName)/reset-native.json"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $reset=Get-Content "$($out.FullName)/reset-native.json" -Raw|ConvertFrom-Json
  Assert-ExactProperties -Object $reset -Names @('candidateSha256','checks','passed','desktopMode','explorerTrayPresent') -Label 'reset native proof'
  if ($reset.passed -isnot [bool] -or -not $reset.passed -or $reset.candidateSha256 -cne $native.binarySha256 -or $reset.desktopMode -cne 'hosted-interactive-default' -or $reset.explorerTrayPresent -isnot [bool] -or -not $reset.explorerTrayPresent) { throw 'Exact packaged reset evidence missing' }
  $resetChecks=@('unconfirmedAndCancelledPreserved','priorProcessExitedCleanly','automaticDistinctReplacement','freshOnboardingRendered','onlyExplicitSyntheticLocalDataPurged','replacementExitedCleanly','noFixtureProcessLeak')
  Assert-TrueFields -Object $reset.checks -Names $resetChecks -Label 'reset/relaunch lifecycle'
  python -B packaging/rc5-main-public-safe-qa.py achievement --stage "$env:PRIOR_STAGE" --candidate "$package/Nexora.exe" --report "$($out.FullName)/achievement-native.json"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  $a=Get-Content "$($out.FullName)/achievement-native.json" -Raw|ConvertFrom-Json
  foreach($name in @('actualLocalUnlock','separateTopmostNoActivateWindow','ownedForegroundUnchanged','nativeMouseActivateRejected','timeout','noDuplicateRecross','durableUnlock','sqliteIntegrity')){
    if ($a.checks.$name -ne $true) { throw "Missing achievement native gate: $name" }
  }
  if ($a.sourceSha -cne $candidateSource -or $a.sourceTree -cne $candidateTree -or $a.controllerSha -cne $env:GITHUB_SHA -or $a.binarySha256 -cne $native.binarySha256) { throw 'Achievement source proof mismatch' }
  Copy-Item "$env:PRIOR_STAGE/exact-prior-proof.json" "$($out.FullName)/exact-prior-proof.json"
  Assert-ExactFiles -Root "$env:PRIOR_STAGE/signed" -Expected $expectedPrior -Label 'signed RC4 predecessor after native QA'
  Assert-ExactFiles -Root $package -Expected $expectedCandidate -Label 'unsigned RC5 candidate after native QA'
  $hashes=[ordered]@{}
  foreach($f in @('Nexora.exe','update.exe','update-recovery.exe','Nexora-Setup.exe','NEXORA-Portable-1.0.0-rc.5.zip')){
    $file=Get-Item -LiteralPath "$package/$f";$hashes[$f]=@{size=$file.Length;sha256=(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
  }
  if ($hashes['Nexora.exe'].size -gt 120000000 -or $hashes['update.exe'].sha256 -cne $hashes['update-recovery.exe'].sha256) { throw 'Update limit or companion mismatch' }
  # Inno Setup reserves space in VERSIONINFO string fields. The exact
  # released RC4 PE retains its exact semantic version with bounded ASCII padding.
  # Normalize only literal trailing spaces, not any other suffix.
  $peVersions=[ordered]@{}
  foreach($case in @(@{label='prior';path="$env:PRIOR_STAGE/signed/Nexora-Setup.exe";expected='1.0.0-rc.4'},@{label='candidate';path="$package/Nexora-Setup.exe";expected='1.0.0-rc.5'})){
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
  if ($peVersions.prior.setup_sha256 -cne 'bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e' -or $peVersions.prior.installed_binary_sha256 -cne 'a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8' -or $peVersions.candidate.setup_sha256 -cne $hashes['Nexora-Setup.exe'].sha256 -or $peVersions.candidate.installed_binary_sha256 -cne $hashes['Nexora.exe'].sha256) { throw 'Installer version proof binary identity differs' }
} finally { Pop-Location }
# No success proof until actual package/receipt, source/controller/harness bytes,
# precise evidence allowlist and cross-links have been verified after runtime.
python -B $bind finalize --candidate $candidate
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
