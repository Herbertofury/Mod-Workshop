# Dependency and content review

**Local preview, 12 December 2026.** No license has been selected for Workshop's own packages. This review records the components that the build tools selected. It neither grants permission to distribute a build nor certifies complete attribution. Preserve the notices and original license evidence when reviewing a release.

## Which packages are involved?

| Build | Normal | Additional build dependencies | External packages without a top-level notice | Of those, pinned upstream references found |
|---|---:|---:|---:|---:|
| Windows desktop and CLI, default | 498 | 22 | 18 | 16 |
| Windows desktop and CLI with the optional browser feature | 499 | 22 | 19 | 16 |
| Separate Noxviola preview host | 687 | 45 | 135 | 5 |
| WebAssembly scene | 61 | 2 | 5 | 5 |
| npm web runtime | 14 | 0 | 0 | 0 |

These are overlapping package counts. A package and version count once per row. Cargo normal edges include procedural macros and local roots. An additional build dependency appears only after including build edges. npm excludes development dependencies. These graphs describe what Cargo or npm resolves. Inspect the actual bundled code, native libraries, generated files and assets separately.

The Windows workspace and WebAssembly scene used Cargo.lock SHA-256 `656793834307889157d9694e153d7519e65ca0b574119cf3f05bd3bfbfd6b23c`. The patched host used `5bf9c703e20aa4c5b70917650b3f8fe2e1fd958968818485a1235fc564116768`. The web package lock was `bf9766ff491aff508f0a1095796ef1c0d4ba077ecdff1a073fc7d8d560144995`. Re-evaluate the affected row whenever a pin, local patch, build target, toolchain or feature changes.

## Release decisions still needed

- **Desktop.** All seven Workshop package manifests lack a license declaration. The default Windows graph includes `option-ext` under MPL-2.0, `webpki-roots` under CDLA-Permissive-2.0 and packages with multiple concurrent license terms. Inspect bundled fonts, icon sets, Unicode data, native libraries and third-party subdirectories in addition to each top-level license. The [GPUI comparison](native-comparison.md) used three separate benchmark packages. Only the product build graph applies to the delivered application.
- **Missing texts.** A [pinned source reference list](../spec/package-notices.json) identifies 25 repository-root files at 13 revisions for 16 of the 18 external desktop packages where a local root notice was absent. Each package record matches a version and registry archive hash. Each file was checked against its exact Git blob. Review which notices apply to the package. For example, AccessKit carries a separate Chromium notice and GPUI Kit has separate documentation terms. Two packages still need exact notice recovery. [mac 0.1.1](https://docs.rs/crate/mac/0.1.1) has a README license declaration and lacks release commit metadata. [seahash 4.1.0](https://docs.rs/crate/seahash/4.1.0) identifies commit `94b632aeac099031c373599313d5b5f0acbbaec0`, but the repository could not be read at review time.
- **Browser.** Enabling `mw/noxviola-browser` adds [noxviola-core 0.1.0](https://github.com/Herbertofury/Noxviola/blob/1839a90d42a20731469970e4b3de0bb4792db7b9/native/core/Cargo.toml) with a `GPL-3.0-only` declaration. The separate host also depends on that core. Its [Hermes workspace](https://github.com/Herbertofury/Noxviola/blob/1839a90d42a20731469970e4b3de0bb4792db7b9/native/hermes/LICENSE) declares MPL-2.0. The [host build](../scripts/build-browser.ps1) changes both Hermes and Servo paint code. Review the applicable [GPLv3 terms](https://opensource.org/license/gpl-3-0), [Mozilla's source distribution guidance](https://www.mozilla.org/en-US/MPL/2.0/FAQ/) and [Slint terms](https://slint.dev/pricing) against the actual host and intended distribution. Preserve the exact patches and corresponding sources. No Slint license option was selected by this inventory.
- **Web projects.** The [web build](../crates/scene/web/assemble.mjs) assembles its own `THIRD-PARTY.txt`. Keep it with the web package. Compare the generated list with both web rows above, including the five Rust packages that rely on repository-level references. Inspect any vendored components in the actual JavaScript bundles independently.
- **Asset sources.** The [publisher fixture](../spec/fixtures/fgda-v2026.12.01.json) is catalog metadata subject to the [publisher's data terms](https://github.com/TMHSDigital/Free-Game-Dev-Assets/blob/main/docs/data.md). Each linked work retains its own creator and terms. Read the [source integration guide](source-integrations.md) for provider restrictions and attribution. Keep private assets, credentials, user configuration, per-run logs and local library records out of public packages. A technical inspection record, purchase or download cannot establish redistribution permission.

## Reproduce from source

Run the [inventory script](../scripts/dependency-inventory.ps1) from a built workspace in PowerShell 7.2 or newer. Supply the optional switches only for configurations already provisioned. The host requires the patched source and lockfile. The web check requires its installed npm modules and WebAssembly toolchain. No application runs and no packages are downloaded by the inspection.

```powershell
./scripts/dependency-inventory.ps1
./scripts/dependency-inventory.ps1 -IncludeBrowser -IncludeWeb
```

Inspect the selected JSON and notice drafts in `target/dependency-review`. The script uses locked, offline Cargo trees for `x86_64-pc-windows-msvc` and `wasm32-unknown-unknown`. The measured toolchains were 1.100.1 and 1.99.1 respectively. It checks the installed web package names and versions and records their npm integrity fields. Cargo package pins come from the corresponding lockfile. The script does not independently authenticate all unpacked source bytes.

The draft reproduces available UTF-8 notices up to 4 MiB in each package root and deduplicates them by SHA-256. It ignores linked paths and records unresolved cases. It never automatically accepts one license alternative, appends missing license texts from the network or infers applicability from a filename. Complete a final review of the exact deliverable before external redistribution.
