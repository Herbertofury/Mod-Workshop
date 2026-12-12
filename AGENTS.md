# Mod Workshop implementation entrypoint

Canonical product: Herbertofury/Mod-Workshop. Read [spec/MASTER-SPEC.md](spec/MASTER-SPEC.md) in full, including every R-ID and acceptance condition. The complete immutable IIS r008 (including prototypes, evidence, execution ledger and all research) is backed up separately in the owner's Google Drive; do not infer implementation completion from the package. Read [spec/MIGRATION-BASELINE.md](spec/MIGRATION-BASELINE.md) and [spec/DECISIONS.md](spec/DECISIONS.md). Use the included full-scope execution contract and evidence-backed ledger from the full IIS archive; preserve every prior requirement.

One native Rust workspace, no competing production applications. Preserve exact original asset bytes and provenance; use separate validated target derivatives. Legacy Python/TypeScript oracles are not production dependencies. Never publish private vault data, proprietary game assets, user logs, or unreviewed legacy recovery workflows. Do not delete legacy repositories before proven parity and separate authorization. Native compilation, real game behavior, live Wiki and clean standalone/mod exports require actual evidence. Follow current repository instructions and avoid speculative scope reductions.

Build and test: cargo test --workspace; cargo clippy --workspace --all-targets; cargo run -p mw -- profiles. Current native code is an early asset-vault and profile foundation; conversion, live game embedding and the graphical studio remain open. Continue exact next tasks from the current checkpoint, not from a fresh speculative redesign.


## Verified command and closeout route

Use the workspace CLI, not desktop control, for requests it covers. For the shared browser, run `cargo run --locked -p mw --features noxviola-browser -- browser status --json`, then exercise [the private stdin round trip](docs/wiki/Noxviola-Browser.md) and its negative cases. Never infer an open browser, permission, web compatibility or successful login from a valid request. The default build must stay usable without a renderer. Keep the reviewed Noxviola commit in the manifest, lock and status response aligned. Check the actual matching release and capabilities before advancing it, with upstream disposition and fallback recorded.

Before handoff, run both `cargo test --locked --workspace` and `cargo test --locked --workspace --features noxviola-browser`; repeat `cargo clippy --locked --workspace --all-targets -- -D warnings` with the feature on too. Keep real host acceptance separate. Review [CLI-Anything routing](https://github.com/Herbertofury/Athena/blob/main/guidance/CLI_FIRST_EXECUTION.md) for missing operations. Use a scoped OhMyRust doctor or native Cargo for toolchain diagnosis, never a global installer. Use Hyperfine only for equivalent complete workloads; retain ordinary correctness tests.

For each release attach [Athena's exact-commit evidence](https://github.com/Herbertofury/Athena/blob/main/guidance/PRE_RELEASE_OPTIMIZATION.md): run applicable Fast Anything, Rust Anything, Shrink Anything and Google migration assessments; explain genuine non-applicability. Native Rust is not an excuse to skip shrink review. Reject incomplete or regressed outputs. Update `docs/wiki/`, exercise the changed walkthrough and compare the published Wiki commit and page with the source. Missing native or live proof stays open.

## Shared browser ownership

Noxviola is the sole browser-technology upstream. Follow its [canonical contract](https://github.com/Herbertofury/Noxviola/blob/main/docs/SHARED-BROWSER-TECHNOLOGY.md) and [Workshop browser integration](docs/wiki/Noxviola-Browser.md). No new standalone browser engine, fork or duplicated profile/download stack. Use pinned tested Noxviola source, upstream general improvements and sanitized tests, preserve host-specific customization and current features. The current opt-in process-host candidate is not the docked studio; continue real renderer integration after actual tests.

## Project Compass and competitive research

Read [Project Compass](spec/PROJECT-COMPASS.md) and [Tool Lab research](spec/COMPETITIVE-RESEARCH.md). The complete verified [r008 archive](https://drive.google.com/file/d/1RpORog81kSIJ4IPv5pUhMhy9hLg-Pv32/view) preserves every prior requirement and prototype. Use the existing stable R-ID execution ledger and TOOL-ID source registry; do not start another backlog or browser/scraper/engine repository. Every competitor must have exact source, license, matched workflow, output correctness and real runtime evidence before promotion. No automatic monitoring. Resume the earliest ready implementation gate and update the canonical state at material checkpoints. Research observations and passing CLI tests are not competitor benchmark proof.

## Minecraft and Hytale

Follow R-0115–R-0124 and [block-game research](spec/BLOCK-GAME-RESEARCH.md). Reuse Enderloom's pinned creation, Dev Kit, version/loader, conversion, launch, provider and runtime proof interfaces; do not create a second Minecraft launcher or independent browser/scraper/converter. Preserve full-quality masters. The native profile identities and source facets are implemented; actual game authoring, docking and runtime behavior remain open.

## Minecraft Mod Vault retirement

Read R-0125–R-0132, [MMV consolidation](spec/MMV-CONSOLIDATION.md), and the exact source-ref inventory. Reuse shared owners; native artifact identity, historical evidence, finite test process and private import contract are first slices, not parity. Do not copy the old app, vendor tree, private workbook or obsolete staging. Resolve every independent project and held PR using actual ancestry, rights, source and runtime evidence. Never delete the legacy repo or certify retirement with open gates.

## Universal web games — required web lane

Read R-0133–R-0144 and [Game Development](docs/wiki/Game-Development.md). PixiJS 3D is the immediate owner-selected web target; baseline real INTA Free Roam first, retain working fallback until beta qualification, keep one authoritative world across rendering modes and provide a fun embedded map editor in every web game. Continuous Rust Anything, Fast Anything and Shrink Anything review is required, with browser-compatible Rust/WASM only where measured and verified. Preserve quality, feature coverage, immutable source assets, saves, original maps, optional runtime paths and existing native scope. Use existing Tool Lab, Asset Discovery, TestGrid and evidence ledger; do not create new parallel apps/backlogs or auto-delete uncertain files. Work in dependency order and mark checks only after actual proof.
