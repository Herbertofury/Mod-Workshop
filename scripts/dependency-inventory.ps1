#requires -Version 7.2
<#
.SYNOPSIS
Review installed package declarations for the selected builds. Source trees are read only.
Generated under target. No package installation, builds, credentials or network access.
#>
[CmdletBinding()]
param([switch]$IncludeBrowser, [switch]$IncludeWeb, [string]$WebToolchain='1.99.1')
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$target = Join-Path $root 'target'
$out = Join-Path $target 'dependency-review'
$homeDir = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$cache = Join-Path $homeDir 'registry/src'
$platform = 'x86_64-pc-windows-msvc'
$utf8 = [Text.UTF8Encoding]::new($false,$true)
$memory = @{}
$stash = @{}
$external = @{}
$referenceFile = Join-Path $root 'spec/package-notices.json'
$references = [IO.File]::ReadAllText($referenceFile) | ConvertFrom-Json -AsHashtable
foreach ($source in $references.sources) {
    foreach ($pkg in $source.packages) {
        $external[$pkg.name+'@'+$pkg.version+'@'+$pkg.package_sha256] = $source
    }
}
$indexes = @(Get-ChildItem -LiteralPath $cache -Directory -Filter 'index.crates.io-*' |
    Where-Object { !($_.Attributes -band [IO.FileAttributes]::ReparsePoint) })

