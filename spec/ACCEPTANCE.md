# Acceptance checklist

Generated from MASTER-SPEC.md. This is not a test result.

## R-0001 1. Mission
- [ ] Prove one complete authoring flow from empty workspace through validated mod release, rather than a launcher.

## R-0002 2. Mandatory execution contract
- [ ] All accepted requirement IDs, source paths and tests appear in a dependency-aware plan; no phase ends at scaffolding.
- [ ] Keep implementation and runtime evidence separate from plans and source-page claims.

## R-0003 3. Supported games
- [ ] Each listed game/runtime has its own versioned profile and a per-capability supported/blocked matrix; no support claims from filename alone.

## R-0004 4. Engineering pillars
- [ ] Audit production dependencies and process invocations; native-only mode refuses external backends instead of silently falling back.
- [ ] Benchmark identical work and verify output quality, completeness and preservation.

## R-0005 5. Unified CLI and agent SDK
- [ ] Exercise every promised command via stable JSON and human-readable output; test cancellation, errors and transactional rollback.
- [ ] GUI and optional MCP call the same typed service operations and return equivalent outputs.

## R-0006 6. Core plugin development engine — xEdit parity
- [ ] Differentially verify each supported record family against xEdit/CK and lossless read/write fixtures; unsupported content preserved or mutation blocked.
- [ ] Prove intentional-only semantic differences, stable identities and correct master remapping on real fixtures.

## R-0007 7. Creation Kit integration and eventual parity
- [ ] Run controlled CK sessions for each applicable game, test unknown dialog handling and concurrent editor ownership; verify save diffs.
- [ ] Demonstrate native editor parity by workflow, not screenshot or executable launch.

## R-0008 8. Modding tool research and integration registry
- [ ] Reconcile every named and newly found tool with release, license, compatibility, automation, alternative and native migration disposition.

## R-0009 8.1 Native Rust foundations
- [ ] Compare native libraries on real inputs, audit transitive language/FFI and licensing, select by correctness and speed.

## R-0010 8.2 Plugin editing, automation and load orders
- [ ] Prove isolated plugin and load-order processing, conflict/patch interoperability and no unrelated file mutation.

## R-0011 8.3 Models, armor, meshes and collision
- [ ] Round-trip representative meshes, weights, partitions, collision and morphs; compare renderer and in-game behavior.

## R-0012 8.4 Textures, materials and asset optimization
- [ ] Prove texture/material interpretation and quality-preserving or explicitly approved lossy paths using decoded pixels and in-game rendering.

## R-0013 8.5 Archives and packaging
- [ ] Test every game archive version, compression variant and exact content hashes, including malicious paths and corrupt files.

## R-0014 8.6 Papyrus and scripting
- [ ] Compile real dialect-specific source fixtures, compare official compiler semantics and execute scripts in game.

## R-0015 8.7 Native script extender development
- [ ] Build, load and exercise a Rust extender sample on each declared runtime; refuse unknown ABIs.

## R-0016 8.8 Animations and behavior systems
- [ ] Verify behavior, graph, animation and conditions in game; isolate generated outputs by profile and patch order.

## R-0017 8.9 World building, landscape, lighting and LOD
- [ ] Test navmesh reachability, LOD alignment, terrain seam and precombine/previs integrity in relevant real games.

## R-0018 8.10 Localization, dialogue and audio
- [ ] Round-trip localization IDs and audio formats; prove subtitle, lip timing and language fallback in game.

## R-0019 8.11 Debugging, validation and maintenance
- [ ] Reproduce diagnostics using known bad fixtures; confirm precise source attribution and non-destructive corrections.

## R-0020 9. Universal Mod Creation Wizard
- [ ] Build each template with dependency and asset manifests, validation, isolated testing and release instructions; test failure/rollback.

## R-0021 10. Bethesda Workshop Academy
- [ ] Show searchable source-attributed workflows with prerequisites, dates and correct game versions; convert validated learning into recipes and tests.

## R-0022 10.1 Priority recent tutorials and channels
- [ ] Verify each individual tutorial date, direct URL, game/version and demonstrated workflow; link evidence and convert to testable recipes.

## R-0023 10.2 Established creators and additional research targets
- [ ] Audit all named channels and discover additional current specialist creators; keep older sources labeled if still useful.

## R-0024 10.3 Documentation libraries
- [ ] Resolve documentation and cite exact relevant sections in recipes; validate against current format/runtime behavior.

## R-0025 10.4 Continuous knowledge discovery
- [ ] Run a manual discovery cycle with source deduplication, freshness, rate limits, provenance and candidate disposition.

## R-0026 11. Best mod development practices
- [ ] Turn each practice into an automated rule, explicit review step or reproducible test, with safe corrective actions and evidence.

## R-0027 12. Integrated development environment
- [ ] Demonstrate all studio surfaces, task-local actions, search and CLI parity on the actual native build, not just mockup.

## R-0028 13. Integration with existing projects
- [ ] Verify optional integrations through real adapters with explicit version and ownership; core runs independently when unavailable.

## R-0029 14. Suggested repository architecture
- [ ] Validate actual dependency graph; retain one canonical domain layer, no empty shell crates or duplicate state.

## R-0030 15. Real-game testing and acceptance
- [ ] Execute every listed example on exact installed game runtime and archive evidence, including save/reload and relevant visual checks.

## R-0031 16. Performance and reliability
- [ ] Publish reproducible cold/warm benchmarks and correctness comparisons; reject reduced coverage/fidelity as a speedup.

## R-0032 17. Milestones
- [ ] Deliver each milestone as working functionality and keep all later work open until accepted.

## R-0033 M0 — Research and architecture
- [ ] Deliver and demonstrate all M0 — Research and architecture functionality and verify its applicable dependencies and real outputs; record source/build identity.

## R-0034 M1 — Functional unified workshop
- [ ] Deliver and demonstrate all M1 — Functional unified workshop functionality and verify its applicable dependencies and real outputs; record source/build identity.

## R-0035 M2 — Native data engine
- [ ] Deliver and demonstrate all M2 — Native data engine functionality and verify its applicable dependencies and real outputs; record source/build identity.

## R-0036 M3 — Mod creation automation
- [ ] Deliver and demonstrate all M3 — Mod creation automation functionality and verify its applicable dependencies and real outputs; record source/build identity.

## R-0037 M4 — Native asset development
- [ ] Deliver and demonstrate all M4 — Native asset development functionality and verify its applicable dependencies and real outputs; record source/build identity.

## R-0038 M5 — Visual development studio
- [ ] Deliver and demonstrate all M5 — Visual development studio functionality and verify its applicable dependencies and real outputs; record source/build identity.

## R-0039 M6 — Advanced parity
- [ ] Deliver and demonstrate all M6 — Advanced parity functionality and verify its applicable dependencies and real outputs; record source/build identity.

## R-0040 M7 — Full ecosystem maturity
- [ ] Deliver and demonstrate all M7 — Full ecosystem maturity functionality and verify its applicable dependencies and real outputs; record source/build identity.

## R-0041 18. Release and closeout requirements
- [ ] Reproduce release artifact from pinned input; capture hash, tests, license notices, known limitations and authorized publication.

## R-0042 19. Final vision
- [ ] Demonstrate end-to-end workflows for supported games with provenance, no false parity claims, and durable release artifacts.

## R-0043 Canonical Rust architecture and typed operation contract
- [ ] Every command returns a schema-validated result/error and exact backend; demonstrate equivalent CLI/GUI/SDK/MCP input-output.
- [ ] Run native-only with adapters absent and validate actionable unsupported states, offline use, cancellation and interruption recovery.
- [ ] Publish dependency language/FFI and license inventory, plus evidence-backed toolkit choice.

## R-0044 Transactional workspace, output isolation and tool adapter safety
- [ ] Kill an operation mid-write; restart, recover and prove original bytes unchanged.
- [ ] Demonstrate CK/xEdit lock and unknown dialog capture without unsafe clicks.
- [ ] Prove independent toggleable output mods and no writes into original game/mod files in MO2/Vortex/native profiles.
- [ ] Exercise malicious archive paths, stale input hashes, external process failure and cancellation.

## R-0045 Record schema, format intelligence and deterministic editing
- [ ] Property/fuzz/round-trip tests across record families; include unknown fields, malformed lengths, XXXX, compression, master reorder and localized flags.
- [ ] Differential compare real permitted fixtures to xEdit and official CK; validate opaque references before edits.
- [ ] Prove a Git merge/rebuild from two independent changes and an explicit conflict requiring review.

## R-0046 Game-specific capability and runtime test matrix
- [ ] Run minimal mod per primary game, record executable/CK/adapter hashes and actual game assertions.
- [ ] Verify each advertised capability on each claimed runtime; unknown or unavailable stays open with exact recovery action.
- [ ] Test version drift, mismatch, isolated test saves and failure recovery.

## R-0047 Runtime-native mod SDK and data-driven authoring alternatives
- [ ] Build and load one native Rust extension per advertised runtime/ABI; capture runtime assertions and failure paths.
- [ ] Generate and validate sample data-driven configs plus MCM/GUI workflow and compare actual game effect.
- [ ] Document framework dependency, license, compatibility and no forced loader migration.

## R-0048 Asset pipeline: author, preview, optimize, convert, validate
- [ ] Demonstrate a custom Skyrim prop with collision and armor/body morph; Fallout 4 physics/cloth and Starfield mesh/material examples, each in actual game.
- [ ] Compare native/adapted output to oracle on geometry, texture decoding, collision and visible fidelity.
- [ ] Show dry-run, selective apply, per-tool output, reversible source history and explicit lossy controls.

