# Minecraft Mod Vault consolidation — canonical ownership and current checkpoint

Source: [main @52e8a4f79c298c0f9197a520ad9269dfc3eea74c](https://github.com/Herbertofury/Minecraft-Mod-Vault/tree/52e8a4f79c298c0f9197a520ad9269dfc3eea74c) and [released v0.13.0 @942f1430f4e763bac58523da7c1fafcbb16987ac](https://github.com/Herbertofury/Minecraft-Mod-Vault/tree/942f1430f4e763bac58523da7c1fafcbb16987ac). Target: [Mod Workshop](https://github.com/Herbertofury/Mod-Workshop), r007 base `cb6bee8777448f95251053da24b683e9933c943a`, exact source and Wiki CI passed [Rust](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46554848723), [Wiki](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46554848713).

## Recovered, tested, and migrated evidence

- Main tree: 2,555 tracked blobs (2,741 entries including directories), 1,993 vendored files; release tree: 2,295 blobs. Main adds/changes 275 blobs, removes none relative to release. Source release ZIP 37,936,959 bytes; verified SHA-256 `67951bc0af05d59ad9be83f18141c06d6e27c25e256a9c66daf59b31e88e2d95`. The release source remains at its existing authorized location; do not duplicate the old archive in Workshop. Release core is Go, with existing JavaScript UI. A native Rust rewrite must compare real workflows; no Go recompile attempted with incompatible installed Go 1.23.2 (source requests 1.27).
- Exact Linux v0.13.0 binary (SHA-256 `3ce260bd2c1ca12d5ecc845cf3efc09176b46db2cc008f490a66eafe19612a3f`) actually ran its old TestGrid Linux self-test in an isolated workdir. Only manifest `workingDirectory` adjusted. 3 passed: runtime-ready log, deny shell failure log, evidence file. Captured artifact 23 bytes, SHA-256 `ed8dcb81cee3421066b89208395a8a49f1fe1f4a3b8dda8902ae6123d59ec9d7`. No actual game launch. New runner is a first finite post-exit subset, not full TestGrid parity.
- Public creator observations: 4 bundles, 11 videos, 93 recommendation rows (coverage incomplete). Exact source blob IDs retained. Historical version atlas: 907 versions, 30 source evidence entries and 17 toolchain observations, snapshot August 20, 2026. Historical repair knowledge: 15 observations, 10 identity groups. Canonical Tool Lab: 426 source records; 254 imported observations, 73 attached to exact matching records, 181 new historical records. Historical URLs/alternate pages are not distinct products; not reverified on Nov 30. 125 source-confirmed records remain, 57 P0. Private source URLs redacted from public research.
- Owner-private Recommendations source last modified Oct 23; workbook 337 tabs. Complete Master Catalog export 1,797 nonblank data rows, each with original coordinates and 26 columns; preserved untouched workbook and separate owner-local JSON import. Source xlsx snapshot SHA-256 `eb3c736f712f87c0f4b96b90d4176443cd9eaccbc255340c196599d6f1a8f27c`. Do not publish raw private data or treat non-master sheets as migrated. `mw catalog items --import <private-json>` is opt-in. All other sheets remain at original owner source and need a useful-content review. No automatic external purchases/downloads.

## Ownership / reuse / test disposition

| Legacy surface | Canonical destination | Current evidence / next action |
|---|---|---|
| OmniManager, local scan, cross-store matching | Asset vault, shared provider arbitration / Enderloom | Native hash + archive inventory first slice; 84 exact Go oracle vectors; all provider arbitration, installations, update/rollback, full Bedrock and runtime remain open. |
| Creator Vault, collections, video/modpack/OCR and companion | Asset Discovery + private collections; Athena acquisition | 4 public bundles searchable, private 1,797 rows export; live creator workflows, all workbook tabs and media assets still need parity. |
| Mod Doctor, Compatibility Brain, Repair Lab | Release Doctor, Tool Lab | Historical source and repair evidence queryable; 8 historical repair cases need permission and source review; actual repair and port execution unverified. |
| Porting Lab, OmniPorter and Dev Kit Orchestrator | Workshop authoring + existing Enderloom Dev Kit | Compare pinned source and unique planner, registry, acquisition preflight and port semantics. Do not embed shell/curl wrappers as parallel engine. |
| OmniBridge, WorldForge | Shared World/Level and conversion | Exact modded-world and cross-edition corpus, reversible repair and real runtime required. |
| TestGrid | Shared Rust test service | Native finite runner and schema validator first slice. Live wait-log, TCP/Java/Bedrock/RCON, process trees, auxiliary commands, services and reports remain open. |
| Individual mod projects / open work | Existing canonical project or organized projects/minecraft/<slug> | 191 branches (100 + 91), 23 open PRs. Preserve unique source, tests, evidence and release ownership; no blind copying, merging, deletion, or closure. |
| Vendor / recovery workflow / generated output | No production duplicate | Compare licensing and required functionality; retain only needed code/evidence. Prior release already stored. |

## Native entry points introduced

- `mw asset fingerprint <file>`: streaming same-handle SHA-1, SHA-256, SHA-512, normalized CurseForge MurmurHash2.
- `mw asset inspect <archive>`: read-only complete ZIP entries and manifest observations; no extraction or execution.
- `mw catalog items [--query ...] [--import <private-json>]`: creator and optional owner-local recommendations, source counts and provenance.
- `mw catalog versions [--query ...] [--metadata]`; `mw catalog repairs [--query ...]`: historical evidence, not current compatibility authority.
- `mw testgrid validate <manifest>`; `mw testgrid run <manifest> --workspace <directory> --approve`: finite local `generic/build-or-tool` only, explicit absolute executable; post-exit supported assertions and byte-verified captures, unsupported live operations preflight-blocked. Not a security sandbox. No runtime proof claim.

## Retirement status

NOT deletion-ready. All 191 branch names and 23 PRs must be reconciled with real source/ancestry and destination evidence. Current source has release/tag, project, workflow, research, repair, companion, API and wiki surfaces. Main-only resource atlas has 110 entries; newer Dev Kit provenance has 59 items and a private registry, requiring scoped audit. Exact ref inventory is maintained at `spec/mmv-retirement-inventory.json` in the target repo once published; inventory is evidence not a second backlog. Held PRs and old repo unchanged. Check real native CI and new Wiki sync; record exact source commit and test IDs at next checkpoint. Complete R-0125–R-0132 and their leaf tests before declaring safe deletion. The user will decide deletion separately.

## Implementation checkpoint: SLR and resource packs

All 27 tracked files of the MIT-licensed SLR Shared Mana Forge 1.20.1 project have been relocated to `projects/minecraft/slr-shared-mana-forge-1.20.1/`; exact Git blob equality verified against the pinned legacy tree. Keep this as the active project source, not a duplicated app. Existing old QA/hash receipts remain historical; fresh build and game runtime are pending. The 110 resource-pack observations are now reconciled across the compact JSON and detailed source table and accessible through `mw catalog packs --query Excalibur`. No compatibility or rights claim is made from historical scores. Remaining independent projects, branch tips and live feature parity remain open.
