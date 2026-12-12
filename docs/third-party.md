# Dependency and content review

**Local preview, 12 December 2026.** No license has been selected for Workshop's own packages. This review records the components that the build tools selected. It neither grants permission to distribute a build nor certifies complete attribution. Preserve the notices and original license evidence when reviewing a release.

## Which packages are involved?

| Build | Normal | Additional build dependencies | External packages without a top-level notice | Of those, pinned upstream references found |
|---|---:|---:|---:|---:|
| Windows desktop and CLI, default | 507 | 22 | 31 | 29 |
| Windows desktop and CLI with the optional browser feature | 508 | 22 | 32 | 29 |
| Separate Noxviola preview host | 687 | 45 | 135 | 5 |
| WebAssembly scene | 61 | 2 | 5 | 5 |
| npm web runtime | 14 | 0 | 0 | 0 |

These are overlapping package counts. A package and version count once per row. Cargo normal edges include procedural macros and local roots. An additional build dependency appears only after including build edges. npm excludes development dependencies. These graphs describe what Cargo or npm resolves. Inspect the actual bundled code, native libraries, generated files and assets separately.

The Windows workspace and WebAssembly scene used Cargo.lock SHA-256 `f0769d9cf9fe24d77bdb9c6e8b47e1a5a66fe587333e41bcc43875dfad417f3d`. The patched host used `d47e51190510f1b733a16295fafd7fb8980feac469ba8243dbfd6c605081f3d9`. The disposable empty-form test used `d864c96d9a4a14211bf42751aac47b314daac7613112542db0d73f4a57d125ba`. Only the direct `hermes-desktop` dependency on `tempfile` differs between these lockfiles. Both selected the same 732 package records. The web package lock was `bf9766ff491aff508f0a1095796ef1c0d4ba077ecdff1a073fc7d8d560144995`. Re-evaluate the affected row whenever a pin, local patch, build target, toolchain or feature changes.

## Release decisions still needed