## R-0049 Research registry, Academy and research-to-code loop
- [ ] Audit every seed row including missing canonical links; prove search coverage by game/topic and explicit unresolved candidates.
- [ ] Demonstrate tool comparison, verified-source link, version-aware recipe, Academy search/filter and manual refresh.
- [ ] Convert at least the collision, quest and Starfield mechanics reference workflows into executable recipes with independent runtime checks.

## R-0050 Workflow graph, agent tool safety and release pipeline
- [ ] Execute and resume a multi-stage recipe after failure, detect stale inputs, show actual output provenance.
- [ ] Dry-run and compare release manifest; install packaged mod into an isolated profile and test its advertised behavior.
- [ ] Verify permission-boundary tests for MCP, command injection, private data redaction and no silent publishing.

## R-0051 Native workbench and illustrative interaction reference
- [ ] Exercise all visible prototype interaction groups, then implement and test equivalent native actions on real data.
- [ ] Record native screenshots/geometry at representative widths and DPI, keyboard/focus, complete information and direct-action cost; fix visual regressions.
- [ ] Every action reaches shared domain service with validation, persistence/refresh and meaningful errors; no placeholder controls.

## R-0052 First vertical slice and complete execution convergence
- [ ] Demonstrate first complete vertical slice with actual artifacts and independent validation.
- [ ] Complete every remaining requirement and parity row by evidence-backed convergence; blocked items remain open.
- [ ] Reopen stale evidence after source, runtime or backend changes; final build and delivery gates refer to same artifact identity.

## R-0053 Native UI quality, information density and ergonomic acceptance
- [ ] Inspect the actual pre-change UI at the intended theme, fonts, scaling, layout and available screen space. Identify the relevant native spacing, size hints, row heights, typography, alignment and interaction conventions. Establish visual/interaction baselines and document the requested feature boundaries before implementation. Preserve explicit design anchors and unaffected UI.
- [ ] Design the changed feature around task frequency and real content. Keep the title, primary state/verdict, critical facts and common actions immediately visible; align related information, use consistent typography and icon sizing, and eliminate redundant headers, labels, repeated buttons and decorative dividers. Use appropriate compact inline controls, progressive detail, rich hover/pin or focused dialogs as appropriate. Keep advanced or rarely used diagnostics available with clear disclosure, counts, keyboard access and direct evidence links; do not hide essential information or remove, truncate, sample, cap or reduce data to achieve compactness. Preserve complete functionality and user control.
- [ ] Size surfaces to their actual content and the native application's conventions. Inspect layout margins/spacing, size policies, stretch factors, minimum/maximum sizes, spacer items and wrapping for unexpected whitespace, inflated headers, excessive padding, clipping, overlapping, inaccessible controls or unnecessary scrolling. Do not hardcode arbitrary viewport heights, huge minimum sizes or fixed blank regions; avoid using expanding stretches to separate small amounts of content. Use adaptive wrapping, appropriate scroll containers for genuinely long content and sensible resizing. Prefer native logical units and theme-aware text/icon contrast. Do not sacrifice readable fonts, focus, accessibility or click targets to shrink a panel.
- [ ] Run the real changed application and exercise every requested UI surface with representative sparse, typical, dense, empty/loading/error and long-name/translated content states as applicable, at compact and normal widths and supported DPI/theme settings. Inspect screenshots and actual layout geometry (widget/content rectangles, size hints, whitespace/gaps, content-to-panel extent, scroll and interaction steps as appropriate). Compare equivalent information and workflows to the baseline and accepted references. For dense utilities, demonstrate materially less avoidable space and fewer unnecessary interactions; quantify representative layout dimensions/gaps or task steps with actual evidence. No universal pixel-perfect threshold: justify any retained space by a concrete functional or accessibility need. Full-data access must survive narrow layouts, scrolling and progressive disclosure.
- [ ] Perform an independent visual challenge pass after functional tests: examine screenshots as an end user, find and fix awkward spacing, poor hierarchy, inconsistency, excessive chrome, stale/misleading status presentation or flow disruption. Re-render and re-exercise the actual changed build after fixes; confirm unaffected surfaces, user settings, keyboard/hover/pin behavior, accessibility, complete evidence access and equivalent-work performance. Keep material visual decisions, before/after screenshots or recordings, measurements, build identity and observed results in the execution ledger. An HTML mockup, compilation, screenshot existence or bare assertion of UI polish is not sufficient to check this gate. Leave untested native cases open with the recovery action; do not claim visual completion.

## R-0054 Preserve useful actions and direct access during UI refinement
- [ ] Inventory the existing useful actions and entry points on each affected surface before changes (including per-record and global actions, menus, context actions, shortcuts, links, and hover/pinned interaction where present). Map each to its native implementation, expected behavior, visibility and interaction cost. Preserve the user's approved labels, icons and direct-access controls; do not remove, hide in a collapsed disclosure, or replace them with extra steps merely to make the interface smaller. Keep equivalent or better access to every existing action, and explicitly authorize any material behavior removal with the user before changing it.
- [ ] Improve density through alignment, sensible spacing, size policies, compact native controls and inline action placement. Keep frequent or explicitly requested actions visibly actionable at their natural scope; for example, a distinct Inspect evidence action per report is not duplicate chrome, and a panel Actions menu retains all of its real commands. A disclosure may organize secondary information but must not conceal an existing useful direct action or force additional clicks. Compactness targets yield to legibility, usable targets and full action availability; do not count space saved by dropping or burying an action as a quality improvement.
- [ ] In the delivered native build, compare the pre-change action inventory against the updated surface, exercise every retained/new action against the correct record or scope, verify all menu entries and enabled/disabled conditions, focus/keyboard/hover/pin, narrow widths and equivalent or improved access cost. Verify that original command behavior, data access, user settings and action discoverability are intact and record before/after screenshots, action mappings and runtime evidence. Fail the visual-quality and feature gates if any useful action is missing, inert, misleadingly repurposed, unnecessarily hidden or harder to reach. A smaller mockup alone cannot satisfy this check.

## R-0055 Universal Mod Workshop host and game profiles
- [ ] Switch Skyrim, Fallout 4, Starfield and The Sims 4 profiles in one native application; load correct project, commands, tools, resources and capabilities; preserve prior work and settings without mixing games or restarting a running game accidentally.
- [ ] Build, test and demonstrate a common CLI/SDK action through both Bethesda and Sims adapters; confirm `bw` compatibility and a universal command registry.
- [ ] Demonstrate future-profile extension against explicit schema contracts and a test adapter without modifying unrelated profile logic.
- [ ] Audit owned production components and classify each external tool/game-native bridge separately; no false pure-Rust or native-parity claims.

## R-0056 Studio-grade authoring workspace and UX
- [ ] Actual native screenshots and geometry at typical 1080p/1440p/4K and scaled multi-monitor conditions; compare layout density, task steps, readable controls, focus, high DPI and dark/light options.
- [ ] From a blank project execute an authoring, live-test, inspection, rollback and release workflow with native panels; all visible controls reach real services.
- [ ] Pass R-0051, R-0053 and R-0054 in the combined host; full content and direct action access remain available.

## R-0057 Universal dock manager and native detached windows
- [ ] Drag each representative panel to tab/split targets, undock to a second physical monitor, maximize, redock and restore; retain session and document state and prove with OS window identities.
- [ ] Restart studio and restore named layouts, handle monitor removal and DPI changes, keyboard navigation, modal dialogs, window close and reset without orphan windows.
- [ ] Test multiple panes, concurrent tools and repeated docking with responsive equivalent-work performance; no lost user actions or hidden content.

## R-0058 External tools: complete windowed applications and docked operation
- [ ] Verify full CK/CKPE, xEdit, Sims 4 Studio and Blender in normal mode; demonstrate representative dock/undock/split workflows with same process/document identity, actual keyboard/mouse/menu/modal behavior and clean restore.
- [ ] Test DPI mismatch, full-screen/borderless, tool crash, capture permission refusal, multiple windows and focus transitions; fall back safely with precise diagnostic, no lost file edits or fake docked status.
- [ ] Exercise per-tool native capability matrix and full parity evidence; every tool has verified standalone support and an explicit docked/in-progress status.

## R-0059 Actual full running game viewport and play/edit/test modes
- [ ] Launch an installed Skyrim SE and Sims 4 from supported launchers, establish actual PID/build and game-ready event; demonstrate ordinary gameplay, rendering, input/audio, focus and resizing in studio and standalone.
- [ ] Dock, undock, redock and split with a real tool during same PID/session; verify mouse coordinates, controller focus, alt-tab, fullscreen, DPI, save/load, and no game restart.
- [ ] Repeat per supported Bethesda game including Fallout 4 and Starfield; capture actual screenshots/video, engine events and current runtime logs, not synthetic prototype evidence.

## R-0060 Multi-view editing, scene selection and inspectable runtime state
- [ ] Select live object/Sim or Bethesda reference, inspect stable identity, change allowed property/transform, see real runtime response, undo, then intentionally commit to source and rebuild.
- [ ] Show game-aware validation for unsupported transforms and invalid drop targets; maintain camera/focus and detect stale selections after scene/zone change.
- [ ] Verify save/reload and release artifact match committed authoring intent rather than transient test state.

## R-0061 Owned-game installation discovery, dev sandbox and restore
- [ ] Start a fresh dev profile without changing original install files, main mods, saves, tray or cloud sync; demonstrate separate profile folders and restore hashes after close/crash.
- [ ] Detect missing owned game/pack, unauthorized path, locked files, concurrent edits and version changes; no fake launch, no writes beyond approved scope.
- [ ] Validate recovery, rollback and cleanup using injected failures and real test-game lifecycle; clean production launch still works independently.

