param(
    [string]$Iscc,
    [string]$CloudEndpoint,
    [switch]$SkipInstall,
    [ValidateSet('x86_64-pc-windows-msvc', 'x86_64-pc-windows-gnu')]
    [string]$Target = 'x86_64-pc-windows-msvc'
)
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
Push-Location $project
try {
    if ($CloudEndpoint) {
        $candidate = [uri]$CloudEndpoint
        if ($candidate.Scheme -ne 'https' -or $candidate.Host -ne 'script.google.com' -or $candidate.AbsolutePath -notmatch '^/macros/s/[^/]+/exec$' -or $candidate.Query -or $candidate.Fragment -or $candidate.UserInfo -or -not $candidate.IsDefaultPort) {
            throw 'Укажите HTTPS-адрес Apps Script /exec.'
        }
        $env:NEXORA_CLOUD_ENDPOINT = $CloudEndpoint
    }
    if (-not $SkipInstall) {
        npm --prefix ui ci --no-audit --no-fund
        if ($LASTEXITCODE -ne 0) { throw 'Установка зависимостей интерфейса завершилась ошибкой.' }
    }
    npm --prefix ui run build
    if ($LASTEXITCODE -ne 0) { throw 'Сборка интерфейса завершилась ошибкой.' }
    cargo build --locked --release --features custom-protocol --target $Target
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
    $bootstrap = Join-Path (Resolve-Path target).Path 'MicrosoftEdgeWebview2Setup.exe'
    if (-not (Test-Path -LiteralPath $bootstrap)) {
        Invoke-WebRequest -Uri 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $bootstrap
    }
    $signature = Get-AuthenticodeSignature -FilePath $bootstrap
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '(CN|O)=Microsoft Corporation') {
        throw 'Подлинность загрузчика Microsoft WebView2 не подтверждена.'
    }
    & $Iscc "/DAppVersion=$version" "/DWebViewBootstrap=$bootstrap" packaging/nexora.iss
    if ($LASTEXITCODE -ne 0) { throw 'Сборка установщика завершилась ошибкой.' }

    Get-FileHash dist/Nexora.exe,dist/Nexora-Setup.exe -Algorithm SHA256 |
        ForEach-Object { '{0}  {1}' -f $_.Hash.ToLowerInvariant(), (Split-Path -Leaf $_.Path) } |
        Set-Content -Encoding ascii dist/SHA256SUMS.txt
} finally {
    Pop-Location
}
