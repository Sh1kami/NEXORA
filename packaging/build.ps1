param(
    [string]$Iscc,
    [ValidateSet('x86_64-pc-windows-msvc', 'x86_64-pc-windows-gnu')]
    [string]$Target = 'x86_64-pc-windows-msvc'
)
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
Push-Location $project
try {
    cargo build --locked --release --target $Target
    if ($LASTEXITCODE -ne 0) { throw 'Сборка Rust завершилась ошибкой.' }

    New-Item -ItemType Directory -Force dist | Out-Null
    Copy-Item "target/$Target/release/nexora.exe" dist/Nexora.exe -Force
    $version = (Get-Item dist/Nexora.exe).VersionInfo.ProductVersion
    if (-not $version) { throw 'В Nexora.exe отсутствует версия продукта.' }
    if (-not $Iscc) {
        $installer = Get-Command ISCC.exe -ErrorAction SilentlyContinue
        if ($installer) {
            $Iscc = $installer.Source
        } else {
            $Iscc = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6/ISCC.exe'
        }
    }
    if (-not (Test-Path -LiteralPath $Iscc -PathType Leaf)) { throw 'Требуется Inno Setup 6 (ISCC.exe).' }
    & $Iscc "/DAppVersion=$version" packaging/nexora.iss
    if ($LASTEXITCODE -ne 0) { throw 'Сборка установщика завершилась ошибкой.' }

    Get-FileHash dist/Nexora.exe,dist/Nexora-Setup.exe -Algorithm SHA256 |
        ForEach-Object { '{0}  {1}' -f $_.Hash.ToLowerInvariant(), (Split-Path -Leaf $_.Path) } |
        Set-Content -Encoding ascii dist/SHA256SUMS.txt
} finally {
    Pop-Location
}
