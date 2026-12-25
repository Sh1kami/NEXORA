# NEXORA 1.0.0 isolated real-Google QA only. No installation, update, or production profile.
[CmdletBinding()]
param([string]$ResumeSession)
$ErrorActionPreference = 'Stop'
$sourceExpected = 'edd9d6c69e2b3da0b4ea6eae4802e916dbd62af6'
$treeExpected = 'b4d9fc726ffa8cb6064782a5438477956b4e63c5'
$overlayExpected = '41148f643c176e5ebb38b5f1cec063f742091082e61f6da65efef01a067f9458'
$marker = 'NEXORA-STABLE-GOOGLE-QA-100-V1'
$artifactName = 'Nexora-Google-V1-QA.exe'
$artifact = Join-Path $PSScriptRoot $artifactName
$proofPath = Join-Path $PSScriptRoot 'qa-build-proof.json'

function Read-RegularFile([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Unexpected QA file or link.'
    }
    return $item
}
function Read-RegularDirectory([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Unexpected QA directory or link.'
    }
    return $item
}
$binary = Read-RegularFile $artifact
$proofItem = Read-RegularFile $proofPath
if ($proofItem.Length -gt 16000) { throw 'Invalid QA build proof.' }
$proof = Get-Content -LiteralPath $proofPath -Raw | ConvertFrom-Json
if ($proof.kind -cne 'isolated-google-qa-not-a-release' -or $proof.qa_schema -ne 2 -or
    $proof.version -cne '1.0.0' -or $proof.pe_resource_version -cne '1.0.0' -or $proof.qa_generation -cne 'stable-100' -or
    $proof.refused_direct_launch -ne $true -or $proof.signed_release -ne $false -or $proof.real_google_signin_verified -ne $false -or
    $proof.source_sha -cne $sourceExpected -or
    $proof.source_tree -cne $treeExpected -or $proof.overlay_sha256 -cne $overlayExpected -or
    $proof.isolation_unit_tests -ne $true -or $proof.drive_readback_mock_tests -ne $true -or $proof.sync_catchup_tests -ne $true -or $proof.native_close_reopen_fixture -ne $true -or
    $proof.exe_sha256 -cnotmatch '^[a-f0-9]{64}$' -or $proof.exe_size -ne $binary.Length -or
    $binary.Length -le 0 -or $binary.Length -gt 120000000 -or
    (Get-FileHash -LiteralPath $artifact -Algorithm SHA256).Hash.ToLowerInvariant() -cne $proof.exe_sha256) {
    throw 'QA executable does not match the verified source/overlay/build proof.'
}
Write-Host 'NEXORA 1.0.0 GOOGLE QA (NOT A RELEASE)' -ForegroundColor Yellow
Write-Host 'This isolated session uses the test sheet and QA-only Google Drive file names.'
Write-Host 'Previously saved 0.6 QA test profile may be restored through QA Drive; old local sessions remain untouched.'
Write-Host 'Do not install it, replace NEXORA, import real backups, or revoke the Google app permission.'
if ((Read-Host 'Type QA to continue') -cne 'QA') { throw 'QA launch cancelled.' }

