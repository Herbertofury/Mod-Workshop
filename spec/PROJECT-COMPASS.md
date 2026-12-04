# Project Compass — one product, one organized engineering system

**Owner decision, 2026-11-30.** This is the operating map of Mod Workshop, not a second project plan. The complete `MASTER-SPEC.md` and its generated execution ledger remain binding. A scoped research or implementation checkpoint does not close the whole project.

## Find the right place in under two clicks

| Workspace | Owns | Existing authority / start here |
|---|---|---|
| Project Compass | Current scope, next ready work, blockers, acceptance evidence, source/build IDs | `MASTER-SPEC.md`, `EXECUTION-INDEX.json`, the initialized working ledger |
| Tool Lab | One canonical research directory, version and compatibility observations, competitor comparisons, disposition and proof | `tool-registry.json`, `competitive-research.md` |
| Bethesda | Record/plugin/archive editors, CK parity, runtime and release workflows | R-0001–R-0052, R-0055 onward; existing Bethesda references |
| Sims 4 | DBPF, CAS, tuning, script, lot and live-game workflows | `sims4-workspace-brief.md`; recovered Sims4Foundry oracle and its recorded tests |
| Asset Discovery | Online asset-source catalog, entitlement, acquisition, browsing | `asset-source-registry.json`; R-0095–R-0107 |
| Asset Library | Immutable full-quality masters and verified derived formats | R-0083–R-0089 and source-specific obligations |
| Live Studio | Real game sessions, docking, native editing, tests and acceleration | R-0055–R-0082; existing runtime reference |
| Game/App Studio | Original games and app design/build/export | R-0083–R-0089, R-0104, and shared studio requirements |
| Academy | Versioned, tested recipes; tutorials linked to tool and requirement IDs | `tutorials.json`, prior research, workflow receipts |
| Release Doctor | Inspect, build, package, validate, stage, test, export and publish with proof | R-0109–R-0114; exact release checks and real installed runtime |

The directory boundaries describe ownership, not separate applications or new repositories. The actual current source is an early Rust workspace with an immutable vault, CLI, game profiles, an opt-in Noxviola host dependency and an offline asset-source catalog. Do not imply the full desktop studio already exists.

## One record, many useful views

Use one stable `TOOL-###` per existing catalog row, preserving the prior identities (including source pages that are alternate documentation/distribution references). A source/alias relationship may map several records to the same actual product; do not count source rows as unique products. Extend records with dated observations, exact canonical provider IDs/refs, status, comparison purpose, source/license evidence, compatible game/host builds, relevant R-IDs, owner, test fixtures, proof receipts and next action. Keep `unknown` separate from `not applicable` and `unsupported`. Preserve stale data as historical evidence. Source observation is not execution or a verified license. A claimed feature can be a hypothesis until reproduced.

Lifecycle: **discover → source-confirm → pin release/ref → review license and dependency boundaries → compare same full workflow → select reuse / adapter / oracle / independent design → implement → runtime proof → promote / rollback**. Use priority P0 for critical blockers and strongest vertical-slice candidates, P1 for high-value feature comparisons, P2 for exploratory/legacy verification. Priority is work ordering, not a ranking of quality or permission to drop any obligation. Evidence state, not popularity or novelty, controls promotion. Maintain unique source identities; aliases remain traceable; never merge unrelated titles on name similarity.

## Weekly or on-demand research pass

Default is manual/on-demand; no background crawler or auto-updater unless explicitly requested. One requested pass: read current source/registry/ledger and prior observations; refresh exact stale/changed entries from official releases, repo commits/issues, Nexus files and changelogs, Mod The Sims threads, game/tool docs; sweep relevant new tool categories and author release lists; reconcile candidate counts, duplicates and rejected/unresolved leads; record date, source and exact version only when established; immediately implement/test the strongest ready shared improvement. Do not reopen unchanged work or download/install tools simply because they were mentioned. Use shared Athena acquisition and Noxviola browser when available; authorized APIs/feeds, no independent crawler. User-owned assets, permissions, legitimate subscriptions and private paths remain private. Never silently replace a known-good release or execute unreviewed external installers.

## Dependency-led working order

