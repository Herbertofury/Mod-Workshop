# Project Compass

**Current milestone · Unified Asset Library**

The next release is the independent desktop library. The full editor, original games, web integration, applications, live authoring and legacy migration keep their existing acceptance requirements.

| I want to | Start here |
|---|---|
| Use the development build | [Project entry point](../README.md) · [Portable library](../docs/library-sdk.md) · [Live provider scopes](../docs/source-integrations.md) |
| See what has been demonstrated | [Qualification record](../docs/qualification.md) · [Windows component measurements](../docs/native-comparison.md) · [Development status](../docs/wiki/Development-Status.md) |
| Find a requirement or resumable task | [Master and binding prose](MASTER-SPEC.md) · [Implementation plan](EXECUTION-PLAN.json) · [Check IDs and line numbers](EXECUTION-INDEX.json) · [Printable checks](ACCEPTANCE.md) |
| Understand an earlier decision | [Decision history](DECISIONS.md) · [Migration baseline](MIGRATION-BASELINE.md) · [Tool research](COMPETITIVE-RESEARCH.md) |
| Check a provider, format or application | [Source registry](asset-source-registry.json) · [Tool registry](tool-registry.json) · [Sculta fixture](SCULTA-ASSET-PILOT.md) |

## How to read the plan

The 167 R-IDs have 417 individual checks. Start with an ID in the implementation plan and follow its covered check IDs to the index. The indexed heading through the next requirement contains its binding prose as well as its checks. The plan records origin, release, phase, dependencies, current evidence, implementation task, paths and validation. A proposed path describes work still to create. An absence of current evidence leaves the work pending. Research, working source and limited tests count as partial progress. The acceptance checklist is a generated view. The plan’s `check_observations` binds individual findings to stable check IDs, including each release step and the separate installer rehearsal. A missing observation means the check is pending. Three bounded checks have supporting proof for the current snapshot, covering dependency-aware planning, evidence separation and the exact publisher feed. All parent requirements still have open work.

Run `cargo test -p mw --test spec_coverage` to check the normalized master digest, individual check hashes, checklist text, source paths, dependency order and offline directory projections. The immutable r008 intake and evidence ledger remains separate because its validator rejects later IDs. Synchronize the matching R-0001–R-0132 subset at checkpoints. Keep access details, private observations and per-run data local. Reopen outcomes when inputs, build, backend or claimed behavior change.