## R-0062 Accelerated startup and continuous warm development session
- [ ] Establish repeatable cold/warm/scene/asset iteration benchmarks for same Skyrim/Fallout/Starfield/Sims workloads; retain complete evidence and median/p95/variance, memory/VRAM, I/O, CPU/GPU and frame-time metrics.
- [ ] Demonstrate at least one material measured improvement to startup or reload causal path without equivalent-work regression, content loss or shifted cost; keep verified baselines as floors and continue optimizing all targeted stages.
- [ ] Cache invalidation after game/pack/mod/schema change and corruption, interruption and profile switching are correct; compare asset counts, game state and runtime logs against normal launch.

## R-0063 Runtime bridge, typed transport and capability discovery
- [ ] Handshake with real game, receive live state/events, run typed read/modify/verify/undo commands, reconnect and recover without stale commands or cross-profile contamination.
- [ ] Wrong token/version/game/PID, malformed payload, traversal, delayed response, duplicate command and game exit are rejected or safely reconciled; no exposed debug interface outside dev session.
- [ ] Prove engine-safe point for each supported mutation class, maintain per-runtime capability table and versioned protocol/fixtures.

## R-0064 Live drag-and-drop asset authoring pipeline
- [ ] Drag a project asset into a live game, see the actual game-rendered asset and real runtime receipt in the same PID; edit asset, re-drop, confirm new generation/render and undo, no full relaunch.
- [ ] Test new asset versus existing replacement, multi-asset batch, duplicate hash/ID, invalid type, unowned pack, wrong target and missing dependency; no partial bad writes, misleading success or corrupted save.
- [ ] Repeat representative workflows for Skyrim, Fallout 4, Starfield and Sims CAS/build-buy, with CLI equivalence and independent clean export proof.

## R-0065 Reload capability lattice, safe resource registration and fallbacks
- [ ] Prove same-PID material/texture replacement, then new mesh/object asset registration, then safe logic/record update for each applicable primary game; identify exact resource generation and render/state proof.
- [ ] Test occupied/in-use assets, duplicate IDs, dependent resources, scene transitions, rollback, mid-transaction exit and invalidation; no stale refs, memory leak, repeated injectors, missing resources or save corruption.
- [ ] Demonstrate all fallback classes with visible precise reason and no-restart policy, preserving state; keep unresolved live capability requirements open.

## R-0066 Editor-to-game synchronization, timeline, transactions and undo
- [ ] Change source in external editor, observe one incremental build and actual live applied generation, rapidly edit and verify latest generation wins; compare hash and runtime state.
- [ ] Undo/redo staged and runtime changes, conflict two writers, crash/reopen with incomplete journal; no data loss or phantom success.
- [ ] Toggle auto-apply per profile and asset class, manually apply with CLI, ensure source/release never accidentally includes ephemeral test edits.

## R-0067 Finished mods must never require Mod Workshop
- [ ] Build each sample mod, remove studio and all dev bridges/helpers from a separate clean profile, install only standard artifact and explicitly declared normal dependencies, start ordinary game launcher and exercise intended features/save reload.
- [ ] Automated artifact scan plus real game proof detects injected dev dependency, stale path, bridge imports and test files; reject release until absent. Verify package hashes and release reproducibility.
- [ ] Repeat clean acceptance for Bethesda primary games and Sims CAS, object, tuning and script mod; user must not need Mod Workshop to play.

## R-0068 Bethesda live runtime engine and xEdit integration
- [ ] Skyrim live object/material change, scene/console events and repeatable scenario in same actual game session; compare independent DevBench/oracle and native path.
- [ ] Fallout 4 and Starfield equivalent safe operations, documented game-specific differences and real compatibility testing; verify collision/previs/LOD or material implications where relevant.
- [ ] Test new versus existing form IDs, temporary-to-persistent conversion, missing masters, quest/script/scene changes, clean export and native game launch without dev bridge.

## R-0069 Complete native Creation Kit and CKPE parity without launching CK
- [ ] Generate exhaustive versioned CK/CKPE capability inventory, disposition and tests; prove each native row with CK not running/installed where appropriate, compare equivalent outputs and in-game behavior.
- [ ] Build a real cell/quest/NPC plus navmesh/facegen/asset workflow in native editor; validate records independently, load game and exercise behavior; no fake CK controls.
- [ ] Launch full compatible CK and CKPE normally/docked, import/export changes and reconcile source and live state; compare operation coverage and quality before claiming full parity.

## R-0070 Bethesda runtime-focused vertical slices and fallback design
- [ ] Each primary Bethesda slice has actual artifacts, game PID/build, real scene/asset proof, source/checkpoint and clean release evidence; no prototype substitution.
- [ ] Track remaining game-specific actions through capability matrix and finish all original and new parity goals; document exact blockers and next executable recovery steps.

## R-0071 Sims 4 Workshop: project model, packs and native DBPF engine
- [ ] Round-trip synthetic plus authorized real package fixtures, including compressed/unknown resources, duplicates, malformed indexes, large packages, exact TGI and data preservation; compare independent S4S/S4TK/s4pe or current alternatives.
- [ ] Generate valid standalone `.package`, open independently, launch actual Sims 4 clean profile and verify resource resolution; reject unowned pack and conflicting IDs.
- [ ] Demonstrate complete query/merge/unmerge/batch fix pipeline, provenance and recovery across patch versions, performance and no content loss.

## R-0072 Sims 4 CAS and character creation studio
- [ ] Author clothing or accessory from a permitted original mesh, generate correct LODs, weights, textures, swatches and CAS metadata; check with independent editor and actual CAS on varied body/age/frame contexts.
- [ ] Drag newly built CC into running CAS/test Sim; prove actual resource/catalog refresh or accurately report unresolved native registration; verify repeated edits, undo, saved/reopened household and clean release.
- [ ] Test occult/age/frame compatibility, missing textures, clipping, morph/weight regression and pack dependencies; run automated batch fix only with previewable diff and rollback.

## R-0073 Sims 4 Build/Buy, lot, objects, worlds and placement
- [ ] Create a functional custom chair/lamp or object with valid mesh, textures, footprint, routing, slots and interactions, independently inspect package, place and use in actual game.
- [ ] Prove same-process new object registration/catalog refresh or keep unresolved target open; exercise direct drop, transform, undo, lot reload, state persistence and clean ordinary launch.
- [ ] Build lot/room/tray export with accurate content dependencies, no hidden dev-only data, missing/locked pack errors, save isolation and rollback.

## R-0074 Sims 4 visual gameplay authoring and tuning engine
- [ ] Author a trait/buff and social interaction/career or event with typed schema/graph, validate XML/SimData/STBL/ref keys independently and exercise actual gameplay.
- [ ] Patch update diff identifies changed tuning schemas/resource keys and migrations with reversible changes; verify conflicts, missing packs and localization errors with test fixtures.
- [ ] Demonstrate safe selective tuning refresh in running game and undo; distinguish tuning manager reload from XML file replacement; clean release test with only ordinary dependencies.

## R-0075 Sims 4 script SDK, animations, audio and advanced creation
- [ ] Build and package a scripted gameplay mod with exact Python compatibility, independent inspection and in-game event/action behavior; no Workshop runtime dependency.
- [ ] Demonstrate repeated same-session selective reload with old callbacks/hooks cleaned up, verify errors and rollback, no duplicated handlers or state leakage; unsupported active stack/class changes accurately classified.
- [ ] Author and validate animation/pose or rig/audio/localization workflow in actual game; compare independent tools and complete parity matrix for supported resource types.

## R-0076 Sims 4 live resource bridge and hot reload technology
- [ ] Prove live Python module reload and selected tuning change in real Sims session, including zone lifecycle, handler cleanup and repeated refresh.
- [ ] Prove brand-new CC CASP and required mesh/texture resources added during same running process, actual catalog/Sim equip and new visual; then modify and rollback without full restart; test multiple types and revisions.
- [ ] Prove new Build/Buy object package and resource registration same PID, place/interact, swap mesh/material and rollback; track exact process/build, TGI/resource generation, game response and screenshots.
- [ ] Test invalid resource/dependency, cache generation, patch change, stale instance, active Sim/lot, save/load, repeated apply/undo, crash and cleanup. Do not check off unsupported classes; fallback is not final live parity.

## R-0077 Sims 4 test lab, safe saves and cross-patch QA
- [ ] Run real CAS/object/tuning/script test scenarios, collect game events/logs/screenshots, validate actual state and restore original test snapshots; repeat in clean exported mod profile.
- [ ] Inject malformed tuning, missing texture, duplicate ID, broken script, route and save-state faults; surface precise diagnostics, remediation, rollback and regression cases.
- [ ] Verify current installed game build, representative prior fixtures, patch migration, owned-pack combinations, repeated game sessions and no bridge in ordinary play.

## R-0078 Sims 4 resource and dependency health, project maintenance and publishing
- [ ] Create conflict/pack/manifest diagnostics from actual resources, apply previewable reversible fix and validate independent package plus game test; no destructive blind cleanup.
- [ ] Publish-ready clean local ZIP with correct `.package`/`.ts4script` or tray content and manifest, verify no development dependencies or unowned content; standard install instructions and clean launch.
- [ ] Demonstrate normal/docked external Sims tools, native alternatives and release status/versioning, original files preserved.

## R-0079 Sims 4 complete tool parity and education
- [ ] Reconcile source and tool inventory with verified links/releases, explicit unresolved leads, every operation and parity row; compare candidates and native migration proof.
- [ ] Build searchable full Academy and turn at least three representative recent tutorials into tested native recipes (CAS, object, gameplay), retain direct source and actual applicable runtime evidence.
- [ ] Continue until all Sims capability groups have real implementation and independent validation; source gaps stay open with exact recovery action.

