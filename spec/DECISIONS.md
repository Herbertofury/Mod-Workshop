# Decisions

- Accepted: one repository, Bethesda Workshop, Rust-first production, all authoring operations accessible via CLI, Skyrim SE/FO4/Starfield and extended games, modern tool/tutorial research, complete IIS.
- Carried forward: all 19 sections of prior draft, including optional native desktop, transitional adapters, game tiers, Academy, existing project integrations and full native parity ambition.
- Proposed: `bw` CLI, `Herbertofury/Bethesda-Workshop` slug, dark workbench style and exact layouts, registry schema and first vertical slice. Keep these unless a proven in-scope improvement exists; actual repo and visibility must be resolved.
- Native implementation is distinct from external adapters, reference source inspection and runtime evidence. Pure Rust requirement remains intact; official tools may be optional external oracles.
- No upstream installation, actual game test or repository creation was requested for this handoff. No test claims about target product. Some imported YouTube URLs/date claims could not be reverified; preserve as leads.


## Revision 2 decisions

- Accepted user-requested outcomes: Unreal-like gorgeous mod-authoring studio, genuinely running installed/owned game, dock/undock/move/split game and external tools, accelerated startup and same-process direct drag/drop asset testing, native full CK and CKPE capabilities plus full original tool available normally/docked, Sims 4 equivalent and no Workshop dependency in distributed mods.
- Proposed architecture chosen for this draft: one universal Rust host with game-specific profiles and Bethesda lineage intact; no separate Sims repository unless user later decides. Proposed brand **Mod Workshop**, with Bethesda Workshop and Sims 4 Workshop profile names and `mw` universal CLI alias; not a claim of trademark/domain/repository availability or finalized name.
- Implementation choice: minimal target-native game glue only where required (especially Sims Python scripting), all feasible host logic pure Rust. No general claim of arbitrary live asset registration or OS-window hosting today; target per-class/runtime proof, smallest honest fallback until solved. Do not count fallback/wrapper as native parity.
- Prototype visual details, sample scenes/assets, status and timings are illustrative. Binding: real game viewport, full docking/detachment, direct asset placement, explicit capability and proof, reversible editing, standard release. Implementer may improve native layout and rendering; preserve useful actions and actual game behavior.
- Source evidence: original 54 requirements preserved; Nov 30 new public observations in runtime research, not runtime tests.

## Revision 3 — accepted consolidation

- Accepted: **Mod Workshop** name and canonical repository `Herbertofury/Mod-Workshop`; replace the two legacy product lanes only after parity, not source deletion. Reuse useful Sims4Foundry and Skyrim-Mod-Workbench technology, research and evidence rather than maintaining duplicate engines.
- Accepted: immutable full-quality asset library as a prime product feature; game-specific derivatives may be optimized, but never replace or degrade original source. Add standalone full-game authoring within the same repo and app; keep mod-first branding.
- Accepted: publish a beautiful actual GitHub Wiki. Preserve prior Wiki pages/history. Rust host remains binding; non-Rust references are test oracles, not production dependency.
- Implementation choice: begin with native content-addressed vault/profile/CLI, preserve all legacy sources as scoped oracles after source/rights review. The recovered Sims Alpha11 baseline is independently tested; native and live-game gates remain open. See migration recovery and baseline evidence reference.

## Revision 4 — canonical Noxviola browser ownership

- Accepted: Noxviola is the single shared Rust-based integrated browser technology owner across owned projects. Consumers may customize it, but upstream reusable changes/tests/learnings and consume verified updates back; avoid permanent duplicate browsers. Mod Workshop must integrate and contribute to Noxviola.
- Implementation choice: extend existing native session/Hermes source on a dedicated integration branch, pin the matching opt-in Workshop CLI host path, and retain working compatibility backends pending native acceptance. Preserve original projects and held PRs. Separate renderer embedding and true profile isolation remain open.
- Evidence: source and adoption checkpoints in `references/noxviola-consolidation.md`; source/CI proof does not imply actual installed runtime proof. Previous uncertainty over repository name and authorization was resolved by the explicit revision-3 owner decision, and the target repo has now been inspected and mutated. Prior real-game/CK/native gaps remain.

## 2026-11-30 — Revision 5 Asset Discovery

Owner accepts a flagship unified online asset discovery/acquisition workspace, full application creation and supported app modification in addition to mod/game authoring. Keep name Mod Workshop, native shared asset vault, Noxviola canonical browser and existing Athena provider/shared acquisition lane. User/agent paid purchase review, exact original source and rights, mature-rated content controls, no competing scraper, and complete source coverage ledger are binding. Initial public directory is research, not live adapters. 232 named sources plus 463 pinned upstream source records (including tools and overlaps); verify remaining leads and import full upstream feed. Default human-controlled checkout and manual refresh, no background monitoring. Full native app/real purchase/runtime evidence remains open. Private bookmark image stays in private IIS, not public GitHub.

## r006 decisions (2026-11-30)

