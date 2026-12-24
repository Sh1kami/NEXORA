[CmdletBinding()]
param(
    [string] $PinFile = (Join-Path $PSScriptRoot 'vexora-pin.json'),
    [string] $StageRoot = (Join-Path ([IO.Path]::GetTempPath()) 'nexora-vexora-pinned')
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# This pins one public, immutable release artifact. There is no latest-release
# discovery, runtime download, alternative mirror, or unverified-cache fallback.
$ArtifactName = 'VEXORA-0.1.0-Portable.exe'
$MaxBytes = 80000000

function Read-StrictPin([string]$Path) {
    $entry = Get-Item -LiteralPath $Path -ErrorAction Stop
    if ($entry.PSIsContainer -or ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        $entry.Length -lt 2 -or $entry.Length -gt 4096) {
        throw 'Invalid VEXORA pin file.'
    }
    $document = $null
    try {
        # System.Text.Json rejects comments/trailing commas; enumerate properties
        # to reject duplicates rather than silently taking the last value.
        $document = [System.Text.Json.JsonDocument]::Parse([IO.File]::ReadAllText($entry.FullName), [System.Text.Json.JsonDocumentOptions]::new())
        $root = $document.RootElement
        if ($root.ValueKind -ne [System.Text.Json.JsonValueKind]::Object) {
            throw 'VEXORA pin must be a JSON object.'
        }
        $properties = @($root.EnumerateObject())
        if ($properties.Count -ne 4) { throw 'Unexpected VEXORA pin fields.' }
        foreach ($key in @('tag','sha256','size_bytes','source_commit')) {
            if (@($properties | Where-Object { $_.Name -ceq $key }).Count -ne 1) {
                throw 'Missing or duplicate VEXORA pin field.'
            }
        }
        foreach ($key in @('tag','sha256','source_commit')) {
            if ($root.GetProperty($key).ValueKind -ne [System.Text.Json.JsonValueKind]::String) {
                throw 'Invalid VEXORA pin field type.'
            }
        }
        if ($root.GetProperty('size_bytes').ValueKind -ne [System.Text.Json.JsonValueKind]::Number) {
            throw 'Invalid VEXORA pin size type.'
        }
        $tag = $root.GetProperty('tag').GetString()
        $sha = $root.GetProperty('sha256').GetString()
        $size = $root.GetProperty('size_bytes').GetInt64()
        $commit = $root.GetProperty('source_commit').GetString()
        if ($tag -cnotmatch '\Av0\.1\.0-rc\.(?:[3-9]|[1-9][0-9]+)\z' -or
            $sha -cnotmatch '\A[0-9a-f]{64}\z' -or
            $commit -cnotmatch '\A[0-9a-f]{40}\z' -or
            $size -lt 100 -or $size -gt $MaxBytes) {
            throw 'Invalid VEXORA release tag, SHA-256, source commit or size.'
        }
        return [PSCustomObject]@{ Tag = $tag; Sha256 = $sha; SizeBytes = $size; SourceCommit = $commit }
    } finally {
        if ($null -ne $document) { $document.Dispose() }
    }
}

function Get-SafeDirectory([string]$Path) {
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetFullPath($Path))
    $entry = Get-Item -LiteralPath $Path
    if (-not $entry.PSIsContainer -or ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'VEXORA staging directory must be a real directory, not a reparse point.'
    }
    return $entry.FullName
}

function Assert-PinnedPortable([string]$Path, [long]$ExpectedSize, [string]$ExpectedHash) {
    $entry = Get-Item -LiteralPath $Path
    if ($entry.PSIsContainer -or ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        $entry.Length -ne $ExpectedSize) {
        throw 'VEXORA artifact has an unexpected type or length.'
    }
    # Validate length, AMD64 PE32+ executable structure and hash over the same
    # read-only handle. The build script and Rust build.rs verify SHA-256 again.
    $file = [IO.File]::Open($entry.FullName, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        if ($file.Length -ne $ExpectedSize) { throw 'VEXORA artifact length changed.' }
        $reader = [IO.BinaryReader]::new($file, [Text.Encoding]::UTF8, $true)
        try {
            if ($reader.ReadUInt16() -ne 0x5A4D) { throw 'VEXORA artifact is not a DOS/PE executable.' }
            $file.Position = 0x3c
            $header = $reader.ReadUInt32()
            if ($header -lt 0x40 -or [long]$header + 26 -gt $file.Length) {
                throw 'Invalid VEXORA PE header offset.'
            }
            $file.Position = $header
            if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
                throw 'VEXORA artifact is not an x64 Windows PE executable.'
            }
            $file.Position = [long]$header + 20
            $optionalSize = $reader.ReadUInt16()
            $characteristics = $reader.ReadUInt16()
            if ($optionalSize -lt 2 -or [long]$header + 24 + $optionalSize -gt $file.Length -or
                ($characteristics -band 0x0002) -eq 0 -or ($characteristics -band 0x2000) -ne 0 -or
                $reader.ReadUInt16() -ne 0x20b) {
                throw 'VEXORA artifact is not a PE32+ executable image.'
            }
        } finally {
            $reader.Dispose()
        }
        $file.Position = 0
        $algorithm = [Security.Cryptography.SHA256]::Create()
        try {
            $actualHash = [Convert]::ToHexString($algorithm.ComputeHash($file)).ToLowerInvariant()
        } finally { $algorithm.Dispose() }
        if ($actualHash -cne $ExpectedHash) { throw 'VEXORA artifact SHA-256 mismatch.' }
    } finally { $file.Dispose() }
}