## R-0080 Unified CLI, API, agent automation and workshop-wide recipes
- [ ] Execute shared and game-specific workflows entirely via CLI/SDK and through native GUI; compare exact plans, resulting files, game receipts and undo semantics.
- [ ] Test incompatible game/backend, invalid input, failed launch, reconnect, cancellation, partial success and restart policy; agent reports truthful structured status with source/artifact identity.
- [ ] Create and run native Bethesda and Sims tutorial-derived recipes including clean release and repeatable tests; no fake automation or UI-only feature.

## R-0081 Shared implementation milestones and dependency-aware concurrency
- [ ] Dependency-aware plan maps all 82 R-IDs and all checklist/prose acceptance to actual paths, proof, milestones and versioned status; migrate prior verified ledger by unchanged IDs and evidence validity.
- [ ] Deliver playable native runtime slices and clean mod artifacts for both game families early; continue all scope, preserve existing Bethesda work and independent progress across blockers.
- [ ] Verify no native performance regression, no lost old functionality/research, no unresolved required parity/checklist item silently removed, and all artifact provenance/checkpoints valid.

## R-0082 Full universal studio convergence, runtime proof and delivery
- [ ] Reconcile all previous and new requirements and every acceptance check; actual game builds, window/process identity, before/after capture, engine logs, release hashes and benchmarks linked to final artifact.
- [ ] Clean ordinary-game acceptance across representative mods for every primary profile demonstrates end users never require Mod Workshop or dev tools.
- [ ] Pass actual full native runtime, parity, preservation, equivalent-work performance, failure/recovery, artifact integrity and delivery gates; unmet cases remain open, no substitution with HTML mockup or source research.

## R-0083 Canonical Mod Workshop repository and zero-loss consolidation
- [ ] Pin both source lineages and recover the complete Sims4Foundry bundle by SHA-256, exact commit and tracked-file count; retain actual source/tests with provenance and execute original baseline tests.
- [ ] Reconcile every useful legacy capability and regression fixture against native Rust owners and evidence; keep no duplicate active product or separate game-specific copy of shared services.
- [ ] Verify the actual canonical repo commit and complete checkpoint backup; prove equivalent functionality before retirement. Preserve older sources; do not promote source recovery as migrated parity.

## R-0084 Universal non-destructive asset vault (first-class product)
- [ ] Import an actual original, deduplicate its bytes but preserve distinct source/rights records, create different game-specific derivative records, verify lineage and restore byte-identical original. Test concurrent import, cancellation, crash recovery, corrupt bytes, malicious paths, and duplicate IDs.
- [ ] Regenerate derivatives from the immutable master with deterministic pinned recipes; show source, intermediate and final hashes, actual format validation, compatible target versions and quality measurements.
- [ ] Verify changes to one target or working version cannot alter any original or other target; backup/restore, relocation, history and reference-aware cleanup preserve every retained master and derivative.

## R-0085 Quality-aware cross-game asset build pipeline
- [ ] Convert one permitted synthetic/owned master to validated Skyrim/Sims4/standalone derivatives; compare full-quality original, target constraints, quality and output; preserve exact original digest and show reversible rebuild.
- [ ] Prove asset class-specific fidelity and runtime compatibility using independent format oracles and actual games; no cumulative degradation or silent metadata loss, no automatic downscaling of master.
- [ ] Verify incremental rebuild, content hash invalidation, cancellation, parallel distinct targets and output conflict isolation; use equivalent workload benchmarks.

## R-0086 Gorgeous universal Asset Library and scene integration
- [ ] Native runtime: browse/search entire representative large vault, switch profiles, compare real asset variants/quality deltas, play preview, drag into a real game or native scene, restore original and inspect lineage; verify no unrelated asset or source changed.
- [ ] Real UI screenshot/keyboard/focus/multi-monitor/geometry and performance review with complete data, useful actions and responsive direct navigation. Prove preview is never used as source for export.

## R-0087 Original game development workspace
- [ ] Create a complete small playable original game from a fresh template with asset library content, edit scene/prefab, build, live play, save/load, package and launch outside Workshop on a clean machine with no Workshop dependency.
- [ ] Prove shared asset/scene/workflow components are reused by mod and standalone lanes, with target adapters not duplicate engines; test target conversion, licensing boundaries, reproducible exports and native runtime performance.
- [ ] Maintain full original game development scope as tested feature groups, not an unchecked demo or fake claim of Unreal parity.

## R-0088 Gorgeous live wiki and durable knowledge base
- [ ] Publish and verify live Wiki with accessible sidebar, home, linked topic pages, coherent branding, actual evidence and no missing or misleading links; preserve pre-existing wiki content and history.
- [ ] Source docs and live wiki reconcile against actual canonical commit; validate navigation, accurate current feature status, migration and asset workflows, and future updates without duplicate manuals.

## R-0089 Unified implementation progression and evidence after consolidation
- [ ] Map all 89 revision-3 requirements and all subsequent indexed requirements to native implementation and evidence, preserve earlier scope, test relevant legacy baseline and independently verify the native implementation.
- [ ] Run real native/game/standalone, performance, fidelity, rollback, release and documentation gates; publish the complete source and recoverable checkpoint, and verify no required functionality or original asset quality was lost.

## R-0090 Canonical Noxviola browser technology across the portfolio
- [ ] Resolve exact Noxviola source revision and license, use the canonical shared engine/SDK and one implementation of browser primitives; prove no competing permanent Workshop browser codebase.
- [ ] Demonstrate preserved last-good compatibility and full functionality, safe tested version upgrade and rollback, independent Workshop startup without a remote central service, and release assets without an unintended browser dependency.

## R-0091 Bidirectional browser contribution and consumer customization
- [ ] Inventory browser paths, revisions, licenses, capabilities and performance across Workshop, MO2 variants, Enderloom, ModHunter, GameSync Next, Athena, Project Constellation and other applicable current/future hosts, with actual local source reconciliation where needed.
- [ ] Submit reusable browser changes, tests and sanitized learnings upstream, record dispositions, then prove a Noxviola update in at least two consumer applications; confirm host-specific features and profiles survive and independent engine duplication is not introduced.

## R-0092 Dockable native Noxviola browser inside Workshop
- [ ] Demonstrate actual installed native browser in a Workshop build: browse, split, dock, undock and reattach alongside game/editor, resize, multi-monitor, keyboard/IME/focus, restore layout and real page content/interaction; demonstrate identical engine identity and no redundant renderer code.
- [ ] Exercise real permitted source/tutorial/asset workflows and verified downloads into the immutable asset vault with original fidelity, provenance, cancellation, rollback, correct destination, and no automatic unauthorized installation.
- [ ] Verify normal clean exported mods and standalone original-game releases remain independent of the Workshop browser/runtime.

## R-0093 Browser identity, portable state and security
- [ ] Run genuine two-consumer/two-identity real-browser tests covering storage, locks, lifecycle, legitimate authentication and reset, unsafe input/paths, crash recovery and portable relocation; show no unauthorized cross-profile leakage.
- [ ] Test exact origin/request/download authority, scope/permissions, safe redirect handling and clean user-session preservation against the existing MO2R and Athena regression corpus; publish only sanitized evidence.

## R-0094 Evidence-backed native browser promotion and cross-repo rollout
- [ ] Pass targeted core/CLI tests, build actual Noxviola native executable, verify installed binary/provenance, exercise real standalone and Workshop native browser and then the actual MO2 host. Prove behavior, complete equivalent workload and measurable target improvement before promoting a replacement.
- [ ] Record exact commit/build/CI/run identities, upstream contributions, consumer versions and current evidence; preserve all 89 prior requirement blocks and every new requirement and acceptance gate through full IIS convergence.

## R-0095 Flagship universal Asset Discovery workspace
- [ ] Exercise native full-grid/list discovery, search, provider filters, price, license, format and target facets, keyboard, saved collections, selection, comparison, source browse, split/undock/re-attach, DPI, theme and restart persistence; keep all results accessible with no arbitrary caps, viewport culling or hidden omission.
- [ ] Inspect actual native screenshots at typical widescreen, multi-monitor and compact sizes, compare approved feature intent and action cost, correct wasted space/clipping and inaccessible actions, and verify existing studio UI unaffected.
- [ ] Verify card/inspector data is bound to real normalized source/offer/file records; show stale, unknown, unavailable, partial, auth-required and browse-only states distinctly; no simulated data, fake previews or inactive controls in production.

## R-0096 Exhaustive ongoing source coverage and provider registry
- [ ] Reconcile all 232 seed records and the full 463-record upstream inventory with actual source metadata and reviewed disposition; keep per-source status, evidence, license/terms, capability, test fixture, priority, freshness and provenance. Add newly discovered families without fixed limits; report counts of merged, confirmed, unsupported, deprecated and unresolved.
- [ ] Demonstrate adding an authorized new provider and paste-an-exact-asset-link without rebuilding the UI; support source grouping, custom sources, aliases, source disable and export/import without destroying records or changing personal bookmark data.
- [ ] Prove provider availability changes and incomplete/failed pagination remain explicit, last-good metadata survives, and lead-only entries cannot be misrepresented as implemented discovery/acquisition.

## R-0097 Canonical shared acquisition engine — no scraper or browser fork
- [ ] Prove shared upstream primitive reuse with exact source pins, adapter contract, sanitized fixtures, upstream contribution receipt and at least two consumer workflows, without duplicate production scraper/browser code.
- [ ] Demonstrate actual API-first results/asset acquisition for Poly Haven and ambientCG and another supported source, exact variants, credits and data; demonstrate provider-appropriate interactive/manual fallback for restricted/unsupported sites through Noxviola.
- [ ] Run real and synthetic provider tests for auth expiration, invalid/changed schema, redirects, 403/429, CAPTCHA and partial responses; fail safe and preserve authorized access, last-good result, rate budgets and existing app behavior.

