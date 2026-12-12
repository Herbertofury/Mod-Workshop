# Build an uninstalled test entry point against the staged Noxviola host. Only
# approved anonymous login pages can be displayed. No input can be submitted.
param(
 [Parameter(Mandatory=$true)]
 [ValidateSet('open3dlab','smutbase','sfmlab')] [string] $Site
)
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/..").Path
Set-Location $root
$stage="$root/target/nox-build/native/hermes"
$src="$stage/apps/hermes-desktop/src"
$man="$stage/apps/hermes-desktop/Cargo.toml"
if (!(Test-Path "$src/workshop_site.rs")) { throw 'Build the host first' }
if ((Get-FileHash "$PSScriptRoot/nox-site-policy.rs").Hash -ne (Get-FileHash "$stage/crates/talaria-servo/src/workshop_site.rs").Hash) {throw 'Host policy changed. Rebuild first.'}
$program=[IO.File]::ReadAllText("$src/main.rs")
$signature='fn main() -> Result<(), Box<dyn Error>> {'
if (!$program.Contains($signature)){throw 'Host layout changed'}
$program=$program.Replace($signature,@'
#[path="workshop_form_check.rs"]
mod workshop_form_check;

fn main() -> Result<(), Box<dyn Error>> {
    if run_content_process_if_requested()? { return Ok(()); }
    if std::env::args().nth(1).as_deref()!=Some("--anonymous-sign-in-layout"){
        return Err("Missing test flag".into());
    }
    workshop_form_check::run()
}

#[allow(dead_code)]
fn original_main() -> Result<(), Box<dyn Error>> {
'@)
# The normal host binary is always a separate Cargo target.
[IO.File]::WriteAllText("$src/form_check_main.rs",$program)
Copy-Item -LiteralPath "$PSScriptRoot/nox-form-check.rs" -Destination "$src/workshop_form_check.rs" -Force
$original=[IO.File]::ReadAllBytes($man)
$lock=[IO.File]::ReadAllBytes("$stage/Cargo.lock")
if ([IO.File]::ReadAllText($man).Contains('empty-form-check')){throw 'Rebuild the host before qualification'}
try {
 $manifest=[IO.File]::ReadAllText($man).Replace('[dependencies]',"[dependencies]`ntempfile='3'")
 [IO.File]::WriteAllText($man,$manifest+@'

[[bin]]
name="empty-form-check"
path="src/form_check_main.rs"
'@)
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_DEV_INCREMENTAL='false'
cargo build --offline --manifest-path "$stage/Cargo.toml" --target-dir "$root/target/noxviola" -p hermes-desktop --bin empty-form-check -j 6 --message-format short
if ($LASTEXITCODE){throw 'Qualification binary failed'}
} finally {
 [IO.File]::WriteAllBytes($man,$original)
 [IO.File]::WriteAllBytes("$stage/Cargo.lock",$lock)
}
& "$root/target/noxviola/debug/empty-form-check.exe" --anonymous-sign-in-layout $Site
if ($LASTEXITCODE){throw 'Empty page verification failed'}