- **Desktop.** All eight Workshop package manifests, including the shared `mw-blend` thumbnail reader, lack a license declaration. The default Windows graph includes `option-ext` under MPL-2.0, `webpki-roots` under CDLA-Permissive-2.0 and packages with multiple concurrent license terms. Inspect bundled fonts, icon sets, Unicode data, native libraries and third-party subdirectories in addition to each top-level license. The [GPUI comparison](native-comparison.md) used three separate benchmark packages. Only the product build graph applies to the delivered application.
- **Missing texts.** A [pinned source reference list](../spec/package-notices.json) identifies 26 repository-root files at 14 revisions for 29 of the 31 external desktop packages where a local root notice was absent. Each package record matches a version and registry archive hash. Each file was checked against its exact Git blob. Thirteen Symphonia 0.5.5 packages share one upstream [MPL-2.0 notice](https://github.com/pdeljanov/Symphonia/blob/6d533f26150953a882a6a111ebd13f0abf7129d5/LICENSE). Review which notices apply to the package. For example, AccessKit carries a separate Chromium notice and GPUI Kit has separate documentation terms. Two packages still need exact notice recovery. Both published archives matched their Cargo.lock SHA-256 values. All 12 files in [mac 0.1.1](https://docs.rs/crate/mac/0.1.1) matched the complete Git tree at [revision 66afc663](https://github.com/reem/rust-mac/tree/66afc663b68a65633ea165c742b5a9c6734581c2) by path and blob hash. Its [README](https://github.com/reem/rust-mac/blob/66afc663b68a65633ea165c742b5a9c6734581c2/README.md#license) declares MIT/Apache-2.0. The 16-file [seahash 4.1.0 archive](https://docs.rs/crate/seahash/4.1.0) declares MIT and identifies commit `94b632aeac099031c373599313d5b5f0acbbaec0`. Its publisher repository was unavailable at review time. Neither archive supplied a standalone notice file.
- **Browser.** Enabling `mw/noxviola-browser` adds [noxviola-core 0.1.0](https://github.com/Herbertofury/Noxviola/blob/1839a90d42a20731469970e4b3de0bb4792db7b9/native/core/Cargo.toml) with a `GPL-3.0-only` declaration. The separate host also depends on that core. Its [Hermes workspace](https://github.com/Herbertofury/Noxviola/blob/1839a90d42a20731469970e4b3de0bb4792db7b9/native/hermes/LICENSE) declares MPL-2.0. The [host build](../scripts/build-browser.ps1) changes Hermes and Servo paint code. It adds [desktop rendering for public pages](../scripts/nox-surface.rs) with [public navigation controls](../scripts/nox-policy.rs), a [native child window](../scripts/nox-site.rs), [site rules](../scripts/nox-site-policy.rs) and the reviewed account directory. The inventory covers the current Windows handle and site integration dependencies. Review the applicable [GPLv3 terms](https://opensource.org/license/gpl-3-0), [Mozilla's source distribution guidance](https://www.mozilla.org/en-US/MPL/2.0/FAQ/) and [Slint terms](https://slint.dev/pricing) against the actual host and intended distribution. Preserve the exact patches and corresponding sources. No Slint license option was selected by this inventory.
- **Web projects.** The [web build](../crates/scene/web/assemble.mjs) assembles its own `THIRD-PARTY.txt`. Keep it with the web package. Compare the generated list with both web rows above, including the five Rust packages that rely on repository-level references. Inspect any vendored components in the actual JavaScript bundles independently.
- **Asset sources.** The [publisher fixture](../spec/fixtures/fgda-v2026.12.01.json) is catalog metadata subject to the [publisher's data terms](https://github.com/TMHSDigital/Free-Game-Dev-Assets/blob/main/docs/data.md). Each linked work retains its own creator and terms. Read the [source integration guide](source-integrations.md) for provider restrictions and attribution. Keep private assets, credentials, user configuration, per-run logs and local library records out of public packages. A technical inspection record, purchase or download cannot establish redistribution permission.

## Network filtering in the optional browser

The [filter manifest](../spec/noxviola-filters.json) records both available snapshots, every SHA-256, source artifact name and the Rust engine pin. The [verifier](../scripts/verify-browser-filters.ps1) checks these inputs at build time. The [native build](https://github.com/Herbertofury/Noxviola/blob/1839a90d42a20731469970e4b3de0bb4792db7b9/native/hermes/crates/talaria-servo/build.rs) compiles network rules into a single data file that the host embeds. Disabling filtering at runtime leaves that compiled data in the host.

The local review checked the archive for [Brave’s adblock 0.13.2](https://github.com/brave/adblock-rust/tree/00b19a06508ddd4f3453779f8618983421ddf32b) against the pinned checksum. Its [MPL 2.0 notice](https://raw.githubusercontent.com/brave/adblock-rust/00b19a06508ddd4f3453779f8618983421ddf32b/LICENSE) covers the engine. The data files have their own publishers and terms.

| Input | Source and notice evidence |
|---|---|
| `ublock-filters.txt` | The updated file matches [uBlock Origin uAssets](https://github.com/uBlockOrigin/uAssets/blob/c184d5e88cbfeaeb1498b98d1745562679a39977/filters/filters.txt) by Git blob. Retain the [GPL version 3 text](https://raw.githubusercontent.com/uBlockOrigin/uAssets/c184d5e88cbfeaeb1498b98d1745562679a39977/LICENSE) and the list’s own credits. |
| `easylist.txt`, `easyprivacy.txt` | Both updated headers give 12 December 2026 at 18:32 UTC. [EasyList’s terms](https://easylist.to/pages/licence.html) generally offer GPL version 3 or later, or [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) or later. Review exceptions and external contributions separately. |
| `brave-firstparty.txt`, `brave-specific.txt`, `brave-unbreak.txt` | All three updated files match the [Brave lists repository](https://github.com/brave/adblock-lists/tree/7642edefeeb43558d1044815a43551e11b96d5f7/brave-lists) by Git blob. Its [repository license](https://raw.githubusercontent.com/brave/adblock-lists/7642edefeeb43558d1044815a43551e11b96d5f7/LICENSE) is MPL 2.0. Preserve original references within the files. The last input is an unchanged 24-byte comment. |

The [updated mirror](https://github.com/brave/adblock-lists-mirror/blob/f97509f6d910fa2b9aa9b4fcde9899e1e049db31/lists/metadata.json) provided 4,398,482 bytes. The [older snapshot](https://github.com/brave/adblock-lists-mirror/blob/06c4b9dd43a7132c7a563d6a6b02db6c9ec8f0b3/lists/metadata.json) bundled with the pinned Noxviola source provided 4,393,832 bytes. Five files changed. All twelve inputs matched their mirror tree objects and the manifest digests. The metadata mapped each artifact to the corresponding original URL.

Before distributing any browser build, identify the snapshot actually embedded. Preserve its original headers, source lists, license texts, third-party credits, engine, build recipe and exact patches. Review the compiled combination against the [GPL terms](https://opensource.org/license/gpl-3-0), [MPL guidance](https://www.mozilla.org/en-US/MPL/2.0/FAQ/) and applicable list terms. Determine and document the applicable license choices, corresponding source delivery and attribution for that build. This inventory does not establish those choices or clear distribution.

## Reproduce from source

Run the [inventory script](../scripts/dependency-inventory.ps1) from a built workspace in PowerShell 7.2 or newer. Supply the optional switches only for configurations already provisioned. The host requires the patched source and lockfile. The web check requires its installed npm modules and WebAssembly toolchain. No application runs and no packages are downloaded by the inspection.

```powershell
./scripts/dependency-inventory.ps1
./scripts/dependency-inventory.ps1 -IncludeBrowser -IncludeWeb
```

Inspect the selected JSON and notice drafts in `target/dependency-review`. The script uses locked, offline Cargo trees for `x86_64-pc-windows-msvc` and `wasm32-unknown-unknown`. The measured toolchains were 1.100.1 and 1.99.1 respectively. It checks the installed web package names and versions and records their npm integrity fields. Cargo package pins come from the corresponding lockfile. The script does not independently authenticate all unpacked source bytes.

The draft reproduces available UTF-8 notices up to 4 MiB in each package root and deduplicates them by SHA-256. It ignores linked paths and records unresolved cases. It never automatically accepts one license alternative, appends missing license texts from the network or infers applicability from a filename. Complete a final review of the exact deliverable before external redistribution.