## R-0098 Full-fidelity asset identity, offer and rights ledger
- [ ] Test same item on two marketplaces, different variants/versions/rights, title collisions, alias redirects, packs with multiple licenses and missing metadata; preserve each source/offer and exact file.
- [ ] Use current actual license and file provenance for sample free, paid, creator and engine-specific records; produce `CREDITS`/notices and release rights report with unresolved/restricted export gates, preserve earlier acquired license evidence when a later source changes.
- [ ] Show source link and version/format/price timestamp, complete missing fields as unknown, and let user verify evidence directly; do not fabricate price, original resolution or a license classification.

## R-0099 Agent-first acquisition, selection and project integration
- [ ] Exercise one real agent and one human GUI flow over the same source records, CLI and native API: search, compare, inspect rights/variants, request free/owned acquisition, import, verify, place, refresh and export; prove shared state and idempotency across entrypoints.
- [ ] Test blocked/missing capability, stale quote/license, wrong file, duplicate requests, agent cancellation/restart, unsupported provider, malicious third-party page content and cross-account scope; no false success or leaked secrets.
- [ ] Provide discoverable versioned tool schema, examples, machine-readable receipts and full cursor/count semantics. Verify agent can traverse all available results and retrieve exact source evidence without scraping the GUI.

## R-0100 Free, owned, paid and subscription purchase control
- [ ] Use local synthetic transaction fixtures to prove explicit approval, quote expiry/change, cancellation, retry/reconcile without duplicate charge, already-owned and free claims, bundles and recurring disclosure, unsupported checkout and user-controlled fallback.
- [ ] With explicit user authorization and a legitimate supported provider workflow, prove actual allowed acquisition and entitlement/import; never perform a live paid test without specific approval. Mark provider purchase integration unverified when no permitted live proof exists.
- [ ] Verify no payment/secret data is exposed to agent/telemetry/public repo and no asset release or redistribution is inferred from purchase alone.

## R-0101 Immutable acquisition pipeline into the existing Asset Library
- [ ] Real download of highest available authorized variant into vault: compare exact delivered bytes/hash, original archive and unpacked files, license/source receipts, create two target derivatives and restore original byte-for-byte; test target switching without degradation.
- [ ] Exercise interruption, resume, 304/ETag change, corrupted/incomplete download, unsafe archive, duplicate paths, wrong file/offer, rollback, full disk, permissions, stale signed URL and existing vault state; preserve original source and actual license.
- [ ] Verify private asset storage never publishes purchased/proprietary files in GitHub/Drive backups without explicit authorized scope; project export contains only allowed runtime variants, credits, dependencies and no Workshop/Noxviola requirement unless intentionally chosen.

## R-0102 Creator and mature-rated content source handling
- [ ] Test safe defaults, opt-in mature-rated category visibility, unknown-rating behavior, disabled sources, private/individual scope, source-access and user choice; no leakage in shared search, telemetry, agent output or public artifacts.
- [ ] Verify supported creator-storefront assets through actual authorized non-explicit development-asset workflows, preserve original rights/receipt, and show unsupported content/access clearly rather than scraping restricted posts or using mirrors.

## R-0103 Asset preview, compare and creator-ready quality analysis
- [ ] Verify real representative 3D, PBR, 2D, animation, audio, font/vector and UI previews and compare against actual source files and authorized previews, including unsupported/corrupt formats and cache invalidation.
- [ ] Drag authorized assets from discovery/browser/local library into both a real game-specific mod workspace and an original game/app scene, with no restart where the runtime capability has been proven, and demonstrate transaction, undo and master preservation.
- [ ] Test accessibility, keyboard, preview focus/audio, source links, direct actions, large datasets and repeated compare; prove accurate quality reports and no loss of output fidelity.

## R-0104 Full application creation and supported application modification profile
- [ ] Demonstrate a complete real original desktop app from editable screens/components, assets, navigation, working state/input, accessibility, build, launch, persist/reopen and export, with an app-native dependency manifest and no Workshop installation required.
- [ ] Prove supported web/mobile project exports where target platform is qualified, actual working UI and packaging, and supported application theme/plugin modification with backup/rollback on a real permitted app; record unqualified target limitations instead of pretending parity.
- [ ] Reuse assets and design components between game UI and app UI, preserving high-quality masters, variant provenance, rendering state, licenses, responsive layout and agent/CLI parity without breaking any earlier mod/game workflows.

## R-0105 Shared scraper efficiency, cache, streaming and full result completeness
- [ ] Measure cold/warm first useful result, full all-provider result completion, p50/p95/p99 interactive latency, CPU/GPU/RAM, requests/bytes, original transfer integrity and total output counts against best existing baseline; show actual no-loss improvement, not just lower request count because of less content.
- [ ] Test overlapping agent+UI queries, single-flight, stale concurrent results, cancellation without killing other subscriber, repeated/short pages, 304, invalidated cache, 429 Retry-After, auth partition, source failure, offline last-good, and full result reconstruction; no bypass or hidden cap.
- [ ] Contribute generic verified improvement plus regression fixtures to upstream owner(s), pin the new version in at least two affected consumers and prove preserved workflows; keep source-specific Workshop logic local.

## R-0106 Proven vertical slices, integration and release gates
- [ ] Pass full 94 earlier requirements and R-0095–R-0107 with evidence, prove at least one genuine supported path per source family and explicitly track remaining individual provider dispositions and unresolved sites.
- [ ] Complete actual installed native studio and real Noxviola browsing workflows; compare screenshots and functionality, agent tools, purchase review/receipt, vault, all runtime/export/performance tests and local rollback, preserve exact source/license provenance.
- [ ] Publish verified source/checkpoint, complete IIS and real GitHub Wiki where supported; ensure references/registry are synchronized, private inputs excluded from public commits, and record precise remaining implementation gaps honestly.

## R-0107 Source registry semantics and implementation-grade interface contracts
- [ ] Validate schema, unique IDs, complete source inventory, exact links/evidence dates, unimplemented status and machine-readable results; reject invalid or duplicate identity, bad origin and overclaimed unsupported actions.
- [ ] Verify normalized service contracts across CLI/MCP/GUI and persistence/upgrade migrations; run adversarial fixtures and explicit provider capability/quote/rights/receipt gates before activation, with no hidden data loss.

## R-0108 Project Compass, single-source organization and zero-loss continuity
- [ ] Demonstrate a creator and a coding agent can find the exact current supported workflow, source, evidence, next step and relevant requirement within a compact searchable entrypoint; verify links, stable IDs, shared state and real status.
- [ ] Interrupt/resume with changed source or a failing test; retain all scope, exact commit/build/job, completed and open items and next action, no rediscovery or duplicate plan. Reopen invalidated evidence without dropping history.
- [ ] Verify all 107 prior requirements are retained; no competing production repository, independent browser/crawler, or duplicate canonical catalog; validate generated Wiki navigation and review status against actual proof.

## R-0109 Canonical Tool Lab and continuous comparative research
- [ ] Validate canonical registry identities, unique IDs, historical observations, source/evidence fields, full query counts and all reachable results. Verify all prior 142 records survive and new records resolve or carry exact unresolved next actions. Direct source links, unknown version, no-result, filters and comparison behave correctly.
- [ ] Complete a representative on-demand research pass with source/alias reconciliation, freshness, release/branch selection, rights review, disposition and a concrete ready implementation task; document exact remaining source coverage and failed routes, not an internet-wide completeness claim.
- [ ] Exercise native Tool Lab and CLI/MCP on same source records, accessibility, compactness, no stale filter state, persistent preferences, full result visibility and no-regression performance. Verify that an untested source never appears as installed or accepted.

## R-0110 Release Doctor and SkyrimModToolkit parity-plus
- [ ] Run same owned/synthetic release-project corpus against exact upstream release and Workshop; compare all four feature modules, known seeded findings, false positives, report traceability, no source writes and full output coverage. Record unresolved exact upstream schema or unavailable binary explicitly.
- [ ] Prove Papyrus encoding, duplicate declaration, property and lifecycle rules against compiler/record/runtime fixtures; no unsafe repair, no source bytes changed, preserve unknown diagnostics, correct findings and direct navigation.
- [ ] Prove dialogue graph, line/voice versioning, translation and output manifests with original/authorized voices; generate supported game-native voice/lip outputs, run real dialogue in game and preserve missing/unconfigured status.
- [ ] Validate construction plan/blueprint schema, invalid references, transforms, dependency failure, dry-run and rollback with real CK/runtime fixture; complete approved staged changes with re-opened data and ordinary clean game-native export.

## R-0111 Runtime inspection, asset preview, save diagnostics and load acceleration challengers
- [ ] Real game selects mesh parts/terrain/characters and shows accurate winning provenance and transforms; verify native studio ↔ runtime selection and CLI evidence against exact upstream inspector; staged edit and compatible live refresh without unrelated mutation.
- [ ] Compare full asset/file/archive corpus, rig/animation/material preview, search and direct actions against qualified viewer; test cold/warm index, delta/delete/overwrite, no locks after operations and no missing results.
- [ ] Compare save round-trip bytes, co-saves, diagnostics and new-output repair with exact supported save fixture; load new save in real game; original unchanged and rollback proven.
- [ ] Repeated controlled same-profile start/load test, measured full-load improvement with unchanged content/runtime, p50/p95, CPU/GPU/RAM/IO, stale invalidation and no material regression. Keep an experimental backend unpromoted until proof.

