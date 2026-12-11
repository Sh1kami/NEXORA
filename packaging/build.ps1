param([string]$Iscc)
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
Push-Location $project
try {
    cargo build --release --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Сборка Rust завершилась ошибкой.' }

    New-Item -ItemType Directory -Force dist | Out-Null
    Copy-Item target/x86_64-pc-windows-msvc/release/nexora.exe dist/Nexora.exe -Force
    New-Item -ItemType File -Force dist/nexora-portable | Out-Null
    if (-not $Iscc) {
        $installer = Get-Command ISCC.exe -ErrorAction SilentlyContinue
        if ($installer) {
            $Iscc = $installer.Source
        } else {
            $Iscc = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6/ISCC.exe'
        }
    }
    if (-not (Test-Path -LiteralPath $Iscc -PathType Leaf)) { throw 'Требуется Inno Setup 6 (ISCC.exe).' }
    & $Iscc packaging/nexora.iss
    if ($LASTEXITCODE -ne 0) { throw 'Сборка установщика завершилась ошибкой.' }

    Get-FileHash dist/Nexora.exe,dist/Nexora-Setup.exe -Algorithm SHA256 |
        ForEach-Object { '{0}  {1}' -f $_.Hash.ToLowerInvariant(), (Split-Path -Leaf $_.Path) } |
        Set-Content -Encoding ascii dist/SHA256SUMS.txt
} finally {
    Pop-Location
}