1. Preserve current native baseline and recovery oracles. Reconcile actual game installations/tool versions and prior unfinished migrations.
2. Establish typed shared format/record/asset identity, deterministic package and release validation, native CLI and real runtime seam. Validate one end-to-end Skyrim mod, one FO4 mod, one Starfield mod, one Sims package and one shared asset path as existing requirements prescribe.
3. Run direct competitor experiments: Release Doctor vs SkyrimModToolkit/Fallout 4 Forge/houseCARL; live picker vs What Am I Looking At/DevBench; native asset preview vs Skyrim Universal Viewer 2; game startup trace vs NextGen Disk Cache/Liftoff; DBPF/CAS vs Sims 4 Editor, current Studio and Blender tool suite. Match exact inputs/versions and preserve all outputs, findings and actions.
4. Promote only evidence-backed shared capabilities. Expand full prior requirement matrix; use same working engine, no competing codebase. Every improvement has an upstream disposition (Noxviola/Athena/Modding-Knowledge or Workshop domain owner).
5. Show real results, fix regressions and carry forward exact next step. Keep current docs and live Wiki generated or validated from canonical state; avoid a separate duplicated backlog.

## Quality and evidence gates

A comparison must identify exact upstream pin and Workshop commit, game/runtime and OS, corpus identity and count, old/new operation, test and outputs, known unsupported paths and quality/correctness results. Compare first useful output and full completion, p50/p95/p99 latency where meaningful, memory/CPU/GPU/IO, output coverage, dependency graph correctness, actual native UX and file/asset fidelity. Use the same complete workload and disclose noise/limitations. Superiority means real improved outcomes and no material regression against the best qualifying baseline, not just prettier UI or fewer checks. The original master asset is immutable; no silent deletion, unsupported format loss, viewport caps or downgraded content.

## Keep the Wiki useful

A compact Home/Start Here links directly to Tool Lab, Project Compass, Asset Discovery, Asset Library, Bethesda, Sims 4, Live Studio, Game/App Studio, Academy, Release Doctor and Development Status as the pages exist. Each page begins with current working status, exact CLI/GUI action and relevant direct upstream/evidence links. Use generated registry/ledger views and references rather than another hand-maintained truth store. Group by creator job, not arbitrary date or file dump. Mark unavailable features clearly, link exact recovery and next test; keep obsolete pages as redirects or dated archive, without breaking accepted links. Run navigation/link and schema checks. Report live Wiki publication separately from repo-side docs.

## Current known checkpoint

Mod Workshop r005 source commit `8a68a89e88131b84c9af1e3ffc6e953f16f40698`; [Windows/Ubuntu Rust CI](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46550602884) completed successfully; [Wiki sync](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46550602952) passed. The new r006 research adds 41 rows to the earlier 142 and refreshes six existing observations. No competitor binaries, CK, game installation or live adapter executed in this research pass. Continue from the exact next ready implementation requirement, not from a new discovery project.

## Revision 7 workspace routing (current)

| Workspace view | Owner / direct authority |
|---|---|
| Minecraft Workshop | R-0115, R-0117–R-0124; Enderloom owns instance/launch/Dev Kit services; Workshop owns creator authoring/asset UX. |
| Hytale Workshop | R-0116, R-0118–R-0124; versioned Hytale-specific assets, plugins and world/runtime adapters. |
| Block-game collections | R-0119–R-0122; existing Asset Discovery, immutable vault, source registry and Enderloom provider crosswalk. No duplicate catalog. |
| External creation tools | R-0118; existing dockable studio and shared asset transaction contract. |

[Current research and reuse map](block-game-research.md). The r006 canonical source commit `95ce91d5a90838a870f8822b988a743aadf4d4b2` passed [Rust CI](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46552299010) and [Wiki sync](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46552298990). Current r007 next: register the three profiles, qualify source facets, then real Enderloom service integration and actual Blockbench/Blender transaction/native game proof. No separate launcher or new repo; no background monitoring. Source-confirmed records are not executed tools.

## Revision 8 consolidation (current)

[Vault consolidation and retirement evidence](mmv-consolidation.md): R-0125–R-0132. Artifact identity belongs to the existing vault; recommendation data to Asset Discovery, historical diagnostics to Release Doctor/Tool Lab, finite and live proof to the shared TestGrid service. Enderloom owns Minecraft Dev Kit/launcher. Keep project source at canonical project owners, not a second Vault app. Retirement is blocked until all useful source, 191 branches, 23 open PRs, release history, data and native behavior are reconciled.

## Revision 9 — Web Game Studio and Performance Lab (2026-12-04)

[Game Development roadmap and source links](../docs/wiki/Game-Development.md) · R-0133–R-0144. Game Studio owns the reusable embedded editor and target web runtime; native Rust and immutable Asset Library remain canonical. P0: baseline INTA Free Roam, immediately prototype PixiJS 3D, prove shared 2D/3D scene state and one real creative edit/play/export, then broaden features. Tool Lab owns web research; Release Doctor/TestGrid owns measured quality/size/performance evidence; Asset Discovery reuses Athena/Noxviola, and validated findings may flow to Engineering Atlas under authorized scope. Each active build/PR/release runs defined evidence checks; daily/weekly development research is a requirement, not a deployed background crawler. No other scope retired.