## R-0112 Contemporary authoring rivals, Sims 4, app and game workflow parity
- [ ] Compare one full real Bethesda mod authoring/build/test/export per supported current profile against qualified tools with exact source/versions, inputs, records and game output. Use CLI, GUI and agent through same operations; preserve clean mod dependencies and rollback.
- [ ] Compare Sims DBPF, CAS/animation/rig/lot and script/tuning workflows against actual installed Studio and new authoring candidates; native output loads in real game; preserve original assets and no loss of unknown data.
- [ ] Demonstrate original game and app creator workflow with same shared asset vault, scene/UI, native build/test/export; compare full task steps, quality and performance against selected editor references. No duplicate game engine or browser.
- [ ] Verify authorized publishing draft, exact files, rights and attribution, current AI disclosure and approval; source identity retained, no unattended actual upload or hidden purchase.

## R-0113 Competitive benchmark receipts and release qualification
- [ ] Execute independent comparable runs on same pinned fixtures for release diagnosis, live inspection, asset indexing, startup, package/mesh edits and build/export. Record correct counts, fidelity and actual user experience; reject regressions and document unqualified cases.
- [ ] Invalidate and rerun a changed dependency/source fixture while preserving earlier benchmark history. Show exact ready next task; no silent scope loss, duplicated evidence or unverified checked-off gates.
- [ ] Verify final release uses all applicable prior requirements and real runtime proof, exact source and artifact identity, license/provenance, GitHub/Drive/Wiki and standalone exports. Keep unresolved work open rather than claim parity from research.

## R-0114 Useful, beautiful and synchronized engineering documentation
- [ ] Verify README/Wiki/Tool Lab source links, direct actions, no broken navigation, exact status and evidence, versioned old links and native compactness/accessibility. Confirm actual live Wiki update or record publication blocker.
- [ ] Demonstrate a newcomer can find, run and validate a supported operation and a research agent can discover/inspect the canonical source entry, exact requirement and next test without reading duplicate catalog files.

## R-0115 Minecraft Workshop: full Java, Bedrock and server authoring
- [ ] Select each new profile through the same studio, CLI and agent APIs; keep old profile IDs and all existing asset/variant records readable and exportable; real authoring routes report qualified/unsupported per target, not pretend a profile enum proves full support.
- [ ] Build, stage, run, edit and export real current Java mod, Paper plugin, Bedrock add-on and historical compatible fixture with exact pinned source/toolchain and native client/server acceptance; prove source code, registrations, assets and behavior survive visual/code round trip.
- [ ] Independently compare arbitrary code and visual generation, data and resource schemas, packaging and creator steps to current MCreator/Misode and loader-native tools; document gaps, no fixed-template ceiling or Workshop runtime dependency.

## R-0116 Hytale Workshop: asset editor, game mechanics, server and world development
- [ ] Pin and inspect actual stable and opt-in pre-release schema/API, server and client compatibility; round-trip real authorized asset definitions including inheritance and unknown fields and compare official editor behavior.
- [ ] Author and deploy an original Hytale model/texture/animation, gameplay asset and Java server plugin, verify client/server behavior, world/prefab placement and reopen, package into ordinary target outputs and verify on clean environment.
- [ ] Verify meaningful graph and property editing parity-plus, failure handling, preview, version-specific reloading and exact tool/runtime diagnostics; retain unqualified capabilities as active work.

## R-0117 Enderloom reuse, shared development infrastructure and ownership
- [ ] Resolve concrete shared source/service paths, versions, licenses, capabilities and actual test evidence for each Enderloom reuse candidate; every retained/missing operation has a disposition, same stable IDs and next test.
- [ ] Execute one end-to-end shared Enderloom instance launch and creator project transfer using authorized source, no second launcher/download subsystem; prove version and dependency closure, restart and failure recovery, CLI/GUI/agent same actions.
- [ ] Reuse real port/conversion/Variant Foundry implementation and receipts through one contract; verify Workshop and Enderloom exchange editable assets without losing namespace, registration, animation/texture data or permissions; generic improvements returned upstream.

## R-0118 Dockable Blockbench, Blender and external creator tools
- [ ] Actual Blockbench and Blender launched from selected project, docked/split/undocked and normal window with correct focus/keyboard, multi-monitor/DPI and saved layout; verify original features, native screenshots and process lifecycle including failure/close/reopen.
- [ ] Real .bbmodel/.blockymodel and .blend edit round trips with material, texture, rig/animation, UV, transforms and correct source references; CLI/agent invoke same operations; no original overwrite or silent lost edits.
- [ ] Verify authorized Hytale Bridge and game-specific format plugin against exact versions, scoped endpoint and supported reload; Blender automated export receives real receipt, no arbitrary script execution from an asset download. Qualify each tool mode separately.

## R-0119 Unified block-game Asset Discovery collections and provider identity
- [ ] Browse all source records and every matching filtered collection, exact counts, live search and keyboard, source alias and direct link, unknown facet and reset; verify Minecraft/Hytale source distinctions and target selection is separate from source ecosystem; test source directory via CLI/GUI/agent.
- [ ] Verify exact authorized real source metadata, item version/license/offer identity, API terms, purchase/manual approval, owned entitlement, safe staged download and source-specific failure for each qualified provider operation; preserve unresolved records, no guessing or bypass.
- [ ] Demonstrate Minecraft/Hytale model, texture pack, map, schematic and plugin listings in unified library with source-specific preview, dependency and rights evidence, and rights-aware cross-project use; no duplicate catalogs, browser or scraper.

## R-0120 Block asset interchange, semantic preservation and reusable masters
- [ ] Original-byte hash and full metadata round-trip, independently verified derived outputs for Minecraft ↔ Hytale ↔ general art/game pipeline using authorized representative sources; compare visual geometry/UV/material/animation and semantic coverage; unsupported fields explicit and recoverable.
- [ ] Test cross-target reference/dependency graph, missing textures, namespace collisions, animated texture, high-resolution source, rig pivot transforms, rights ambiguity/denied redistribution and approved export; preserve master and existing asset vault behavior.
- [ ] Compare with actual Blockbench/Blender and Enderloom model compiler, glTF validation and render fixtures; demonstrate no unapproved quality degradation, no hidden unsupported fields and no duplicate derivative when recipe unchanged.

## R-0121 World, schematic, prefab, terrain and structure workspaces
- [ ] Import and edit complete version-pinned Java, Bedrock and supported Hytale world/prefab/structure fixtures; compare counts, block states, metadata, entities and placement against native tools and actual reopened game world; original unaffected.
- [ ] Verify large world selection, schematic clipboard transforms, missing/malformed resources, modded block unknowns, atomic backup/undo, export/reimport and reusable mesh preview; benchmark matched workload, no silent loss.
- [ ] Real native client/server placement and restart persistence with correct dimension/coordinates/permissions, explicit unsupported target formats and receipt of derived art versus native world state.

## R-0122 Server plugin/model-pack and gameplay conversion
- [ ] Real authorized premium or original synthetic model-pack and plugin fixture census, source rights and dependency closure, visual/model-runtime/gameplay coverage ledger; unknown fields explicitly unresolved, no hidden omission.
- [ ] Reproduce animated model/skills/furniture/items/entity interactions, client/server sync and persistence in original and target installed runtime, compare complete outcomes and performance; export native target outputs without Workshop dependency.
- [ ] Test malicious archive/path traversal, unknown plugins, executable trust review, failed dependency, unsupported semantics, rights denial, safe staging, undo and source preservation; no production server mutation without scope approval.

## R-0123 Live block-game sessions, A/B comparison, acceleration and clean release
- [ ] Launch real owned Java, Bedrock and Hytale current targets; demonstrate window docking and one actual supported live update with native logs, screenshots, saved world reopen; test restart-required or unsupported cases honestly, no fake game surface.
- [ ] Run A/B native client comparison and correct dedicated/integrated server proof, distinct process/instance IDs, registry/dependency/content counts, interactions and visual fidelity; measure equal-work launch/edit latency and preserve complete work.
- [ ] Produce and independently install each target-native release in clean environment with Workshop absent; verify game loads, behavior, permissions and no developer-only bridge; retain exact hashes and proof receipts.

## R-0124 Block-game Project Compass, Tool Lab and Academy evidence
- [ ] Validate all prior IDs and records preserved, source and alias identity, new profile routing, registry and Wiki navigation, evidence quality, searchable complete filtered views and explicit current checkpoint/next step.
- [ ] Test selected current competition on same complete authorized inputs, independently compare official tools for authoring, asset browse and interchange, real native client/server, UI/UX and runtime performance; no claims until evidence.
- [ ] Execute one full real Academy recipe per new profile, direct tool links and current instructions from actual target; update shared evidence and acceptance receipts without duplicating upstream Enderloom/Athena/Noxviola work.

## R-0125 — One useful home, no repository landfill
- [ ] Each tracked source capability has a destination owner, implementation disposition, proof link and remaining blocker; use the current migration reference and canonical R-ID ledger, not parallel competing backlogs.
- [ ] Qualify actual replacement workflows and remove operational reliance on Minecraft-Mod-Vault; do not mistake copied source, documentation, release ZIP, or temporary adapter for finished migration.
- [ ] Preserve current Workshop and Enderloom features, direct actions, native performance and user data; review actual differences and run equivalent-work tests.

## R-0126 — Unified artifact identity, archive inventory and OmniManager behavior
- [ ] Run old Go hash oracle versus Rust for empty, whitespace, binary, boundary and large inputs; detect changed-source mismatch; preserve entire archive inventory and unknown metadata with explicit malformed/unsafe findings.
- [ ] Qualify exact provider identity, mismatched versions, custom builds, Bedrock manifests/world linkage and safe install/enable/disable/update/rollback in real isolated instances.
- [ ] Prove uncapped results, full data equivalence and performance on representative large inputs; preserve provider provenance and manual conflict resolution.

