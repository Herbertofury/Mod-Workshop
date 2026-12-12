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

**Next:** real renderer qualification, profile lock and isolation checks, normal navigation/downloads, then dock/undock native views, split screen, permissions, focus/IME, audio/video, extensions, verified asset downloads and project/Academy workflows. Retain equivalent functionality and a known-good compatibility backend until native promotion passes. See the canonical Noxviola host contract and MO2R reference paths.

### Verification boundary

The Windows Rust test lane passed with the SDK enabled and disabled, including direct subprocess checks for refusal, privacy and exact manifest/lock agreement. Reproduce with `cargo test --locked --workspace` and `cargo test --locked --workspace --features noxviola-browser`. Strict Clippy must pass in both modes. The check is a host-only adapter; Noxviola still owns all validation and wire encoding. No replacement browser or automatic update is introduced.