| Delivery | What to prove |
|---|---|
| Release 1 · phases 1–5 | [R-0167](MASTER-SPEC.md#r-0167--release-one-qualification-on-the-delivered-build) requires real discovery, acquisition, attribution, local and agent lookup, external reuse, account and workspace restoration, portability, clean shutdown and installation. The public adapter path can be used independently of browser readiness. |
| Release 2 · phases 6–7 | Compare conversions, optimization, fidelity, multi-format derivatives, creative integrations and richer search against reference outputs. Preserve every master and its rights history. |
| Release 3 · phases 8–12 | Complete all outstanding editor, runtime, game, application, automation, migration, shared technology and shipping gates. Earlier independent prototypes may proceed concurrently. |

The Windows preview rendered Example Domain in a separate Noxviola host. The Poly Haven interactive site failed in that host, while its public adapter worked. Independent CLI processes recognized the same existing GitHub account. See the [dependency review](../docs/third-party.md) for the different desktop, preview host and web license scopes. The next qualification work is to demonstrate browser isolation, supported site compatibility, voluntary account setup, workspace restoration and the complete library journey on one identified delivery build. Keep public discovery, import, recovery, creative handoff and editor testing independent of any pending login. Do not record a fictitious successful sign-in on a public source that requires none.

## Recovery record · 12 December 2026

The canonical starting point was [0d8e5bb](https://github.com/Herbertofury/Mod-Workshop/commit/0d8e5bb7ba56c309c31542cfd3e3393798575e06). The Windows checkout supplied the CLI, profiles, immutable vault, artifact inspection, historical knowledge, finite TestGrid, pinned browser candidate, source oracles and prior wiki and prototype views. Its workspace tests passed before this increment. The private archive checksum was `1544a2edeed5f562b1c44391773c57c7939c5a9a5453039a713cc8451eb71cad`. All 67 manifest entries verified and 68 intake findings including the manifest were recorded. The supplied intake and plan audits passed. Completion remains open.

| Previous source | What survived and where it leads |
|---|---|
| Original authored specification, coverage map and runtime supplement | R-0001–R-0082 preserve Bethesda, creation workflows, real game integration, universal studio and Sims requirements. See [migration evidence](MIGRATION-BASELINE.md). |
| [Initial Rust project](https://github.com/Herbertofury/Mod-Workshop/commit/b23bcb9) through [browser ownership](https://github.com/Herbertofury/Mod-Workshop/commit/f659048) | R-0083–R-0094 retain the immutable vault, app and game studio, publication and [shared Noxviola decisions](NOXVIOLA-CONSOLIDATION.md). |
| [Asset Discovery](https://github.com/Herbertofury/Mod-Workshop/commit/8a68a89) and [Project Compass](https://github.com/Herbertofury/Mod-Workshop/commit/95ce91d) | R-0095–R-0114 cover marketplace rights, explicit purchases, operations, application authoring and competitive evidence. [Tool Lab](../docs/wiki/Tool-Lab.md) and [Asset Discovery](../docs/wiki/Asset-Discovery.md) remain the two directory views. |
| [Block games](https://github.com/Herbertofury/Mod-Workshop/commit/cb6bee8), [Vault consolidation](https://github.com/Herbertofury/Mod-Workshop/commit/f583be2) and [project migration](https://github.com/Herbertofury/Mod-Workshop/commit/eef1fed) | R-0115–R-0132 preserve [Enderloom responsibilities](BLOCK-GAME-RESEARCH.md), [source history](mmv-retirement-inventory.json) and [retirement evidence](MMV-CONSOLIDATION.md). No legacy project is retired by this checkpoint. |
| [Web game expansion](https://github.com/Herbertofury/Mod-Workshop/commit/65f6e53) and [Sculta PR #1](https://github.com/Herbertofury/Mod-Workshop/pull/1) | R-0133–R-0144 retain PixiJS 3D, one authoritative simulation, embedded editing, local saves, full-quality exports and measured optimization. TOOL-543 records the independent procedural GLB experiment. |
| December development direction and earlier work recovered from the issues below | R-0145–R-0167 add native GPUI delivery, an independent library, browser and agent workflows, external controls, user-selected libraries, authoring interoperability and the full release journey. |

The archived master contains 132 requirements and 313 checks. Its text is an exact prefix of the normalized r009 master. Revision 9 added 12 requirements and 36 checks. The old checklist still ended at R-0132. The current projection now includes the omitted web work and all 23 additional requirements with 68 new checks. All 349 previous check IDs and texts remain unchanged.

### What the earlier demonstrations establish

The intake covered five interactive concepts, ten UI contracts, four QA scripts, 21 public concept screenshots, historical build and regression logs, source maps, the Academy, provider and tool data, and the private source material actually available. Offline replay demonstrated the original recipe planner, version comparisons, gallery filters, simulated approval, docking and undo, Sims and Bethesda contexts and tool search. The earliest workflow page displayed 142 tools and 24 guides. Later archive data contained 426 tools and 36 guides. The later Tool Lab page omitted TOOL-543. Its projection now reflects the current registry. These historical demonstrations used synthetic interactions. The [current qualification record](../docs/qualification.md) concerns actual builds.

The retained Alpha 11 evidence records 72 Node and 19 Python tests, 40 rejected corruption cases and stress workloads. Treat these as inputs to native parity work. The original package contained only one accessible private source image. Unresolved labels stay outside public files. The supplied handoffs and repository discussions establish recoverable decisions. Earlier conversations outside the available material remain unverified.

### GitHub record and branch dispositions

The [Mod Workshop issue set](https://github.com/Herbertofury/Mod-Workshop/issues) contained two open issues, no closed issues and one merged pull request on review. The [format lab](https://github.com/Herbertofury/Mod-Workshop/issues/2) and [Tool Lab research](https://github.com/Herbertofury/Mod-Workshop/issues/3) remain open under R-0045, R-0109 and R-0166. Keep author-supplied schemas, preserved originals, scoped research and independently readable outputs separate from application claims. The Sculta branch at `77e80da` was already merged. The `sources/00gamedevs-vfx` branch pointed at main with no additional source. The [00GameDevs catalog](https://00gamedevs.com/en/) is a distinct research lead.

The separate [TestGrid readiness branch](https://github.com/Herbertofury/Mod-Workshop/commit/eb2db689b0c79bf306b586abddfaeb50e9b01065) supplied a reusable finite readiness implementation and four [historical v1 manifests](../crates/workshop-core/tests/fixtures/testgrid/README.md). The local runner can now observe an approved generic process while it is running, then apply the post-exit checks. Windows validation exercised split writes, timeouts, optional failures and the original Windows fixture. Java and Bedrock manifests remain inspection-only. Real server behavior, Linux requalification, process-tree control and the remaining R-0129 checks are open.

The [local pack workflow](../docs/pack-authoring.md) connects the historical Java and Bedrock inventory and profile work to native project revisions, deterministic recipe outputs and read-only archive review. Windows tests verified the original authored files. Installed client and server behavior and Enderloom handoff remain open.

The [public wiki](https://github.com/Herbertofury/Mod-Workshop/wiki) at `6777c06601d67c33cfa0ba070ef5ae2dacbbcc6e` matched all 14 baseline pages plus the sidebar at `0d8e5bb` after newline and edge-whitespace normalization. This verifies historical publication. The current checked-in wiki updates require a fresh authorized publication and independent comparison.

### INTA evidence beyond the project name

Reviewed the repository inventory of 190 branches and 151 issue and pull request records, including 28 open issues, 23 open pull requests, 100 closed pull requests and 13 issue comments. The main branch at [800f68f](https://github.com/Herbertofury/INTA/tree/800f68fafc995e0c65c93afc06b6460f1ca20b9b) differs from the game development client. The inspected draft [PR #131](https://github.com/Herbertofury/INTA/pull/131) and matching local source used [62c134b](https://github.com/Herbertofury/INTA/tree/62c134b27978b5e5de7b68730d917314699ab381). Preserve subsequent INTA work and distinguish this snapshot from a deployed version. The public [INTA wiki](https://github.com/Herbertofury/INTA/wiki) supplied broader product context.

| Evidence | Requirement or reuse decision |
|---|---|
| [Customer release #111](https://github.com/Herbertofury/INTA/pull/111), [service goals #121](https://github.com/Herbertofury/INTA/issues/121), [Free Roam #130](https://github.com/Herbertofury/INTA/issues/130) and [its editor handoff](https://github.com/Herbertofury/INTA/issues/130#issuecomment-7419152871) | Preserve existing customer navigation, project boundaries, runtime loading, input and launch fallbacks. R-0133 and R-0162 use the original client as the baseline. |
| [Vehicle milestone F01–F02](https://github.com/Herbertofury/INTA/issues/132), [Free Roam documentation](https://github.com/Herbertofury/INTA/blob/62c134b27978b5e5de7b68730d917314699ab381/docs/free-roam-herbie.md) and [build pipeline](https://github.com/Herbertofury/INTA/blob/62c134b27978b5e5de7b68730d917314699ab381/scripts/build-free-roam.mjs) | Retain [Folio 2025 at 70764a9](https://github.com/brunosimon/folio-2025/tree/70764a94756cc4de564e493c8ba46c4b5fe03ed1), existing Three.js and Rapier behavior, persistent configurations, perspectives, interactive parts and audio. Compare the PixiJS 3D path before any replacement. |
| [Pinball milestone M07](https://github.com/Herbertofury/INTA/issues/133), [design source](https://github.com/Herbertofury/INTA/blob/62c134b27978b5e5de7b68730d917314699ab381/docs/packet-pinball-siege.md) and [physics](https://github.com/Herbertofury/INTA/blob/62c134b27978b5e5de7b68730d917314699ab381/customer/pinball-physics.mjs) | R-0163 retains functional prefabs, table and campaign editing, game events, local play and permitted sharing. M08–M09 and C01 remain linked to performance, accessibility, source rights and independent proof. |
| [Museum #113](https://github.com/Herbertofury/INTA/issues/113), [Time Capsule #125](https://github.com/Herbertofury/INTA/issues/125) and [nostalgia experiences #127](https://github.com/Herbertofury/INTA/issues/127) | Reuse project-specific interaction, saved-state, provenance and accessibility lessons. These consumer projects retain their own delivery scope. |

Neither repository returned milestones in the review. Discussions were disabled. Public project tabs showed no visible boards. Project API access lacked the required project read scope, so private or inaccessible boards remain unknown. No issue, branch, release, deployment or private board was changed during this review.

## Implementation checkpoints

Use the release evidence and plan together. Search and exports are bounded by the rights of the selected items. Source discovery, installed behavior, authorization, performance comparisons and final runtime approval are independent observations.

- `cargo test -p mw` covers catalog filtering, provider identities, tool lookup and scene CLI checks. The projection tests independently check every tracked requirement and directory view.
- `cargo test -p workshop-core testgrid` exercises the finite process contract. The three helper tests marked ignored run inside controlled child processes launched by the parent tests.
- `mw catalog status` reports the compiled provider list and upstream release digest. `mw tools status` reports source coverage and outstanding comparisons. Use `mw tools compare TOOL-545 TOOL-547 TOOL-548` to inspect [Windows component evidence](../docs/native-comparison.md). The timed work excludes full UI rendering and cannot establish application superiority.
- For current client, provider and game test details, use [qualification evidence](../docs/qualification.md) and the exact release build identity. The full acceptance and migration gates remain open.

## Earlier operating map and evidence policy

| Workspace | Owns | Existing authority / start here |
|---|---|---|
| Project Compass | Current scope, next ready work, blockers, acceptance evidence, source/build IDs | `MASTER-SPEC.md`, `EXECUTION-INDEX.json`, the initialized working ledger |
| Tool Lab | One canonical research directory, version and compatibility observations, competitor comparisons, disposition and proof | `tool-registry.json`, `COMPETITIVE-RESEARCH.md` |
| Bethesda | Record/plugin/archive editors, CK parity, runtime and release workflows | R-0001–R-0052, R-0055 onward; existing Bethesda references |
| Sims 4 | DBPF, CAS, tuning, script, lot and live-game workflows | `sims4-workspace-brief.md`; recovered Sims4Foundry oracle and its recorded tests |
| Asset Discovery | Online asset-source catalog, entitlement, acquisition, browsing | `asset-source-registry.json`; R-0095–R-0107 |
| Asset Library | Immutable full-quality masters and verified derived formats | R-0083–R-0089 and source-specific obligations |
| Live Studio | Real game sessions, docking, native editing, tests and acceleration | R-0055–R-0082; existing runtime reference |
| Game/App Studio | Original games and app design/build/export | R-0083–R-0089, R-0104, and shared studio requirements |
| Academy | Versioned, tested recipes; tutorials linked to tool and requirement IDs | `tutorials.json`, prior research, workflow receipts |
| Release Doctor | Inspect, build, package, validate, stage, test, export and publish with proof | R-0109–R-0114; exact release checks and real installed runtime |

The directory boundaries describe ownership, not separate applications or new repositories. The original revision 5 baseline was an early Rust workspace with an immutable vault, CLI, game profiles, an opt-in Noxviola host dependency and an offline asset-source catalog. Do not imply the full desktop studio already exists.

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

## Historical revision 5 checkpoint

Mod Workshop r005 source commit `8a68a89e88131b84c9af1e3ffc6e953f16f40698`; [Windows/Ubuntu Rust CI](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46550602884) completed successfully; [Wiki sync](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46550602952) passed. The new r006 research adds 41 rows to the earlier 142 and refreshes six existing observations. No competitor binaries, CK, game installation or live adapter executed in this research pass. Continue from the exact next ready implementation requirement, not from a new discovery project.

## Revision 7 workspace routing

| Workspace view | Owner / direct authority |
|---|---|
| Minecraft Workshop | R-0115, R-0117–R-0124; Enderloom owns instance/launch/Dev Kit services; Workshop owns creator authoring/asset UX. |
| Hytale Workshop | R-0116, R-0118–R-0124; versioned Hytale-specific assets, plugins and world/runtime adapters. |
| Block-game collections | R-0119–R-0122; existing Asset Discovery, immutable vault, source registry and Enderloom provider crosswalk. No duplicate catalog. |
| External creation tools | R-0118; existing dockable studio and shared asset transaction contract. |

[Block-game research and reuse map](BLOCK-GAME-RESEARCH.md). The r006 canonical source commit `95ce91d5a90838a870f8822b988a743aadf4d4b2` passed [Rust CI](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46552299010) and [Wiki sync](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46552298990). At r007 the next steps were to register the three profiles, qualify source facets, then real Enderloom service integration and actual Blockbench/Blender transaction/native game proof. No separate launcher or new repo; no background monitoring. Source-confirmed records are not executed tools.

## Revision 8 consolidation

[Vault consolidation and retirement evidence](MMV-CONSOLIDATION.md): R-0125–R-0132. Artifact identity belongs to the existing vault; recommendation data to Asset Discovery, historical diagnostics to Release Doctor/Tool Lab, finite and live proof to the shared TestGrid service. Enderloom owns Minecraft Dev Kit/launcher. Keep project source at canonical project owners, not a second Vault app. Retirement is blocked until all useful source, 191 branches, 23 open PRs, release history, data and native behavior are reconciled.

## Revision 9 — Web Game Studio and Performance Lab (2026-12-04)

[Game Development roadmap and source links](../docs/wiki/Game-Development.md) · R-0133–R-0144. Game Studio owns the reusable embedded editor and target web runtime; native Rust and immutable Asset Library remain canonical. P0: baseline INTA Free Roam, immediately prototype PixiJS 3D, prove shared 2D/3D scene state and one real creative edit/play/export, then broaden features. Tool Lab owns web research; Release Doctor/TestGrid owns measured quality/size/performance evidence; Asset Discovery reuses Athena/Noxviola, and validated findings may flow to Engineering Atlas under authorized scope. Each active build/PR/release runs defined evidence checks; daily/weekly development research is a requirement, not a deployed background crawler. No other scope retired.