$local = [Environment]::GetFolderPath([Environment+SpecialFolder]::LocalApplicationData)
if (-not $local -or -not [IO.Path]::IsPathRooted($local)) { throw 'Local app-data folder unavailable.' }
$localItem = Read-RegularDirectory $local
$drive = [IO.DriveInfo]::new([IO.Path]::GetPathRoot($localItem.FullName))
if ($drive.DriveType -ne [IO.DriveType]::Fixed) { throw 'QA must use a local fixed drive.' }
$base = Join-Path $localItem.FullName 'NEXORA-Stable-Google-QA-100'
if (-not (Test-Path -LiteralPath $base)) { New-Item -ItemType Directory -Path $base | Out-Null }
$base = (Read-RegularDirectory $base).FullName
if ($ResumeSession) {
    if ($ResumeSession -cnotmatch '^[a-f0-9]{32}$') { throw 'Invalid QA session ID; no arbitrary folders allowed.' }
    $id = $ResumeSession
    $session = (Read-RegularDirectory (Join-Path $base ('session-' + $id))).FullName
    $oldMarker = Read-RegularFile (Join-Path $session '.nexora-google-qa')
    if ($oldMarker.Length -gt 80 -or (Get-Content -LiteralPath $oldMarker.FullName -Raw).TrimEnd() -cne $marker) {
        throw 'Not a launcher-created QA session.'
    }
    $oldProof = Read-RegularFile (Join-Path $session 'qa-build-proof.json')
    if ((Get-FileHash -LiteralPath $oldProof.FullName).Hash -ne (Get-FileHash -LiteralPath $proofPath).Hash) {
        throw 'Use the same original QA artifact to resume. Start a fresh session for another build.'
    }
} else {
    $id = [Guid]::NewGuid().ToString('N')
    $session = Join-Path $base ('session-' + $id)
    if (Test-Path -LiteralPath $session) { throw 'QA session already exists.' }
    New-Item -ItemType Directory -Path $session | Out-Null
    $session = (Read-RegularDirectory $session).FullName
    Copy-Item -LiteralPath $artifact -Destination (Join-Path $session $artifactName)
    Copy-Item -LiteralPath $proofPath -Destination (Join-Path $session 'qa-build-proof.json')
    foreach ($name in @('appdata','roaming','webview')) { New-Item -ItemType Directory -Path (Join-Path $session $name) | Out-Null }
    [IO.File]::WriteAllText((Join-Path $session '.nexora-google-qa'),$marker,[Text.Encoding]::ASCII)
}
$sessionBinary = Read-RegularFile (Join-Path $session $artifactName)
if ((Get-FileHash -LiteralPath $sessionBinary.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $proof.exe_sha256) {
    throw 'QA session executable changed.'
}
foreach ($forbidden in @('nexora-data','nexora-installed','update.exe','update-recovery.exe','.nexora-update\transaction.json')) {
    if (Test-Path -LiteralPath (Join-Path $session $forbidden)) { throw 'Existing installation/update data found; QA refused.' }
}
$envs = @{
    NEXORA_GOOGLE_QA_SESSION_ROOT = $session
    LOCALAPPDATA = (Read-RegularDirectory (Join-Path $session 'appdata')).FullName
    APPDATA = (Read-RegularDirectory (Join-Path $session 'roaming')).FullName
    WEBVIEW2_USER_DATA_FOLDER = (Read-RegularDirectory (Join-Path $session 'webview')).FullName
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $null
}
$previous = @{}
try {
    foreach ($key in $envs.Keys) {
        $previous[$key] = [Environment]::GetEnvironmentVariable($key,'Process')
        [Environment]::SetEnvironmentVariable($key,$envs[$key],'Process')
    }
    Write-Host "QA session ID: $id"
    Write-Host "To resume only this disposable QA profile, run: .\Start-Google-Stable-V1-QA.ps1 -ResumeSession $id"
    Write-Host 'To test restore on a different empty local database, start a fresh session without -ResumeSession.'
    # Wait for the QA application, not a browser opened for OAuth.
    $process = Start-Process -FilePath $sessionBinary.FullName -WorkingDirectory $session -PassThru
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) {
        $diagnosis = switch ($process.ExitCode) {
            41 { 'isolated launcher/marker rejected' }
            42 { 'same-session lock unavailable; check for a running QA window' }
            43 { 'isolated ledger read-only validation failed' }
            44 { 'local startup marker check failed' }
            45 { 'native application initialization failed' }
            46 { 'WebView window initialization failed' }
            47 { 'native service initialization failed' }
            48 { 'runtime failure after window setup' }
            default { 'native process failed; no further details available' }
        }
        throw "QA exit code $($process.ExitCode): $diagnosis. Session preserved; do not delete or replace its files."
    }
} finally {
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key,$previous[$key],'Process') }
}