## R-0127 — Creator Vault, Recommendations and historical evidence in Asset Discovery
- [ ] Import and validate exact row count and identities, preserve full values and provenance, query all records without caps, never expose private imports in public builds, reports or CI.
- [ ] Reconcile aliases, exact provider IDs, timestamps and source evidence; prove creator/channel/video/import/collection workflows and user-controlled update on current source.
- [ ] Keep public and owner-local records separate; provenance, download rights and verified adapter status must remain visible and honest.

## R-0128 — Mod Doctor, Compatibility Brain, Repair Lab and Porting Lab
- [ ] Query complete historical version and repair evidence; merge historical tool observations into the existing registry with exact identities or explicit unresolved aliases.
- [ ] Verify actual compatibility and porting against exact current versions and direct old fixtures; test repair mutation in an isolated copy, preserve original and unrelated entries, compare game behavior and performance.
- [ ] Qualify all legacy compatibility/repair/port workflows, including unique newer orchestrator and planner functionality; replace stale pins only after current authoritative evidence and real tests.

## R-0129 — One shared TestGrid and live-runtime evidence contract
- [ ] Validate legacy manifest structures and required fields; reject unsupported finite execution before process starts; test approvals, paths, logs, hashes, timeout, failure, and captured artifacts on supported Windows/Linux.
- [ ] Reproduce full old TestGrid self-test and all runtime adapters against actual servers and clients; prove cancellation and process-tree cleanup, secure credential redaction, persisted runs, JUnit/HTML and API compatibility.
- [ ] Use this same test engine in Release Doctor and Live Studio; no parallel runner or fake runtime acceptance.

## R-0130 — WorldForge and OmniBridge as shared authoring, not duplicate tools
- [ ] Compare the old WorldForge/OmniBridge workflow corpus and real Java/Bedrock world outputs, including malformed/corrupt data and unknown registry handling.
- [ ] Prove reversible staged repair, original restoration, no missing chunks/fields and actual game load/save/restart in exact supported versions.
- [ ] Integrate conversion progress/diagnostics, preview and undo into the existing Workshop UI and CLI; retain full-resolution original assets and permitted licensing.

## R-0131 — Individual projects, branches, pull requests and research disposition
- [ ] Reconcile every source ref, open PR, main tree path group and release asset against destination source and test evidence; identify exact unsupported/held/unresolved items.
- [ ] Verify independent project build/release/source and license provenance, confirm no unique useful data or work is lost, and update inbound cross-links to actual canonical locations.
- [ ] Preserve local user data, releases, source identity and recovery path without a permanent duplicate product or unnecessary backup repo.

## R-0132 — Retirement gate and professional GitHub organization
- [ ] All R-0125–R-0131 leaf and runtime gates evidenced; no outstanding useful branch/PR/project/release/issue/consumer dependency and no lost original data.
- [ ] Publish working code, exact CI and actual Wiki, complete current IIS and private data receipt to authorized storage; report any blockers truthfully and keep old repo intact until owner explicitly deletes it.

## R-0133 — Universal web game product contract and first vertical slice
- [ ] Record INTA source and baseline commit, same-map screenshots, input replays, resource use and FPS/frame-time distribution before changes; prototype actual PixiJS 3D in the existing game rather than a fake showcase.
- [ ] Prove one real in-game edit → play → save → reload → share/export workflow in both 3D and 2D, with no installation of the native Workshop required by players.
- [ ] Provide an integration template and documented capability contract for subsequent games; preserve the previous working rendering backend until validated.

## R-0134 — Shared simulation, renderer adapters and seamless dimension switching
- [ ] Switch during actual gameplay without losing entity identity, position, player progress, edits or save compatibility; test camera, controller/touch/keyboard, aiming, occlusion, vertical paths and collisions in each supported mode.
- [ ] Benchmark pinned PixiJS 3D on actual devices and browsers; compare WebGPU and fallback paths, verify beta feature availability and device loss recovery, and expose capability gaps honestly.
- [ ] Prove simultaneous 2D HUD/3D view and mixed 2D/3D per-object representations, including a synchronized overhead and 3D editor viewport.

## R-0135 — Delightful embedded Creative Mode and precise Advanced Mode
- [ ] Exercise drag/drop from local GLB and sprite files, selection, transforms, surface snapping, physics placement, brush, prefab copy, hierarchy, undo/redo and playtest with actual game assets.
- [ ] Demonstrate the same edits from first-person, free-fly, 2D/isometric and split views; verify mouse, touch, controller and keyboard-only navigation, focus and accessible shortcuts.
- [ ] Measure editor-open and editor-closed overhead, selection/placement latency on dense maps, incremental updates and responsive galleries; lazy-load editor and dispose unused resources.

## R-0136 — World building, terrain, prefabs and gameplay authoring
- [ ] Build and play a driving/free-roam map, a 2D tile/platform map and a gameplay-objective map from templates; prove terrain, spline, prefab, trigger and save/export round trips.
- [ ] Show incremental chunk, collision and navigation rebuilds after edits without blocking the main thread; undo every destructive operation; preserve procedural seeds and editable source.
- [ ] Validate graph actions, routes, objectives and NPC navigation in real playtests, including invalid/cyclic graph and inaccessible spawn cases.

## R-0137 — Immutable Asset Factory and multi-representation exports
- [ ] Round-trip a model, animated character, vehicle, terrain, modular building and sprite pack across both modes; verify material, rig, texture, animation, scale and collision semantics with visual evidence.
- [ ] Verify source hashes unchanged, deterministic derived hashes and deduplication; download only required variants and validate optimized assets against originals, including documented lossy operations.
- [ ] Prove searchable source-linked asset browser, license/provenance filters, preview, drag-and-drop import and authorized export, with blocked unsupported or restricted assets.

## R-0138 — Mandatory Rust Anything / Fast Anything / Shrink Anything optimization loop
- [ ] Pin and exercise each of the three owner-selected upstream workflows against a representative source fixture; record exact commands, before/after tests, held-out data, benchmark, runtime compatibility and safe rollback.
- [ ] Prove a Rust/WASM hotspot improvement in the real game with end-to-end browser evidence, and reject a slower candidate; measure startup, transfer overhead, CPU/GPU/memory and compressed bytes.
- [ ] Prove shrink review protects lazy-loaded assets, dynamically referenced modules, mods, modes and save compatibility; compare full feature/asset coverage and refuse unsafe deletion.

## R-0139 — High-performance web runtime, physics and worker architecture
- [ ] Compare same seeded simulation with Rapier and challenger engines, including collisions, stacking, characters, projectiles, vehicles, dense worlds and navigation; measure p95/p99 and memory with identical outputs.
- [ ] Qualify single-worker and multithreaded/SIMD paths on Chrome, Firefox, Safari, mobile and constrained hardware; test unsupported capabilities, worker failures, cancellation and device recovery.
- [ ] Measure frame pacing and worker transfer costs; use bounded queues and incremental rebuilds and prove a real improvement without dropped simulation fidelity.

## R-0140 — Rendering, loading, build and runtime quality optimization
- [ ] Run exact-camera/render comparison, audio and simulation replay for each optimization; archive raw/perceptual metrics, original assets, build IDs, tolerances and rollback; reject material regressions.
- [ ] Record cold/warm startup, downloaded/decoded bytes, peak/steady memory, p50/p95/p99 frame times, long frames, CPU/GPU and input latency across representative maps and real devices.
- [ ] Prove normal gameplay does not load the editor or unrelated mode assets, optional WebGPU features degrade safely, and WebGL/host fallback preserves a working game.

## R-0141 — Performance Center and quality-preserving adaptive modes
- [ ] Test calibration and settings on low, mid and high hardware; record exact hardware/browser, frame pacing and user-facing reason for each recommendation.
- [ ] Prove settings preserve save/world/progression, controller/input, artistic intent and clean device recovery; compare 2D and 3D against each intended reference.
- [ ] Measure actual editor/gameplay responsiveness and disclose any unmet target; maintain full-quality baseline and reversible settings.

## R-0142 — Local-first projects, secure Workshop community and collaboration
- [ ] Prove local save, crash recovery, version migration, map round trip and standalone export on real browsers; invalid packages fail safely with original project intact.
- [ ] Demonstrate user import/remix/credits and actual publish/download when service exists; test moderation, authorization, untrusted data and multiuser conflict resolution before release.
- [ ] Test collaboration undo/redo, concurrent edits, disconnected changes, network jitter and authoritative playtest separation; document unsupported cross-game capabilities.

## R-0143 — Agent skills, browser testing and AI-assisted creation
- [ ] Demonstrate approved agent-driven edit/inspect/playtest through the same command API, reversible changes, real browser trace, valid asset import and safe failure handling.
- [ ] Run automated input replays, bot traversal, accessibility, map/asset validation, cold/warm perf and visual comparisons with fixed fixtures; use TestGrid as one evidence owner.
- [ ] Verify skills and tool source/version/license; run representative tasks against baseline and only promote reproducible quality and speed improvements.

## R-0144 — Continuous Tool Lab, Engineering Atlas and release evidence
- [ ] Track every candidate with unique stable TOOL ID or explicit alias, exact source and honest evidence state; reconcile prior asset sources rather than create a second catalog; retain stale observations.
- [ ] Compare fixed workloads with equal quality and complete feature coverage; record raw data, reproducible procedure, source/build IDs, hardware, dates and rejection/rollback; protect source/asset fidelity.
- [ ] Exercise build, PR and release gates through existing TestGrid; demonstrate a validated improvement shared across at least two compatible web games and feed findings to Engineering Atlas when authorized.

