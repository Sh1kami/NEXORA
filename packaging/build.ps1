param(
    [string]$Iscc,
    [string]$CloudEndpoint,
    [string]$Output = 'dist',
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
    $env:NEXORA_BUILT_AT = [DateTimeOffset]::UtcNow.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'")
    $env:NEXORA_BUILD_REVISION = (git rev-parse --short=12 HEAD)
    if ($LASTEXITCODE -ne 0) { $env:NEXORA_BUILD_REVISION = '' }
    npm --prefix ui run build
    if ($LASTEXITCODE -ne 0) { throw 'Сборка интерфейса завершилась ошибкой.' }
    cargo build --locked --release --features custom-protocol --target $Target
    if ($LASTEXITCODE -ne 0) { throw 'Сборка Rust завершилась ошибкой.' }

    $destination = (New-Item -ItemType Directory -Force $Output).FullName
    $app = Join-Path $destination 'Nexora.exe'
    $updater = Join-Path $destination 'update.exe'
    $recovery = Join-Path $destination 'update-recovery.exe'
    $setup = Join-Path $destination 'Nexora-Setup.exe'
    Copy-Item "target/$Target/release/nexora.exe" $app -Force
    Copy-Item "target/$Target/release/update.exe" $updater -Force
    Copy-Item $updater $recovery -Force
    $version = (Get-Content ui/package.json -Raw | ConvertFrom-Json).version
    if ($version -notmatch '^([0-9]+\.[0-9]+\.[0-9]+)(?:-[0-9A-Za-z.-]+)?$') { throw 'Некорректная версия релиза.' }
    $numericVersion = $Matches[1]
    $resource = (Get-Item $app).VersionInfo
    if ("$($resource.FileMajorPart).$($resource.FileMinorPart).$($resource.FileBuildPart)" -ne $numericVersion) {
        throw 'Версия Nexora.exe не совпадает с версией релиза.'
    }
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
    & $Iscc "/DAppVersion=$version" "/DNumericVersion=$numericVersion" "/DBuildDir=$destination" "/DWebViewBootstrap=$bootstrap" packaging/nexora.iss
    if ($LASTEXITCODE -ne 0) { throw 'Сборка установщика завершилась ошибкой.' }

    $portable = Join-Path $destination "NEXORA-Portable-$version.zip"
    Compress-Archive -LiteralPath $app,$updater,$recovery -DestinationPath $portable -Force
    Get-FileHash $app,$updater,$recovery,$setup,$portable -Algorithm SHA256 |
        ForEach-Object { '{0}  {1}' -f $_.Hash.ToLowerInvariant(), (Split-Path -Leaf $_.Path) } |
        Set-Content -Encoding ascii (Join-Path $destination 'SHA256SUMS.txt')
} finally {
    Pop-Location
}
