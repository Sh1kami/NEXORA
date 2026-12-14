[CmdletBinding(SupportsShouldProcess)]
param(
    [string] $AppDirectory = (Join-Path $env:LOCALAPPDATA 'Programs/NEXORA'),
    [string] $PackageDirectory = (Join-Path $PSScriptRoot 'signed-0.5.3'),
    [switch] $NoRestart
)
$ErrorActionPreference = 'Stop'

$appRoot = (Resolve-Path -LiteralPath $AppDirectory).Path
$bundle = (Resolve-Path -LiteralPath $PackageDirectory).Path
$app = Get-Item -LiteralPath (Join-Path $appRoot 'Nexora.exe')
$recovery = Get-Item -LiteralPath (Join-Path $appRoot 'update-recovery.exe')
if ($app.PSIsContainer -or $recovery.PSIsContainer -or $app.LinkType -or $recovery.LinkType) {
    throw 'The selected folder must contain the original NEXORA and update-recovery executables.'
}
$info = $app.VersionInfo
$installedVersion = '{0}.{1}.{2}' -f $info.FileMajorPart,$info.FileMinorPart,$info.FileBuildPart
if ($installedVersion -notin @('0.5.0','0.5.1','0.5.3')) {
    throw "This recovery bundle is for NEXORA 0.5.0, 0.5.1-rc.1 or 0.5.3. Detected $installedVersion."
}

function Invoke-Recovery([string[]] $Arguments) {
    # A Windows-subsystem binary only gets a stdout handle when it is piped.
    $rows = @(& $recovery.FullName @Arguments | ForEach-Object {
        if ($_.StartsWith('{')) { $_ | ConvertFrom-Json }
    })
    if ($LASTEXITCODE -ne 0 -or $rows.Count -eq 0) {
        $detail = if ($rows.Count -gt 0) { $rows[-1].message } else { 'Recovery did not return a result.' }
        throw $detail
    }
    return $rows[-1]
}

$verified = Invoke-Recovery @('--verify-package', '--package', $bundle)
if ($verified.status -ne 'verified' -or $verified.version -ne '0.5.3') {
    throw 'The installed recovery engine did not verify the signed NEXORA 0.5.3 package.'
}

if ($PSCmdlet.ShouldProcess($appRoot, 'Apply the signed NEXORA 0.5.3 repair package')) {
    $arguments = @('--apply','--package',$bundle,'--no-restart')
    if ($installedVersion -eq '0.5.3') { $arguments += '--repair' }
    $result = Invoke-Recovery $arguments
    if ($result.status -notin @('success','up_to_date')) {
        throw "Recovery did not finish: $($result.status). $($result.message)"
    }
    $result | ConvertTo-Json -Compress
    if (-not $NoRestart) { Start-Process -FilePath $app.FullName -WorkingDirectory $appRoot }
}
