# Only the existing Noxviola content blocker. Resolve immutable, reviewed data
# in the disposable build directory. Nothing is fetched at browser startup.
[CmdletBinding()]
param([switch] $Bundled, [switch] $VerifyOnly)
$ErrorActionPreference = 'Stop'
$stage = Join-Path $PSScriptRoot '../target/nox-build/native/hermes'
$lists = Join-Path $stage 'crates/talaria-servo/resources/adblock'
$manifest = Get-Content -LiteralPath "$PSScriptRoot/../spec/noxviola-filters.json" -Raw | ConvertFrom-Json
$hash = if ($Bundled) { $manifest.bundled } else { $manifest.commit }
if ($manifest.mirror -cne 'brave/adblock-lists-mirror' -or $hash -cnotmatch '^[a-f0-9]{40}$') { throw 'Unrecognized filter snapshot' }
$lock = Get-Content -Raw -LiteralPath "$stage/Cargo.lock"
$engine = $manifest.engine
$package = ($lock -split '\[\[package\]\]' | Where-Object { $_ -match '(?m)^name = "adblock"$' })
if (@($package).Count -ne 1 -or !$package.Contains(('version = "'+$engine.version+'"')) -or !$package.Contains(('checksum = "'+$engine.checksum+'"'))) { throw 'Unrecognized Brave engine' }
$builder = [IO.File]::ReadAllText("$stage/crates/talaria-servo/build.rs")
$expected = @([regex]::Matches($builder,'resources/adblock/([\w-]+\.txt)') | ForEach-Object { $_.Groups[1].Value })
if ($manifest.filters.Count -ne 6 -or $expected.Count -ne 6 -or (Compare-Object -CaseSensitive -ReferenceObject $expected -DifferenceObject $manifest.filters.file)) { throw 'Unexpected network filter set' }
foreach ($item in $manifest.filters) {
    if ($item.file -cnotmatch '^[a-z-]+\.txt$' -or $item.artifact -cnotmatch '^[a-f0-9]{32}\.txt$') { throw 'Unexpected filter filename' }
    $path = Join-Path $lists $item.file
    $wanted = if ($Bundled) { $item.bundled } else { $item.digest }
    $file = Get-Item -LiteralPath $path
    if ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected filter link' }
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash -ne $wanted) {
        if ($VerifyOnly -or $Bundled) { throw "Filter digest mismatch for $($item.file)" }
        $url = "https://raw.githubusercontent.com/brave/adblock-lists-mirror/$hash/lists/$($item.artifact)"
        $client = [Net.Http.HttpClient]::new()
        try {
            $client.MaxResponseContentBufferSize = $item.bytes
            $client.Timeout = [TimeSpan]::FromSeconds(30)
            $data = $client.GetByteArrayAsync($url).GetAwaiter().GetResult()
            if ($data.Length -ne $item.bytes -or [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($data)) -ne $wanted) { throw "Refusing changed filter $($item.file)" }
            [IO.File]::WriteAllBytes($path,$data)
        } finally { $client.Dispose() }
    }
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash -ne $wanted) { throw "Filter digest mismatch for $($item.file)" }
}
Write-Output "Verified Brave adblock-rust $($engine.version) with $($expected.Count) network lists at $hash"
