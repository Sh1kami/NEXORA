param(
    [string]$Iscc,
    [string]$CloudEndpoint,
    [string]$LegalArchive,
    [string]$Output = 'dist',
    [string]$VexoraSidecar,
    [string]$VexoraSha256,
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
    if (-not $LegalArchive) {
        $legalDirectory = (New-Item -ItemType Directory -Force target).FullName
        $LegalArchive = Join-Path $legalDirectory 'protocol-data-5318f7d.zip'
        if (-not (Test-Path -LiteralPath $LegalArchive)) {
            Invoke-WebRequest -Uri 'https://codeload.github.com/Fox-Cod/Protocol-Data/zip/5318f7dbef9119c68d93fc3151ef7c1c21121a5b' -OutFile $LegalArchive
        }
        if ((Get-FileHash -LiteralPath $LegalArchive -Algorithm SHA256).Hash -ne '8E672E40929B4CEFFA6BB3EA2797AFBC90CA755D7ADE8E28CEDC6C9A80A22373') {
            throw 'Архив каталога правил не прошёл проверку SHA-256.'
        }
    }
    $env:NEXORA_LEGAL_CORPUS=Join-Path (New-Item -ItemType Directory -Force target).FullName 'legal-corpus-build.json'
    python packaging/prepare-legal-corpus.py $LegalArchive $env:NEXORA_LEGAL_CORPUS
    if ($LASTEXITCODE -ne 0) { throw 'Подготовка каталога правил завершилась ошибкой.' }
    $env:NEXORA_BUILT_AT = [DateTimeOffset]::UtcNow.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'")
    $env:NEXORA_BUILD_REVISION = (git rev-parse --short=12 HEAD)
    if ($LASTEXITCODE -ne 0) { $env:NEXORA_BUILD_REVISION = '' }
    npm --prefix ui run build
    if ($LASTEXITCODE -ne 0) { throw 'Сборка интерфейса завершилась ошибкой.' }
    # Optional, independently pinned RC3+ artifact. No runtime downloads and no mutable
    # sidecar file in the installed/portable directories. The signed Nexora.exe covers it.
    if (-not $VexoraSidecar) { $VexoraSidecar = $env:NEXORA_VEXORA_PATH }
    if (-not $VexoraSha256) { $VexoraSha256 = $env:NEXORA_VEXORA_SHA256 }
    if ($VexoraSidecar -or $VexoraSha256) {
        if (-not $VexoraSidecar -or $VexoraSha256 -notmatch '^[0-9A-Fa-f]{64}$') {
            throw 'Для VEXORA укажите файл и отдельно проверенный SHA-256 (RC3 или новее с embedded-core).'
        }
        $artifact = Get-Item -LiteralPath $VexoraSidecar
        if ($artifact.Name -cne 'VEXORA-0.1.0-Portable.exe' -or $artifact.PSIsContainer -or
            ($artifact.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
            $artifact.Length -lt 2 -or $artifact.Length -gt 80000000) {
            throw 'Некорректный файл VEXORA.'
        }
        if ((Get-FileHash -LiteralPath $artifact.FullName -Algorithm SHA256).Hash -ine $VexoraSha256) {
            throw 'Артефакт VEXORA не прошёл проверку SHA-256.'
        }
        $env:NEXORA_VEXORA_PATH = $artifact.FullName
        $env:NEXORA_VEXORA_SHA256 = $VexoraSha256.ToLowerInvariant()
    }
    cargo build --locked --release --features custom-protocol --target $Target
    if ($LASTEXITCODE -ne 0) { throw 'Сборка Rust завершилась ошибкой.' }

    $destination = (New-Item -ItemType Directory -Force $Output).FullName
    $app = Join-Path $destination 'Nexora.exe'
    $updater = Join-Path $destination 'update.exe'
    $recovery = Join-Path $destination 'update-recovery.exe'
    $setup = Join-Path $destination 'Nexora-Setup.exe'
    Copy-Item "target/$Target/release/nexora.exe" $app -Force
    # Existing signed updater rejects files above 120,000,000 bytes.
    if ((Get-Item -LiteralPath $app).Length -gt 120000000) {
        throw 'Размер Nexora.exe превышает предел подписанного обновлятора.'
    }
    Copy-Item "target/$Target/release/update.exe" $updater -Force
    Copy-Item $updater $recovery -Force
    python -c 'import sys; from pathlib import Path; corpus=Path(sys.argv[1]).read_bytes(); executable=Path(sys.argv[2]).read_bytes(); assert corpus and corpus in executable, "Offline legal catalogue is missing from Nexora.exe"' $env:NEXORA_LEGAL_CORPUS $app
    if ($LASTEXITCODE -ne 0) { throw 'Проверка встроенного каталога правил завершилась ошибкой.' }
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
    $voiceBundle = (New-Item -ItemType Directory -Force target/voice-bundle-b5907).FullName
    $voiceArchive = Join-Path (Resolve-Path target).Path 'whisper-b5907-x64.zip'
    $voiceModel = Join-Path $voiceBundle 'model.bin'
    if (-not (Test-Path -LiteralPath $voiceArchive)) {
        Invoke-WebRequest -Uri 'https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip' -OutFile $voiceArchive
    }
    if (-not (Test-Path -LiteralPath $voiceModel)) {
        Invoke-WebRequest -Uri 'https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base-q5_1.bin' -OutFile $voiceModel
    }
    if ((Get-FileHash -LiteralPath $voiceArchive).Hash -ne 'ECCA07B277D943E9B9F4712856A144B857271A6B333104E511E1988E80DB582B' -or
        (Get-FileHash -LiteralPath $voiceModel).Hash -ne '422F1AE452ADE6F30A004D7E5C6A43195E4433BC370BF23FAC9CC591F01A8898') { throw 'Голосовой ввод не прошёл SHA-256.' }
    Expand-Archive -LiteralPath $voiceArchive -DestinationPath $voiceBundle -Force
    & $Iscc "/DAppVersion=$version" "/DNumericVersion=$numericVersion" "/DBuildDir=$destination" "/DWebViewBootstrap=$bootstrap" "/DVoiceBundleDir=$voiceBundle" packaging/nexora.iss
    if ($LASTEXITCODE -ne 0) { throw 'Сборка установщика завершилась ошибкой.' }

    $portable = Join-Path $destination "NEXORA-Portable-$version.zip"
    Compress-Archive -LiteralPath $app,$updater,$recovery -DestinationPath $portable -Force
    Get-FileHash $app,$updater,$recovery,$setup,$portable -Algorithm SHA256 |
        ForEach-Object { '{0}  {1}' -f $_.Hash.ToLowerInvariant(), (Split-Path -Leaf $_.Path) } |
        Set-Content -Encoding ascii (Join-Path $destination 'SHA256SUMS.txt')
} finally {
    Pop-Location
}
