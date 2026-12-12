# Apply the Windows delta only to disposable build inputs from the pinned upstream.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/..").Path
Set-Location $root
$pin = '1839a90d42a20731469970e4b3de0bb4792db7b9'
$homeDir = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME/.cargo" }
$checkout = (Resolve-Path "$homeDir/git/checkouts/noxviola*/1839a90").Path
if ((git -C $checkout rev-parse HEAD) -ne $pin) { throw 'Build mw --features noxviola-browser first' }
$stage = (New-Item -ItemType Directory -Force "$root/target/nox-build").FullName
git -C $checkout archive --format=tar --output="$stage/native.tar" HEAD native/core native/hermes
if ($LASTEXITCODE) { throw 'Noxviola source archive failed' }
tar -xf "$stage/native.tar" -C "$stage"
if ($LASTEXITCODE) { throw 'Noxviola source extraction failed' }
$manifest = "$stage/native/hermes/Cargo.toml"
if (!(Test-Path "$homeDir/registry/src/*/servo-paint-api-0.7.0")) {
 cargo fetch --locked --manifest-path $manifest --target x86_64-pc-windows-msvc
 if ($LASTEXITCODE) { throw 'Dependency fetch failed' }
}
$paint = (Resolve-Path "$homeDir/registry/src/*/servo-paint-api-0.7.0").Path
$null = New-Item -ItemType Directory -Force "$stage/paint"
Get-ChildItem -LiteralPath $paint -Force | Copy-Item -Destination "$stage/paint" -Recurse -Force
function Set-WorkshopDelta([string] $path,[string] $before,[string] $after) {
 $data = [IO.File]::ReadAllText($path).Replace("`r`n","`n")
 if (!$data.Contains($before)) { throw "Unexpected source in $path" }
 [IO.File]::WriteAllText($path,$data.Replace($before,$after))
}
Set-WorkshopDelta $manifest '[patch.crates-io]' "[patch.crates-io]`nservo-paint-api = { path = '../../paint' }"
Set-WorkshopDelta "$stage/paint/rendering_context.rs" 'let gleam_gl = {' "let gleam_gl = {`n            #[cfg(target_os = `"windows`")]`n            device.make_context_current(&context)?;"
$entry = "$stage/native/hermes/apps/hermes-desktop/src/main.rs"
Set-WorkshopDelta $entry "if let Some(window) = weak_window_for_rendering.upgrade() {`n                    window.set_web_view_texture(Image::default());`n                }" '// Texture cleared before hide, outside the Slint teardown callback.'
Set-WorkshopDelta $entry 'if let Err(error) = window.hide()' 'window.set_web_view_texture(Image::default()); if let Err(error) = window.hide()'
Set-WorkshopDelta $entry '    let host_launch = if std::env::args_os().nth(1).as_deref()' ([IO.File]::ReadAllText("$PSScriptRoot/nox-first.rs").TrimEnd())
Set-WorkshopDelta $entry 'let close_flag = Rc::clone(&close_requested);' (([IO.File]::ReadAllText("$PSScriptRoot/nox-control.rs"))+"    let close_flag = Rc::clone(&close_requested);")
Set-WorkshopDelta $entry 'save_timer.stop();' 'drop(managed_timer); save_timer.stop();'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_DEV_INCREMENTAL = 'false'
cargo build --manifest-path $manifest --target-dir "$root/target/noxviola" -p hermes-desktop -j 6
if ($LASTEXITCODE) { throw 'Noxviola build failed' }
$exe="$root/target/noxviola/debug/hermes-desktop.exe"
(Get-FileHash $exe).Hash.ToLowerInvariant() | Set-Content "$root/target/noxviola/debug/host.sha256" -Encoding ascii