function Save-PinnedArtifact([string]$Tag, [long]$Size, [string]$Path) {
    $uri = [Uri]::new("https://github.com/Sh1kami/VEXORA/releases/download/$Tag/$ArtifactName")
    $releaseStorageHosts = @('release-assets.githubusercontent.com','objects.githubusercontent.com')
    $handler = [Net.Http.HttpClientHandler]::new()
    $handler.AllowAutoRedirect = $false
    $handler.UseCookies = $false
    $handler.UseProxy = $false
    $client = [Net.Http.HttpClient]::new($handler)
    $client.DefaultRequestHeaders.UserAgent.ParseAdd('NEXORA-pinned-VEXORA-build/1')
    $client.Timeout = [TimeSpan]::FromSeconds(180)
    $cancel = [Threading.CancellationTokenSource]::new([TimeSpan]::FromSeconds(180))
    $response = $null
    try {
        for ($redirect = 0; $redirect -le 3; $redirect++) {
            $response = $client.GetAsync($uri, [Net.Http.HttpCompletionOption]::ResponseHeadersRead,
                                          $cancel.Token).GetAwaiter().GetResult()
            $code = [int]$response.StatusCode
            if ($code -eq 200) { break }
            if ($code -notin @(301,302,303,307,308) -or $redirect -eq 3) {
                throw 'Pinned VEXORA release asset is unavailable.'
            }
            $next = $response.Headers.Location
            if ($null -eq $next -or -not $next.IsAbsoluteUri -or $next.Scheme -cne 'https' -or
                $next.Host -cnotin $releaseStorageHosts -or -not $next.IsDefaultPort -or
                $next.UserInfo -or $next.Fragment) {
                throw 'Unapproved VEXORA release asset redirect.'
            }
            $uri = $next
            $response.Dispose()
            $response = $null
        }
        if ($null -eq $response -or [int]$response.StatusCode -ne 200) {
            throw 'Pinned VEXORA release asset is unavailable.'
        }
        $headerLength = $response.Content.Headers.ContentLength
        if (($null -ne $headerLength -and $headerLength -ne $Size) -or
            @($response.Content.Headers.ContentEncoding | Where-Object { $_ -cne 'identity' }).Count -ne 0) {
            throw 'Unexpected VEXORA download length or encoding.'
        }
        $inputStream = $response.Content.ReadAsStreamAsync($cancel.Token).GetAwaiter().GetResult()
        try {
            $outputStream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
            try {
                [byte[]]$buffer = [byte[]]::new(65536)
                [long]$total = 0
                while (($read = $inputStream.ReadAsync($buffer, 0, $buffer.Length, $cancel.Token).GetAwaiter().GetResult()) -gt 0) {
                    $total += $read
                    if ($total -gt $Size) { throw 'VEXORA response exceeds the pinned size.' }
                    $outputStream.Write($buffer, 0, $read)
                }
                if ($total -ne $Size) { throw 'Incomplete VEXORA release artifact.' }
                $outputStream.Flush($true)
            } finally { $outputStream.Dispose() }
        } finally { $inputStream.Dispose() }
    } catch {
        # Signed GitHub CDN redirect URLs must not end up in CI output.
        throw 'Pinned VEXORA HTTPS download failed or violated its size/redirect policy.'
    } finally {
        if ($null -ne $response) { $response.Dispose() }
        $cancel.Dispose()
        $client.Dispose()
    }
}

$pin = Read-StrictPin $PinFile
$stage = Get-SafeDirectory $StageRoot
$directory = Get-SafeDirectory (Join-Path $stage $pin.Sha256)
$artifact = Join-Path $directory $ArtifactName
if ([IO.File]::Exists($artifact) -or (Test-Path -LiteralPath $artifact)) {
    # A bad cache is evidence of corruption or tampering. Do not delete it,
    # silently redownload, or continue with an unchecked file.
    Assert-PinnedPortable $artifact $pin.SizeBytes $pin.Sha256
} else {
    $part = Join-Path $directory ('download-' + [Guid]::NewGuid().ToString('N') + '.part')
    try {
        Save-PinnedArtifact $pin.Tag $pin.SizeBytes $part
        Assert-PinnedPortable $part $pin.SizeBytes $pin.Sha256
        # Same-directory atomic move; never overwrite a competing artifact.
        [IO.File]::Move($part, $artifact)
        Assert-PinnedPortable $artifact $pin.SizeBytes $pin.Sha256
    } finally {
        if ([IO.File]::Exists($part)) { [IO.File]::Delete($part) }
    }
}

[PSCustomObject]@{
    Path = $artifact
    Sha256 = $pin.Sha256
    SizeBytes = $pin.SizeBytes
    Tag = $pin.Tag
    SourceCommit = $pin.SourceCommit
}
