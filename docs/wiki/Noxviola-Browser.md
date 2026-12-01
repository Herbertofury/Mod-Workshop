# Noxviola browser integration

[Home](Home.md) · [Studio & Runtime](Studio-and-Runtime.md) · [Canonical Noxviola technology contract](https://github.com/Herbertofury/Noxviola/blob/main/docs/SHARED-BROWSER-TECHNOLOGY.md)

Mod Workshop uses Noxviola as the single browser-technology upstream. Keep browser-specific functionality, native engine and general fixes there; Workshop owns project docking, asset provenance, game profiles and authoring actions. Generic improvements from Workshop return upstream and then to every other compatible consumer.

**Current candidate:** the CLI contains an opt-in direct dependency on [the exact shared native host source](https://github.com/Herbertofury/Noxviola/commit/2122e9f14f844fbbb8b4d2dd00a24e7b59382787). The default CLI still works without activating it. This is an unverified separate native process-host candidate, not a finished embedded browser. No production renderer or local game-runtime proof exists yet.

```sh
cargo run -p mw -- browser status
cargo test -p mw --features noxviola-browser
cargo run -p mw --features noxviola-browser -- browser open --executable /absolute/path/to/verified-hermes --expected-sha256 VERIFIED_SHA256 --data-root /absolute/existing/workshop-owned/root --profile creator https://example.com
```

Build the matching Noxviola native candidate first and supply its independently verified digest. Use a trusted binary location and app-owned existing root. The host request is sent through stdin; URL must be credential-free HTTP(S). The separate native host uses a namespaced data directory and the existing Noxviola session lock. It must not borrow a personal browser profile. A successful exit is not rendering/compatibility proof. License review is required before distributing the linked GPL-3.0-only core.

**Next:** real native compilation, profile lock and isolation checks, normal navigation/downloads, then dock/undock native views, split screen, permissions, focus/IME, audio/video, extensions, verified asset downloads and project/Academy workflows. Retain equivalent functionality and a known-good compatibility backend until native promotion passes. See the canonical Noxviola host contract and MO2R reference paths.
