#requires -Version 7.2
<#
.SYNOPSIS
Build or update the current user's standalone Windows preview. The source tree
and personal libraries remain independent of this deployment.
#>
[CmdletBinding()]
param(
 [string] $InstallDirectory = (Join-Path $env:LOCALAPPDATA 'Programs/Mod Workshop'),
 [string] $CliLinkDirectory,
 [string] $Library,
 [string] $Workstation,
 [switch] $DesktopShortcut,
 [switch] $AgentSkill,
 [switch] $StartMenu,
 [switch] $WithWeb,
 [switch] $WithBrowser,
 [switch] $SkipBuild
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'This installer targets Windows.' }
$repo = (Resolve-Path "$PSScriptRoot/..").Path
$dest = [IO.Path]::GetFullPath($InstallDirectory)
$receipt = Join-Path $dest 'installation.json'
function Get-WorkshopHash([string] $Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
function Test-WorkshopPath([string] $Path) {
 $check = $Path
 while($check) {
  if ((Test-Path -LiteralPath $check) -and ((Get-Item -LiteralPath $check -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {throw "Use a real directory, found a link at $check"}
  $check = Split-Path -Path $check -Parent
 }
}
if ($dest -eq $repo -or $dest.StartsWith($repo+'\',[StringComparison]::OrdinalIgnoreCase) -or !$([IO.Path]::GetFileName($dest))) {
 throw 'Choose a dedicated installation directory outside the development tree.'
}
Test-WorkshopPath $dest
$old=@{}
if (Test-Path -LiteralPath $receipt) {
 Test-WorkshopPath $receipt
 $previous = Get-Content -LiteralPath $receipt -Raw | ConvertFrom-Json -AsHashtable
 if ($previous.schema -ne 'mod-workshop/windows-1' -or $previous.location -ne $dest) { throw 'Unrecognized installation receipt.' }
 $old=$previous.files
} elseif ((Test-Path -LiteralPath $dest) -and (Get-ChildItem -LiteralPath $dest -Force | Select-Object -First 1)) {
 throw 'Use a new directory or an existing verified Workshop installation.'
}
$web = "$repo/target/mw-scene-web"
$webPin = $null
if ($WithWeb) {
 $webPin = Get-WorkshopHash "$web/runtime.json"
}
if (!$SkipBuild) {
 $previousPin = $env:MW_WEB_SHA256
 Push-Location $repo
 try {
  $env:MW_WEB_SHA256 = $webPin
  $flags=@('build','--workspace','--release','--locked')
  if ($WithBrowser) { $flags+=@('--features','mw/noxviola-browser') }
  cargo @flags
  if ($LASTEXITCODE) { throw 'Workshop build failed.' }
 } finally {
  $env:MW_WEB_SHA256 = $previousPin
  Pop-Location
 }
}
$files = [ordered]@{
 'mod-workshop.exe'="$repo/target/release/mod-workshop.exe"
 'mw.exe'="$repo/target/release/mw.exe"
}
$skillName='skills/cli-anything-mod-workshop/SKILL.md'
$files[$skillName]="$repo/$skillName"
foreach ($doc in @('getting-started.md','third-party.md','qualification.md','scene-sdk.md','library-sdk.md','project-sdk.md','source-integrations.md','account-sources.md','pack-authoring.md','native-comparison.md','account-sync.md','intelligence.md','workshop-browser.md','creative-recipes.md')) {
 if (Test-Path -LiteralPath "$repo/docs/$doc") {
  $files["docs/$doc"]="$repo/docs/$doc"
  if ($old.Contains($doc)) { $files[$doc]="$repo/docs/$doc" }
 }
}
# Keep file-relative guide links intact in the installed app. Existing
# receipt entries outside this set are preserved on upgrade.
foreach ($name in @('README.md','spec/package-notices.json','spec/noxviola-filters.json','spec/EXECUTION-PLAN.json','spec/account-routes.json','crates/scene/embed/README.md')) {
 $files[$name]="$repo/$name"
}
if ($AgentSkill) {
 $userSkill=Join-Path $HOME ".agents/$skillName"
 Test-WorkshopPath $userSkill
 if (Test-Path -LiteralPath $userSkill) {
  $currentHash=Get-WorkshopHash $userSkill
  if ($currentHash -ne (Get-WorkshopHash "$repo/$skillName") -and (!$old.Contains($skillName) -or $old[$skillName] -ne $currentHash)) {
   throw 'The existing personal agent instructions have independent edits.'
  }
 }
}
if ($WithBrowser) {
 $browser="$repo/target/noxviola/debug/hermes-desktop.exe"
 if ((Get-WorkshopHash $browser) -ne (Get-Content "$repo/target/noxviola/debug/host.sha256" -Raw).Trim()) {throw 'Verify or rebuild the optional local preview host.'}
 $files['hermes-desktop.exe']=$browser
}
if ($WithWeb) {
 $manifest=Get-Content "$web/runtime.json" -Raw|ConvertFrom-Json -AsHashtable
 if ($manifest.schema -notin @('mw-scene-web/1','mw-scene-web/2')) { throw 'Unsupported web runtime.' }
 if ($manifest.schema -eq 'mw-scene-web/2' -and (!$manifest.files.Contains('studio.mjs') -or !$manifest.files.Contains('media.mjs') -or $manifest.files.Count -ne 16)) { throw 'Incomplete scene editor runtime.' }
 foreach ($file in $manifest.files.Keys) {
  if ($file -notmatch '^[a-zA-Z0-9][a-zA-Z0-9._-]*$' -or (Get-WorkshopHash "$web/$file") -ne $manifest.files[$file]) { throw 'Invalid web package.' }
  $files["mw-scene-web/$file"]="$web/$file"
 }
 $files['mw-scene-web/runtime.json']="$web/runtime.json"
}
$pending=@{}
$hashes=$old.Clone()
foreach ($name in $files.Keys) {
 $out=Join-Path $dest $name
 Test-WorkshopPath $out
 $hashes[$name]=Get-WorkshopHash $files[$name]
 if (Test-Path -LiteralPath $out) {
  $found=Get-WorkshopHash $out
  if ($found -eq $hashes[$name]) { continue }
  if (!$old.Contains($name) -or $found -ne $old[$name]) { throw "Locally modified file preserved. Review $out" }
  $lock=[IO.File]::Open($out,'Open','Read','None')
  $lock.Dispose()
 }
 $pending[$name]=$out
}
$null = New-Item -ItemType Directory -Path $dest -Force
foreach ($name in $pending.Keys) {
 $out=$pending[$name]
 $null=New-Item -ItemType Directory -Path (Split-Path $out -Parent) -Force
 $temp=$out+'.'+[guid]::NewGuid().ToString('N')+'.tmp'
 [IO.File]::Copy($files[$name],$temp,$false)
 if ((Get-WorkshopHash $temp) -ne $hashes[$name]) {throw "Copy mismatch for $name"}
 [IO.File]::Move($temp,$out,$true)
}
$cli=Join-Path $dest 'mw.exe'
$studio=Join-Path $dest 'mod-workshop.exe'
foreach ($name in $files.Keys) {
 if ((Get-WorkshopHash (Join-Path $dest $name)) -ne $hashes[$name]) {throw "Installation verification failed for $name"}
}
if ($AgentSkill) {
 $null=New-Item -ItemType Directory -Path (Split-Path $userSkill -Parent) -Force
 $skillSource=Join-Path $dest $skillName
 if (!(Test-Path -LiteralPath $userSkill) -or (Get-WorkshopHash $userSkill) -ne $hashes[$skillName]){
  $pendingSkill=$userSkill+'.'+[guid]::NewGuid().ToString('N')+'.tmp'
  [IO.File]::Copy($skillSource,$pendingSkill,$false)
  if ((Get-WorkshopHash $pendingSkill) -ne $hashes[$skillName]) { throw 'Agent skill copy mismatch.' }
  [IO.File]::Move($pendingSkill,$userSkill,$true)
 }
}
$record=@{schema='mod-workshop/windows-1';location=$dest;files=$hashes;verified_utc=[datetime]::UtcNow.ToString('o')}
$temp=$receipt+'.'+[guid]::NewGuid().ToString('N')+'.tmp'
$record|ConvertTo-Json -Depth 6|Set-Content -LiteralPath $temp -Encoding utf8NoBOM
[IO.File]::Move($temp,$receipt,$true)
if ($Workstation) {
 & $cli app scan $Workstation | Out-Null
 if ($LASTEXITCODE) { throw 'Workstation scan failed.' }
}
if ($Library) {
 & $cli library use $Library | Out-Null
 if ($LASTEXITCODE) {throw 'Library selection failed.'}
}
if ($WithBrowser) {
 $registry=& $cli app list|ConvertFrom-Json -AsHashtable
 if ($LASTEXITCODE) {throw 'Cannot read tool registry.'}
 $reg=@('app','register','noxviola',(Join-Path $dest 'hermes-desktop.exe'))
 if ($registry.tools.Contains('noxviola')) {
  $current=$registry.tools['noxviola']
  if ($current.cli -ne $reg[3] -and $current.cli -ne [IO.Path]::GetFullPath($browser)) {throw 'Existing independent browser binding preserved.'}
  $reg+=@('--replace',$current.sha256)
 }
 & $cli @reg|Out-Null
 if ($LASTEXITCODE) {throw 'Browser binding failed.'}
}
if ($CliLinkDirectory) {
 $bin=(Resolve-Path -LiteralPath $CliLinkDirectory).Path
 Test-WorkshopPath $bin
 $link=Join-Path $bin 'mw.exe'
 if (Test-Path -LiteralPath $link) {
  if ((Get-Item -LiteralPath $link).LinkTarget -ne $cli) {throw 'Existing mw.exe preserved.'}
 } else {
  $null=New-Item -ItemType SymbolicLink -Path $link -Target $cli
 }
}
function Set-WorkshopShortcut([string] $Location) {
 $path=Join-Path $Location 'Mod Workshop.lnk'
 $lnk=(New-Object -ComObject WScript.Shell).CreateShortcut($path)
 if ((Test-Path -LiteralPath $path) -and $lnk.TargetPath -ne $studio) {throw "Existing shortcut preserved at $path"}
 $lnk.TargetPath=$studio
 $lnk.IconLocation="$studio,0"
 $lnk.WorkingDirectory=$dest
 $lnk.Description='Open the asset library and creative workstation'
 $lnk.Save()
}
if ($StartMenu) {Set-WorkshopShortcut ([Environment]::GetFolderPath('Programs'))}
if ($DesktopShortcut) {Set-WorkshopShortcut ([Environment]::GetFolderPath('DesktopDirectory'))}
$version=& $cli --version
if ($LASTEXITCODE) {throw 'Installed CLI failed.'}
[pscustomobject]@{Studio=$studio;CLI=$cli;Version=$version;Updated=$pending.Count;Verified=$files.Count;Receipt=$receipt}
