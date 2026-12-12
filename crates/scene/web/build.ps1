# Build and validate the local browser runtime. All build output belongs under target.
[CmdletBinding()]
param(
    [string]$RustToolchain = '1.99.1',
    [string]$Bindgen = ''
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
Push-Location -LiteralPath $root
try {
    if (-not (Test-Path -LiteralPath 'storage-policy.json')) { throw 'Run from the Mod Workshop workspace.' }
    $tools = Join-Path $root 'target/mw-scene-tests'
    $wasm = Join-Path $root 'target/scene-bindgen-0.2.130'
    foreach ($path in @($tools,$wasm)) {
        New-Item -ItemType Directory -Path $path -Force | Out-Null
        if ((Get-Item -LiteralPath $path).Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Web build paths must be ordinary directories.'
        }
    }
    if (-not $Bindgen) {
        $cmd = Get-Command wasm-bindgen -ErrorAction SilentlyContinue
        if ($cmd -and ((& $cmd.Source --version) -eq 'wasm-bindgen 0.2.130')) {
            $Bindgen=$cmd.Source
        } else {
            $Bindgen = Join-Path $wasm 'wasm-bindgen.exe'
            $archive = Join-Path $wasm 'archive.tar.gz'
            $digest = '844d23f1b56097549b936dd2e0d561fadebc1e8c9e985d5068b6b919654104ad'
            if (-not (Test-Path -LiteralPath $archive)) {
                Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/wasm-bindgen/wasm-bindgen/releases/download/0.2.130/wasm-bindgen-0.2.130-x86_64-pc-windows-msvc.tar.gz' -OutFile $archive
            }
            if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $digest) { throw 'Unexpected bindgen archive digest.' }
            tar -xzf $archive -C $wasm --strip-components 1 'wasm-bindgen-0.2.130-x86_64-pc-windows-msvc/wasm-bindgen.exe'
            if ($LASTEXITCODE) { throw 'Could not extract the verified wasm-bindgen CLI.' }
        }
    }
    if ((& $Bindgen --version) -ne 'wasm-bindgen 0.2.130') { throw 'Use wasm-bindgen 0.2.130.' }
    foreach ($file in @('package.json','package-lock.json')) {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination (Join-Path $tools $file)
    }
    npm.cmd ci --prefix $tools --cache "$tools/npm-cache" --ignore-scripts --no-audit --no-fund --no-update-notifier --prefer-offline
    if ($LASTEXITCODE) { throw 'Pinned web dependencies did not install.' }
    cargo "+$RustToolchain" build --locked -p mw-scene --target wasm32-unknown-unknown --release
    if ($LASTEXITCODE) { throw 'WebAssembly build failed.' }
    & $Bindgen --target web --out-dir "$wasm/web" target/wasm32-unknown-unknown/release/mw_scene.wasm
    if ($LASTEXITCODE) { throw 'WebAssembly bindings failed.' }
    node "$PSScriptRoot/assemble.mjs" $RustToolchain
    if ($LASTEXITCODE) { throw 'Runtime packaging failed.' }
}
finally {
    Pop-Location
}
