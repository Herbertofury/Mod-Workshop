# Noxviola browser integration

[Home](Home.md) · [Studio & Runtime](Studio-and-Runtime.md) · [Canonical Noxviola technology contract](https://github.com/Herbertofury/Noxviola/blob/main/docs/SHARED-BROWSER-TECHNOLOGY.md)

Mod Workshop uses Noxviola as the single browser-technology upstream. Keep browser-specific functionality, native engine and general fixes there; Workshop owns project docking, asset provenance, game profiles and authoring actions. Generic improvements from Workshop return upstream and then to every other compatible consumer.

**Checked SDK boundary:** The default build works without the optional host. The opt-in build compiles the [exact shared Rust source](https://github.com/Herbertofury/Noxviola/commit/1839a90d42a20731469970e4b3de0bb4792db7b9) into the CLI. This source line is not the standalone Rust reader or proof of a running browser. The pinned SDK is GPL-3.0-only. Review licensing before distribution.

### Validate a request without launching anything

Check the compiled feature and source revision first. Run from the repository root. `--json` selects one line suitable for automation. The status command intentionally still works when the optional feature is absent.

```sh
cargo run --locked -p mw -- browser status --json
cargo run --locked -p mw --features noxviola-browser -- browser status --json
```

For a private, non-navigating preflight, pipe **one UTF-8 JSON object** to the feature-enabled command, then close stdin. The root must be absolute for the current OS. No directory has to exist for this syntax check. Do not include sign-in material or private links.

**Windows PowerShell**

```powershell
'{"version":1,"consumer":"mod-workshop","profile":"creator","data_root":"C:/Demo/Workshop","url":"https://example.invalid/catalog"}' | cargo run --locked -q -p mw --features noxviola-browser -- browser check --json
```

**Linux**

```sh
printf '%s\n' '{"version":1,"consumer":"mod-workshop","profile":"creator","data_root":"/tmp/workshop-example","url":"https://example.invalid/catalog"}' | cargo run --locked -q -p mw --features noxviola-browser -- browser check --json
```

Expected: `request_verified: true`, protocol 1 and the exact source revision. The CLI decodes, serializes and decodes again through Noxviola's bounded codec. It checks the Workshop consumer identity without accessing the vault, profile directory, renderer or network. `launched`, `profile_checked` and `rendering_verified` stay false. A bad version, other consumer, nonportable identifier, relative root, invalid URL, unknown field or payload above 1 MiB returns a nonzero exit with a compact error on stderr. A feature-disabled build explains how to enable the host.

### Open only a separately qualified renderer

The following is a **template**, not part of the non-navigating preflight. It needs a separately verified, compatible executable and a real, app-owned directory.

```sh
cargo run --locked -p mw --features noxviola-browser -- browser open --executable /absolute/path/to/verified-hermes --expected-sha256 VERIFIED_SHA256 --data-root /absolute/existing/workshop-owned/root --profile creator https://example.com
```

Build the matching Noxviola native candidate first and supply its independently verified digest. Use a trusted binary location and app-owned existing root. The host request is sent through stdin; URL must be credential-free HTTP(S). The separate native host uses a namespaced data directory and the existing Noxviola session lock. It must not borrow a personal browser profile. A successful exit is not rendering/compatibility proof. License review is required before distributing the linked GPL-3.0-only core.

### Windows Studio preview

Build with PowerShell 7 using `./scripts/build-browser.ps1` after fetching the pinned core. The script stages only the pinned native components under the ignored build root. It applies the reviewed Workshop delta, then records a local SHA-256. Use `./scripts/install-local.ps1 -WithBrowser` with the chosen installation directory. The installation receipt and registered Noxviola binding must agree. A local digest is an integrity check. Public distribution and code signing are separate work.

The **Browser** workspace displays two independently navigable Noxviola panes with separate profiles. Try the tab strip, back and forward, zoom, pinning and restoring a public page. A recognized source URL can be sent to discovery. Noxviola supplies the page engine, tab controller, profile lock and session storage. Workshop owns the GPUI surface, frame budget, layout and asset actions. Public history and bookmarks require an encrypted profile.

For sign-in use **Accounts**, select a site profile, then choose **Sign in**. When returning, choose **Visit**. Private network sources require a separate opt-in. The site window runs inside Workshop as a native Noxviola child and receives user input directly. It accepts the initial reviewed site route, size changes and close. Only fixed window and page lifecycle notifications return to the parent. No private frame stream, form input, document inspection, login status inference or cookie export is exposed. Site data uses a distinct EFS-encrypted directory per origin and profile on Windows. Only browser-managed state survives, without saving private tab URLs or titles. External links use separate browser profiles. Refer to the [account walkthrough](https://github.com/Herbertofury/Mod-Workshop/blob/feature/native-asset-library/docs/workshop-browser.md).

The pinned build uses Servo multiprocess mode with its OS content sandbox disabled. This is an experimental compatibility preview. Use the external browser for high-assurance sessions, unsupported redirects, popups, unsupported site checks or downloads. Do not send account forms to the public preview.

### Content filtering

The host uses its own [Brave adblock-rust](https://github.com/brave/adblock-rust) component with the six network lists in [the pinned manifest](https://github.com/Herbertofury/Mod-Workshop/blob/feature/native-asset-library/spec/noxviola-filters.json). The build verifies the engine lock and every SHA-256. Use `./scripts/build-browser.ps1 -BundledFilters` for the original offline snapshot. Workshop imposes no additional subresource allowlist on account pages. The account chrome displays the live HTTPS origin on provider redirects. Its **Ad block** switch applies to this site profile. The public browser has a separate switch.

### Independent renderer tests

Run in the Windows checkout after building the host. The last check displays a temporary native window with a local fixture and no personal data.

```powershell
cargo test --locked -p mw-sdk --lib browser::dock::qualification::loopback_surface_lifecycle -- --ignored
cargo build --locked -p mod-workshop --features render-check
./target/debug/mod-workshop.exe --check-site
Get-Content target/site-check.json
```

The public fixture exercises colored frames, resizing, typing, masked input, a checkbox, form submission, filter switching and restart. The account test uses a disposable loopback origin. A first-party test form sets a short-lived persistent marker. The server confirms absence on the initial request, presence after browser restart and absence for a different profile. The test also checks parent attachment, actual painting, geometry changes, a blocked navigation outside the fixture and process exits. It never contacts real account endpoints. A success does not establish that a particular website accepted a user's login.

For a separate online layout check, run `./scripts/test-browser-form.ps1 -Site open3dlab` using the staged renderer. The other choices are `sfmlab` and `smutbase`. Review the empty-page image in `target/tmp`. The test creates a new profile, provides no input and stops on a redirect. Only the test binary supports the check.

Remaining proof includes provider-by-provider sign-in and return, browser downloads and permissions, media, IME, extensions, multiple monitor transitions and recovery. Keep the upstream pinned until its release and compatibility tests justify an upgrade.

### Verification boundary

The Windows Rust test lane passed with the SDK enabled and disabled, including direct subprocess checks for refusal, privacy and exact manifest/lock agreement. Reproduce with `cargo test --locked --workspace` and `cargo test --locked --workspace --features noxviola-browser`. Strict Clippy must pass in both modes. The check is a host-only adapter; Noxviola still owns all validation and wire encoding. No replacement browser or automatic update is introduced.