## R-0145 — Historical coverage and release order
- [ ] Recover the original requirements, prose and acceptance IDs without loss and validate coverage, paths, phases, source links, dependencies and supersessions against every revision.
- [ ] Demonstrate a trace from an issue and a historical prototype to current behavior, tests and unresolved work. Confirm actual source, publication and board states independently.
- [ ] Prove the library can ship independently of the full editor. Preserve advanced processing and all outstanding studio requirements through their own release gates.

## R-0146 — Independent libraries, ownership and physical organization
- [ ] Configure and reopen more than one root including linked and managed content. Move a library, reconnect unavailable media and verify all records, references, originals and dependencies.
- [ ] Apply and reverse custom organization across related files. Compare filesystem identity, physical bytes and virtual views, with no unsolicited edits to linked content.
- [ ] Show real storage and cache usage, missing and duplicate reports and a reviewed recovery route. Test interrupted storage changes and uncertain matches without destructive action.

## R-0147 — Native GPUI host and implementation selection
- [ ] Produce a repeatable native Windows build with a complete dependency inventory and show the same typed services across the desktop and automation surfaces.
- [ ] Build eligible candidates at recorded revisions and compare the same files, queries, scroll, window changes, playback and rendering tasks for quality, latency, startup, memory and GPU use.
- [ ] Record eligibility and decisions for every named candidate and current alternative. Demonstrate fallback, compatibility and rollback before promoting any change.

## R-0148 — Cohesive black native interface
- [ ] Inspect the actual native release across representative window sizes, DPI, monitors and themes. Exercise keyboard and pointer interactions and confirm text, selection and focus visibility.
- [ ] Compare the changed tasks to the existing capability inventory and retained references. Repair inaccessible actions, clipping, lag and visual regressions before qualification.

## R-0149 — Search local and online holdings together
- [ ] Search multiple live providers alongside local assets, demonstrate a recovered local match and distinguish empty, partial, offline, blocked and cancelled results.
- [ ] Exercise every filter, saved group and ranking mode on a known corpus with identical files from different sources, ambiguous prices and missing metadata.
- [ ] Traverse the complete result set with bounded memory, no arbitrary result loss and no bulk acquisition of listings or files.

## R-0150 — Provider coverage and acquisition boundaries
- [ ] Match every historical upstream path to the pinned publisher release, validate schema and digest, expose item-level metadata and retain independent dates and provenance.
- [ ] Resolve all seed identities and per-operation evidence. Exercise live public retrieval, permitted authenticated paths, owned and paid gates and truthful unavailable states separately.
- [ ] Verify independent content filters, initial safe settings, explicit opt-in, fresh-profile behavior and absence of private or restricted content from public exports.

## R-0151 — Browser workspaces connected to assets
- [ ] Use an actual embedded renderer on multiple permitted sites and verify all browser actions, tabs, layout restoration, site-specific handling and cleanup.
- [ ] Identify a supported item on a real page and exercise each applicable contextual operation with exact source and file identity. Explain unavailable actions visibly.
- [ ] Simulate an unavailable renderer and prove native provider operations still work with truthful capability reporting.

## R-0152 — Private accounts and interrupted authorization
- [ ] With consent, connect two accounts through supported official interfaces, restart and verify identity separation and persistence, then test expired, switched and signed-out states.
- [ ] Demonstrate a user-required step, notification, concurrent work, cancellation and resumed permitted action without passing account secrets to agents or artifacts.

## R-0153 — Resumable acquisition and import
- [ ] Trace a real selected package from listing and duplicate check through integrity validation, extraction, organization, thumbnail generation, immediate search and reuse.
- [ ] Exercise each supported intake path, archive failure, interrupted transfer, changed upstream content, destination failure and retry while preserving valid files and avoiding unnecessary variants.
- [ ] Operate concurrent transfers in the native manager, observe speed, status and notifications, change priority and resume across restart.

## R-0154 — Inspectable, attributed and editable metadata
- [ ] Inspect a representative mixed-media corpus with independently known values. Compare each reported technical property and distinguish unsupported measurements from zeros.
- [ ] Correct a personal field, regenerate inferred data, export and restore. Verify immutable source observations, authorship, license evidence, project links and confidence labels.
- [ ] Query, sort and inspect the same identities through GUI, CLI and agent interfaces with equivalent permitted results.

## R-0155 — Portable metadata and disaster recovery
- [ ] Copy an authorized test collection to a different root, rebuild all disposable state on a clean installation and compare assets, source links, credits, collections and project usage.
- [ ] Detect missing, changed, duplicate and incompatible records. Demonstrate relinking, version migration, failed repair recovery and byte-identical original preservation.

## R-0156 — Browser modes and interactive media previews
- [ ] Exercise every view and media control on real permitted files and compare decoded dimensions, geometry, timing and appearance with independent references.
- [ ] Browse a large mixed collection during background work, measure frame time, memory and cache behavior, change roots and test recovery from invalid media.

## R-0157 — Persistent multi-pane creative workspaces
- [ ] Operate two independent web sources, local files and an interactive preview concurrently. Reorder, split, detach, synchronize, transfer and redock without losing work.
- [ ] Restore the actual layout, selected items, active sources and shortcuts after restart and monitor changes. Confirm keyboard access and recover interrupted layout changes.

## R-0158 — One agent and developer interface for creative assets
- [ ] Discover the tools using the documented schemas, then run an end-to-end acquisition from an independent agent and inspect the same identity through all supported interfaces.
- [ ] Exercise progress, cancellation, failure, stale state, duplicate suppression, scope refusal, recovery and clean disconnect. Inspect all returned and exported data for privacy.
- [ ] Reuse an existing catalog item from two independent project consumers and verify attribution and usage tracking without redundant physical storage.

## R-0159 — Control existing creative applications and their updater
- [ ] Inventory real installed applications, select a version, verify each declared operation and launch the appropriate editor on an isolated working copy. Verify missing and changed executables are reported.
- [ ] Exercise supported command controls on real creative applications, monitor the job, recover failures and import changed results as descendants of unchanged originals.
- [ ] Demonstrate supported managed update checks and authorized application of an update with re-probe and recovery. Confirm no unrelated installation, duplicate download or abandoned process.

## R-0160 — Advanced conversion and authoring interoperability
- [ ] Convert real authorized assets in each declared lane and independently compare geometry, animation, sound, materials and dependencies against the original.
- [ ] Test batch cancellation, retry, recipe changes, external tool and generator return paths and rollback. Verify source hashes, reproducibility and target-specific use.

## R-0161 — Native game and map authoring
- [ ] Discover and acquire an authorized asset, drag it into a real scene and play immediately. Test undo, redo, crash recovery, reload and runtime-only packaging.
- [ ] Demonstrate the full editing matrix in both original 2D and 3D projects and independently verify play behavior, fidelity and exported dependencies.

## R-0162 — INTA Free Roam vehicle and world creation
- [ ] Import an authorized vehicle fixture, configure functional parts and audio, test drive in both perspectives, export and edit the same package in a second compatible project.
- [ ] Edit an interior and world interaction, switch perspectives during play and compare collisions, camera, controls, saved state and measured performance with the pinned baseline.

## R-0163 — INTA pinball and reusable gameplay components
- [ ] Build and play an original table using functional components and a connected campaign. Compare scoring, collisions, events, accessible controls and performance on representative targets.
- [ ] Round-trip the map offline, reject invalid content without executing submitted code and verify sharing includes only approved files, source references and credits.

## R-0164 — Reusable integration SDK and project exports
- [ ] Integrate the same asset in an external project and at least two compatible web game contexts. Exercise embedded editing, loading, independent export and clean reopening without the personal library.
- [ ] Compare exported file hashes and credits to the expected dependency closure. Reject missing dependencies, unapproved distribution and leakage of unrelated or sensitive data.

## R-0165 — Responsiveness, failure recovery and process ownership
- [ ] Compare representative repeated workloads with equal output quality. Test source loss, storage disconnection, interrupted work, restored settings and idle resource behavior.
- [ ] Record processes before launch, during real work and after normal close, cancellation and failure. Verify owned children exit and explicitly retained services and unrelated processes remain controllable.

## R-0166 — Format Lab and retained Tool Lab issue scope
- [ ] Traverse an owned format sample from original bytes to annotated fields and back, compare with an independent documented reader and recover the unchanged original.
- [ ] Record separate issue dispositions, source and rights reviews and independently tested outcomes for permitted workflows before reporting either item complete.

## R-0167 — Release one qualification on the delivered build
- [ ] Start a concurrent query against multiple real asset providers and observe each source result or failure.
- [ ] Identify a genuinely free matching item using current rights and price evidence.
- [ ] Complete a supported first-party login with the user handling required interaction.
- [ ] Restart the application and verify the same legitimate identity remains connected.
- [ ] Fetch the selected original variant into the configured independent library.
- [ ] Verify its source name, creator, provider, listing, licensing and technical properties against independent evidence.
- [ ] Inspect its organized location, generated preview and searchable record.
- [ ] Retrieve the same stable identity through both CLI and MCP.
- [ ] Have an independently connected agent select and acquire a second approved matching item.
- [ ] Reference both assets from another project without unnecessary copies and inspect its credits and dependency manifest.
- [ ] Restore open panes, settings, browser tabs and identities across restart.
- [ ] Relocate a test library and reconstruct its metadata and collections independently.
- [ ] Close the delivered product and verify process cleanup against the initial inventory.
- [ ] Install and launch the package on a clean supported system, exercise the managed update path and recover safely from an interrupted update.