- Accepted: one organized Project Compass, one canonical tool registry, Tool Lab, explicit competitive proof and Release Doctor, not additional repositories or redundant project plans. Preserve all original scope and source IDs.
- Accepted: use owner-selected SkyrimModToolkit as direct four-module comparator; current source observations are not runtime proof. Research candidates extend existing Bethesda/Sims/app/game lanes and native/shared owners.
- Design decision: P0/P1/P2 prioritize work, not superiority or automatic adoption. Source confirmation, license audit, build, runtime and measured improvement remain distinct. Keep on-demand refresh default.
- Exact r005 Rust CI and Wiki sync succeeded. r006 tool directory and prototype are research/checkpoint deliverables, not native competitor adoption or full studio release.

## R007 — Minecraft and Hytale expansion (2026-11-30)

Accepted owner scope: Minecraft (Java, Bedrock, server, loaders, mods and authoring) and Hytale creation are first-class profiles of the existing Mod Workshop; real dockable Blockbench, Blender and other external tools; shared block-game asset discovery with models, plugins, textures, maps and schematics reusable across targets as rights allow. Enderloom remains launcher/mod-manager and canonical Minecraft Dev Kit owner; reuse/extract interfaces and return general fixes, not duplicate or retire Enderloom. Stable and opt-in Hytale pre-release qualified separately. Preserve original asset bytes and full semantic layer coverage; source tags are discovery hints not per-item rights. Keep `polymart` ID with observed voxel.shop redirect and no fake Hytale Modrinth support. All prior R IDs retained; no actual game or third-party tool execution performed. Previous r006 source, Rust CI and Wiki sync succeeded.

- **2026-11-30 — R-0125–R-0132:** Replace Minecraft Mod Vault through useful native/shared integration, not wholesale archival. User explicitly wants to be able to delete it later. No repo deletion now. Keep separate project source at its canonical owner; preserve private data locally, source identity, exact observations and verified evidence.

## 2026-12-04 — Revision 9, universal web game lane

- Accepted owner scope: every owned web game embeds an enjoyable creator and user-switchable 2D/3D rendering; use PixiJS 3D immediately in development, beginning with INTA Free Roam, and continuously run Rust Anything, Fast Anything and Shrink Anything on eligible stack layers. Full-quality gameplay/art/features remain intact; lower fidelity is optional only.
- Implementation choices: stable shared simulation and scene state, adapters and fallbacks, native Rust host unchanged, TypeScript/WGSL target glue, measured WASM/worker/GPU candidates, immutable source assets and non-destructive derivatives, existing one Tool Lab/TestGrid/asset vault. True 2D genre mappings require deliberate game design. No independent browser or second product.
- 116 new TOOL rows and 5 existing identities refreshed/cross-referenced; exact source/release/license and benchmark gates remain. No runtime builds, installation, background automation or INTA modification in this documentation checkpoint. All prior R-IDs remain binding; new R-0133–R-0144 open.

## 2026-12-12 — Revision 10, library-first delivery

- **Release ordering.** R-0145 and R-0167 place an independently usable Unified Asset Library first. R-0032–R-0042, R-0052, R-0081–R-0082, R-0089 and R-0106 keep their original outcomes. Earlier first-slice schedules now describe the corresponding authoring lane. Release 2 covers advanced processing and Release 3 completes the full product. The qualification checks remain open until supported by the actual delivery.
- **Desktop.** R-0147 and R-0148 require a native Rust GPUI host and one black design system. Legacy HTML demonstrates interaction ideas. Browser-compatible glue and embedded game editing from R-0133–R-0144 are web game targets. Neither requires a desktop web shell.
- **Complete search.** R-0149 supersedes the rendering restriction in R-0105 to permit virtualized display and incremental loading. Keep every matching result reachable with stable identity, sorting, selection, error states and counts. A page, initial batch or visible window cannot stand in for the full result set.
- **Automation.** MCP, CLI, local API and SDK access are required for release one under R-0158. An optional assistant and project-specific tools use scoped operations. R-0159 adds direct CLI control of existing creative applications, supported editor launches and the configured updater. Keep external tools optional for operations with native equivalents.
- **Data ownership.** R-0146, R-0154 and R-0155 allow managed, linked and portable holdings outside the product. Never place individual machine settings in shared defaults. A content hash groups identical bytes. Listing, license, user identity, permission, provenance and project usage remain independent observations.
- **Upstream owners.** Use Noxviola for browsing and session identity, Athena for reusable provider and transfer work, Modding Knowledge for the shared domain and Enderloom for Minecraft-specific tooling. An API success does not qualify an interactive browser or account operation. Server and game acceptance still require genuine runtime proof.
- **Historical coverage.** R-0162 and R-0163 make INTA vehicle, world and pinball authoring explicit. R-0166 links existing issues #2 and #3. The [recovery record](PROJECT-COMPASS.md) preserves source dispositions and access gaps. Keep archived IDs and evidence immutable. The [implementation plan](EXECUTION-PLAN.json) is the active scheduling and coverage view.