function Get-InventoryHash([string]$Path) {
    (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant()
}

function Test-ReviewPath([string]$Path) {
    if (!(Test-Path -LiteralPath $Path)) { return $false }
    $item = Get-Item -Force -LiteralPath $Path
    while ($item) {
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { return $false }
        if ($item -is [IO.DirectoryInfo]) { $item = $item.Parent } else { $item = $item.Directory }
    }
    return $true
}

function Save-ReviewFile([string]$Name, [string]$Body) {
    $path = Join-Path $out $Name
    if ((Test-Path -LiteralPath $path) -and !(Test-ReviewPath $path)) { throw "Linked report $Name" }
    $temp = Join-Path $out ([guid]::NewGuid().ToString('N')+'.tmp')
    [IO.File]::WriteAllText($temp,$Body,$utf8)
    [IO.File]::Move($temp,$path,$true)
}

function Get-PackageNotices([string]$Dir) {
    if (!$Dir) { return }
    if ($memory.ContainsKey($Dir)) { return $memory[$Dir] }
    if (!(Test-ReviewPath $Dir)) { return }
    $refs = @()
    $files = Get-ChildItem -LiteralPath $Dir -File -Force | Where-Object {
        $_.Name -match '^(licen[sc]es?|copying|notices?|copyright|authors|third[-_ ]party[-_ ]notices?)([_.-].*)?$'
    } | Sort-Object Name
    foreach ($file in $files) {
        if (($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
            $file.Length -eq 0 -or $file.Length -gt 4MB) { continue }
        $sha = Get-InventoryHash $file.FullName
        if (!$stash.ContainsKey($sha)) {
            try { $s = $utf8.GetString([IO.File]::ReadAllBytes($file.FullName)) }
            catch [Text.DecoderFallbackException] { continue }
            if (!$s.Trim() -or $s.Contains([char]0)) { continue }
            $stash[$sha] = $s
        }
        $refs += [ordered]@{ file=$file.Name; sha256=$sha }
    }
    $memory[$Dir] = $refs
    return $refs
}

function Read-ResolvedLock([string]$Path) {
    # Restrict parsing to Cargo's generated package headers. Refuse ambiguous versions.
    $rows = @{}
    foreach ($block in ([IO.File]::ReadAllText($Path) -split '(?m)^\[\[package\]\]\s*$' | Select-Object -Skip 1)) {
        $fields = @{}
        foreach ($m in [regex]::Matches($block,'(?m)^(name|version|source|checksum) = "([^"]+)"\r?$')) {
            $fields[$m.Groups[1].Value] = $m.Groups[2].Value
        }
        if (!$fields['name'] -or !$fields['version']) { throw 'Unexpected package header' }
        $key = $fields.name+'@'+$fields.version
        if ($rows.ContainsKey($key)) { throw "Resolve duplicate package identities before review of $key" }
        $rows[$key] = $fields
    }
    if (!$rows.Count) { throw 'Missing resolved packages' }
    return $rows
}

function Read-CargoEdges($CargoPrefix,$TreeOptions,[string]$Triple,[string]$Edges) {
    $rows = @{}
    $lines = & cargo @CargoPrefix tree @TreeOptions --locked --offline --target $Triple --prefix none --edges $Edges --format '{p}|{l}'
    if ($LASTEXITCODE) { throw "Cannot inspect locked packages for $Triple. Check the corresponding build." }
    foreach ($line in $lines) {
        if (!$line.Trim()) { continue }
        $clean = $line -replace ' \(\*\)$',''
        if ($clean -notmatch '^([a-zA-Z0-9_-]+) v([^ ]+?)(?: \((.+)\))?\|(.*)$') {
            throw 'Unexpected Cargo tree output'
        }
        $name=$Matches[1]; $version=$Matches[2]; $origin=$Matches[3]; $license=$Matches[4]
        $key = "$name@$version"
        if ($rows.ContainsKey($key) -and $rows[$key].license -cne $license) { throw "Inconsistent license for $key" }
        $rows[$key] = @{ name=$name; version=$version; origin=$origin; license=$license }
    }
    return $rows
}

function Save-Inventory([string]$Label,[string]$Triple,[string]$LockHash,[string]$Toolchain,$Rows) {
    $text = [Text.StringBuilder]::new()
    $null = $text.AppendLine("Mod Workshop local package review for $Label")
    $null = $text.AppendLine("Lockfile $LockHash")
    $null = $text.AppendLine('Review draft. Check missing and embedded notices, license choices and source delivery before distribution.')
    $refs = @{}
    $upstream = 0
    foreach ($entry in $Rows) {
        $line = "$($entry.name) $($entry.version) [$($entry.scope)] $($entry.license)"
        foreach ($file in $entry.notices) {
            $refs[$file.sha256] = $true
            $line += " $($file.file) [$($file.sha256)]"
        }
        $null = $text.AppendLine($line)
        $refKey = $entry.name+'@'+$entry.version+'@'+$entry.pin
        if ($entry.origin -eq 'crates.io' -and $external.ContainsKey($refKey)) {
            $upstream++
            $published = $external[$refKey]
            $entry['upstream_reference'] = [ordered]@{
                repository=$published.repository; revision=$published.revision; files=$published.files
            }
            foreach ($file in $published.files) {
                $url = $published.repository+'/blob/'+$published.revision+'/'+$file.path
                $null = $text.AppendLine('  Review ' + $url + ' [' + $file.git_blob + ']')
            }
        }
    }
    foreach ($sha in ($refs.Keys | Sort-Object)) {
        $null = $text.AppendLine().AppendLine("[$sha]").AppendLine($stash[$sha])
    }
    $summary = [ordered]@{
        total=@($Rows).Count
        normal=@($Rows | Where-Object scope -eq 'normal').Count
        build_only=@($Rows | Where-Object scope -eq 'build_only').Count
        undeclared=@($Rows | Where-Object { !$_.license }).Count
        missing_external_notices=@($Rows | Where-Object { $_.origin -ne 'workshop' -and !$_.notices.Count }).Count
        distinct_notice_files=$refs.Count
        upstream_reference_packages=$upstream
    }
    $data = [ordered]@{
        schema='mw/dependency-review/1'; scope=$Label; platform=$Triple; tool=$Toolchain
        lock_sha256=$LockHash; references_sha256=(Get-InventoryHash $referenceFile)
        counts=$summary; packages=$Rows
    }
    Save-ReviewFile "$Label.notices.txt" $text.ToString()
    Save-ReviewFile "$Label.json" (($data | ConvertTo-Json -Depth 12) + [Environment]::NewLine)
    [pscustomobject]@{ scope=$Label; normal=$summary.normal; build=$summary.build_only; undeclared=$summary.undeclared;
        missing_notices=$summary.missing_external_notices; upstream=$upstream; texts=$summary.distinct_notice_files }
}

function Write-CargoInventory([string]$Label,[string]$Triple,[string]$LockPath,$CargoPrefix,$TreeOptions) {
    if (!(Test-ReviewPath $LockPath)) { throw "Missing lock or linked path for $Label" }
    $hash = Get-InventoryHash $LockPath
    $lock = Read-ResolvedLock $LockPath
    $toolchain = & cargo @CargoPrefix --version
    if ($LASTEXITCODE) { throw 'Select the installed build toolchain' }
    $normal = Read-CargoEdges $CargoPrefix $TreeOptions $Triple 'normal'
    $all = Read-CargoEdges $CargoPrefix $TreeOptions $Triple 'normal,build'
    if (!$normal.Count -or !$all.Count) { throw "Empty dependency graph for $Label" }
    foreach ($key in $normal.Keys) {
        if (!$all.ContainsKey($key)) { throw "Incomplete dependency graph for $key" }
    }
    $rows = foreach ($key in ($all.Keys | Sort-Object)) {
        $item = $all[$key]
        $entry = $lock[$key]
        if (!$entry) { throw "No lock identity for $key" }
        $origin = 'workshop'
        $pin = $null
        $folder = $null
        $source = $entry['source']
        if ($source -eq 'registry+https://github.com/rust-lang/crates.io-index') {
            $origin = 'crates.io'
            $pin = $entry['checksum']
            if ($pin -cnotmatch '^[0-9a-f]{64}$') { throw "Review missing archive hash for $key" }
            $matchesFound = @()
            foreach ($index in $indexes) {
                $path = Join-Path $index.FullName ($item.name+'-'+$item.version)
                if (Test-Path -LiteralPath $path -PathType Container) { $matchesFound += $path }
            }
            if ($matchesFound.Count -eq 1) { $folder = $matchesFound[0] }
        } elseif ($source -match '^git\+https://github\.com/Herbertofury/Noxviola\.git\?.*#([a-f0-9]{40})$') {
            $origin = 'noxviola_git'
            $pin = $Matches[1]
            # No private checkout paths in public output. Review the upstream source explicitly.
        } elseif ($source) {
            throw "Review new source for $key"
        } elseif ($Label -eq 'preview-host') {
            $origin = 'browser_build_input'
            $path = [IO.Path]::GetFullPath($item.origin)
            $base = (Join-Path $target 'nox-build') + [IO.Path]::DirectorySeparatorChar
            if (!$path.StartsWith($base,[StringComparison]::OrdinalIgnoreCase)) { throw "Unexpected host source for $key" }
            $folder = $path
        } elseif ($item.name -notin @('mw','mod-workshop','mw-blend','mw-library','mw-discovery','mw-scene','mw-sdk','workshop-core')) {
            throw "Review additional local dependency $key"
        }
        $scope = if ($normal.ContainsKey($key)) { 'normal' } else { 'build_only' }
        [ordered]@{
            name=$item.name; version=$item.version; origin=$origin; pin=$pin; license=$item.license; scope=$scope
            notices=@(Get-PackageNotices $folder)
        }
    }
    if ((Get-InventoryHash $LockPath) -ne $hash) { throw 'Lock changed during review. Repeat after the build.' }
    Save-Inventory $Label $Triple $hash $toolchain $rows
}

function Write-JavaScriptInventory {
    $lock = Join-Path $root 'crates/scene/web/package-lock.json'
    $pkgs = ([IO.File]::ReadAllText($lock) | ConvertFrom-Json -AsHashtable).packages
    $rows = foreach ($key in ($pkgs.Keys | Sort-Object)) {
        if (!$key -or $pkgs[$key]['dev']) { continue }
        if ($key -notmatch '^node_modules/(@[-\w.]+/)?[-\w.]+$' -or $key.Contains('..')) {
            throw 'Review an unexpected web package path'
        }
        $name = $key.Substring('node_modules/'.Length)
        $pkg = $pkgs[$key]
        $dir = Join-Path $target "mw-scene-tests/$key"
        $meta = Join-Path $dir 'package.json'
        if (!(Test-ReviewPath $meta)) { throw "Missing or linked web module $name. Review the pinned web build." }
        $local = [IO.File]::ReadAllText($meta) | ConvertFrom-Json -AsHashtable
        if ($local.name -cne $name -or $local.version -cne $pkg.version) { throw "Installed web module differs for $name" }
        [ordered]@{
            name=$name; version=$pkg.version; origin='npm'; pin=$pkg.integrity; license=$pkg['license']; scope='normal'
            notices=@(Get-PackageNotices $dir)
        }
    }
    Save-Inventory 'web-js' 'web' (Get-InventoryHash $lock) 'npm lock' $rows
}

Push-Location -LiteralPath $root
try {
    if (!(Test-ReviewPath $target)) { throw 'Select a built workspace with an ordinary target directory.' }
    if (!(Test-Path -LiteralPath $out)) { $null = New-Item -ItemType Directory -Path $out }
    if (!(Test-ReviewPath $out)) { throw 'Use an ordinary dependency-review directory.' }
    $lockPath = Join-Path $root 'Cargo.lock'
    Write-CargoInventory 'desktop' $platform $lockPath @() @('--workspace')
    if ($IncludeBrowser) {
        Write-CargoInventory 'desktop-browser' $platform $lockPath @() @('--workspace','--features','mw/noxviola-browser')
        $manifest = 'target/nox-build/native/hermes/Cargo.toml'
        $hostLock = Join-Path $root 'target/nox-build/native/hermes/Cargo.lock'
        Write-CargoInventory 'preview-host' $platform $hostLock @() @('--manifest-path',$manifest,'-p','hermes-desktop')
    }
    if ($IncludeWeb) {
        Write-CargoInventory 'web-rust' 'wasm32-unknown-unknown' $lockPath @("+$WebToolchain") @('-p','mw-scene')
        Write-JavaScriptInventory
    }
} finally { Pop-Location }
