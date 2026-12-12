# Apply the Windows delta only to disposable build inputs from the pinned upstream.
param([switch] $BundledFilters)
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
& "$PSScriptRoot/verify-browser-filters.ps1" -Bundled:$BundledFilters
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
# Host-only inherited pipe. Keep the original standalone browser entry points.
$appManifest = "$stage/native/hermes/apps/hermes-desktop/Cargo.toml"
Set-WorkshopDelta $appManifest '[dependencies]' "[dependencies]`nserde_json = '1'`nurl.workspace = true"
$servo = "$stage/native/hermes/crates/talaria-servo/src"
Copy-Item -LiteralPath "$PSScriptRoot/nox-policy.rs" -Destination "$servo/workshop_policy.rs" -Force
Copy-Item -LiteralPath "$PSScriptRoot/nox-surface.rs" -Destination "$stage/native/hermes/apps/hermes-desktop/src/workshop_surface.rs" -Force
Set-WorkshopDelta "$servo/lib.rs" 'mod adblocker;' "mod workshop_policy;`npub use workshop_policy::workshop_public_url;`nmod adblocker;"
Set-WorkshopDelta "$servo/runtime.rs" 'impl servo::WebViewDelegate for BrowserDelegate {' @'
impl servo::WebViewDelegate for BrowserDelegate {
    fn request_navigation(&self, _:servo::WebView, request:servo::NavigationRequest) {
        let flag=std::env::args_os().nth(1);
        let flag=flag.as_deref().and_then(|s|s.to_str()).unwrap_or_default();
        let fixture=flag=="--mw-fixture-v1";
        if (fixture||matches!(flag,"--mw-surface-v1"|"--mw-public-pages-v1")) && !crate::workshop_public_url(&request.url,fixture){
            request.deny();
        } else { request.allow(); }
    }
'@
Set-WorkshopDelta $entry 'mod session;' "mod session;`nmod workshop_surface;`nsurfman::declare_surfman!();"
Set-WorkshopDelta $entry '    let managed = std::env::args().nth(1).as_deref()' @'
    if let Some(flag)=std::env::args().nth(1)
        && matches!(flag.as_str(),"--mw-surface-v1"|"--mw-fixture-v1"){
        return workshop_surface::run(flag=="--mw-fixture-v1");
    }
    let managed = std::env::args().nth(1).as_deref()
'@
# Noxviola renders and receives all account input directly in a native child.
# Workshop only sends geometry and receives one of a few static lifecycle words.
$desktop = "$stage/native/hermes/apps/hermes-desktop/src"
$chrome = "$stage/native/hermes/crates/hermes-ui/ui/main-window.slint"
Copy-Item -LiteralPath "$PSScriptRoot/nox-site.rs" -Destination "$desktop/workshop_site.rs" -Force
Copy-Item -LiteralPath "$PSScriptRoot/../spec/account-routes.json" -Destination "$desktop/workshop_routes.json" -Force
Copy-Item -LiteralPath "$PSScriptRoot/nox-site-policy.rs" -Destination "$servo/workshop_site.rs" -Force
Set-WorkshopDelta $appManifest '[dependencies]' @'
[dependencies]
windows-sys = { version="0.61.2", features=["Win32_Foundation", "Win32_Storage_FileSystem", "Win32_UI_WindowsAndMessaging"] }
'@
Set-WorkshopDelta "$servo/lib.rs" 'mod workshop_policy;' @'
mod workshop_site;
pub use workshop_site::{set_site,site_blocked,filtering,set_filtering};
mod workshop_policy;
'@
Set-WorkshopDelta "$servo/runtime.rs" 'let flag=std::env::args_os().nth(1);' @'
        if !crate::workshop_site::site_navigation(&request.url){request.deny();return;}
        let flag=std::env::args_os().nth(1);
'@
Set-WorkshopDelta "$servo/adblocker.rs" '        let source_url = load' @'
        // The loopback-only qualification process cannot leave its test site.
        // Live subresources have no Workshop whitelist or extra site rules.
        if crate::workshop_site::outside_fixture(&load.request().url) {
            let blocked=load.request().url.clone();
            load.intercept(WebResourceResponse::new(blocked)).cancel();
            return;
        }
        if !crate::filtering() {return;}
        let source_url = load
'@
Set-WorkshopDelta "$servo/adblocker.rs" 'ad and tracker blocking enabled with the Brave default filter snapshot' 'Brave network filter module available'
Set-WorkshopDelta "$servo/adblocker.rs" 'blocked the first ad or tracker resource: {blocked_url}' 'matched the first Brave network rule'
Set-WorkshopDelta "$servo/adblocker.rs" 'blocked web resource #{blocked_count}: {blocked_url}' 'Brave network rule match #{blocked_count}'
Set-WorkshopDelta "$servo/adblocker.rs" 'could not classify web resource for ad blocking: {url}' 'could not classify web resource for ad blocking'
Set-WorkshopDelta $entry 'mod workshop_surface;' "mod workshop_surface;`nmod workshop_site;"
Set-WorkshopDelta $entry '        .backend_name("winit".to_owned())' @'
        .backend_name("winit".to_owned())
        .with_winit_window_attributes_hook(workshop_site::attach)
'@
Set-WorkshopDelta $entry '    let window = MainWindow::new()?;' @'
    let window = MainWindow::new()?;
    if site {workshop_site::setup_chrome(&window,&data_dir);}
    let restored=if site {noxviola_core::Session::default()}else{restored};
'@
Set-WorkshopDelta $entry 'controller.borrow_mut().open_tab_with_url(&request.url)?;' @'
if site{
    let id=controller.borrow().active_tab_id();
    controller.borrow_mut().handle_event(id, BrowserEvent::AddressChanged{url:request.url.clone()});
}else{controller.borrow_mut().open_tab_with_url(&request.url)?;}
'@
Set-WorkshopDelta $entry 'session: controller.session_snapshot(),' 'session: if site {noxviola_core::Session::default()}else{controller.session_snapshot()},'
Set-WorkshopDelta $entry '.map(|_| controller.borrow().session_snapshot());' '.map(|_|if site{noxviola_core::Session::default()}else{controller.borrow().session_snapshot()});'
Set-WorkshopDelta $entry 'Ok(image) => window.set_web_view_texture(image),' 'Ok(image) => {window.set_web_view_texture(image);workshop_site::painted()},'
Set-WorkshopDelta $entry 'let state = controller.active_state();' @'
    let state = controller.active_state();
    if workshop_site::active() {
        window.set_workshop_origin(workshop_site::origin(state.url()).into());
        workshop_site::load(state.load_state(),state.url());
    }
'@
Set-WorkshopDelta $entry '    let shortcut = if primary && character.as_deref() == Some("l") {' @'
    if workshop_site::active() && primary
        && (matches!(character.as_deref(),Some("l"|"t"|"w"))
            || matches!(event.logical_key,Key::Named(winit::keyboard::NamedKey::Tab))) {
        return true;
    }
    let shortcut = if primary && character.as_deref() == Some("l") {
'@
Set-WorkshopDelta $entry '                            .queue_command(BrowserCommand::KeyboardInput(keyboard_input));' @'
                            .queue_command(BrowserCommand::KeyboardInput(keyboard_input));
                        if workshop_site::active() {
                            window.window().request_redraw();
                            return EventResult::PreventDefault;
                        }
'@
Set-WorkshopDelta $entry 'window.on_navigate(move |address| {' 'window.on_navigate(move |address| {if workshop_site::active(){return;}'
Set-WorkshopDelta $entry 'window.on_new_tab(move || {' 'window.on_new_tab(move || {if workshop_site::active(){return;}'
Set-WorkshopDelta $chrome '    in property <[BrowserTab]> tabs;' @'
    in property <string> workshop-origin: "";
    in property <bool> filtering: true;
    callback toggle-filtering;
    in property <[BrowserTab]> tabs;
'@
Set-WorkshopDelta $chrome 'title: page-title + " — Noxviola";' 'title: workshop-origin == "" ? page-title + " — Noxviola" : workshop-origin + " — Mod Workshop";'
Set-WorkshopDelta $chrome 'height: 42px;' 'height: root.workshop-origin == "" ? 42px : 0px; visible: root.workshop-origin == ""; clip: true;'
Set-WorkshopDelta $chrome 'text <=> root.address;' 'text <=> root.address; visible: root.workshop-origin == ""; read-only: root.workshop-origin != "";'
Set-WorkshopDelta $chrome '                    address-input := TextInput {' @'
                    if root.workshop-origin != "": Text {
                        x: 12px;
                        width: parent.width - 24px;
                        text: root.workshop-origin;
                        color: #e3e6ea;
                        font-size: 14px;
                        vertical-alignment: center;
                    }
                    address-input := TextInput {
'@
Set-WorkshopDelta $chrome 'background: #1a1226;' 'background: root.workshop-origin == "" ? #1a1226 : #131518;'
Set-WorkshopDelta $chrome 'background: #251c32;' 'background: root.workshop-origin == "" ? #251c32 : #0b0c0e;'
Set-WorkshopDelta $chrome 'border-color: address-input.has-focus ? #b477f2 : #463553;' 'border-color: root.workshop-origin == "" ? (address-input.has-focus ? #b477f2 : #463553) : #2b2e33;'
Set-WorkshopDelta $chrome "                            root.navigate(self.text);`n                        }`n                    }`n                }" @'
                            root.navigate(self.text);
                        }
                    }
                }
                if root.workshop-origin != "": Rectangle {
                    width: 137px;
                    height: 38px;
                    border-radius: 5px;
                    border-width: 1px;
                    border-color: shield.has-hover ? #a18862 : #363a40;
                    background: shield.has-hover ? #2c3036 : #1c1f23;
                    Text {
                        text: root.filtering ? "Ad block   •   On" : "Ad block   •   Off";
                        font-size: 13px;
                        color: root.filtering ? #f4c17b : #c5cbd3;
                        horizontal-alignment: center;
                        vertical-alignment: center;
                    }
                    shield := TouchArea {
                        accessible-role: button;
                        accessible-label: root.filtering ? "Pause Brave network filters for this profile" : "Enable Brave network filters for this profile";
                        mouse-cursor: pointer;
                        clicked => { root.toggle-filtering(); }
                    }
                }
'@
# Windows surfman supplies a real adapter for the offscreen generic surface.
Set-WorkshopDelta "$stage/paint/rendering_context.rs" 'let adapter = connection.create_software_adapter()?;' 'let adapter = connection.create_adapter().or_else(|_| connection.create_software_adapter())?;'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_DEV_INCREMENTAL = 'false'
cargo build --manifest-path $manifest --target-dir "$root/target/noxviola" -p hermes-desktop --bin hermes-desktop -j 6
if ($LASTEXITCODE) { throw 'Noxviola build failed' }
$exe="$root/target/noxviola/debug/hermes-desktop.exe"
(Get-FileHash $exe).Hash.ToLowerInvariant() | Set-Content "$root/target/noxviola/debug/host.sha256" -Encoding ascii
