# Original game development

The `standalone` profile extends the same asset vault, editor, scenes, workflow graph and build system to original games. Compare current Rust engines and renderer stacks, adopt the best verified components, and share the core rather than building a separate editor. Require scene/prefab serialization, transforms, lighting, PBR, terrain, animation, collision/physics, UI, audio, scripting, input, navigation, gameplay systems, profiling and packaging. A shipped standalone game must run without Mod Workshop installed. No proprietary game assets may be exported into an original game unless distribution rights explicitly allow it. This is a roadmap requirement, not current runtime support.


## Web game creation — accepted direction, December 4, 2026

**Every web game ships with a beautiful built-in creator and meaningful alternative 2D/3D perspectives.** Native Rust studio remains the shared authoring host; standalone web games embed only the compatible player/editor runtime and may be played and edited without Mod Workshop installed. PixiJS 3D is the immediate preferred rendering target, beginning with INTA Free Roam. It was announced in open beta November 12; qualify exact packages and preserve the current working renderer until the new path passes. No current game runtime, integration or performance results are claimed.

[Master requirements R-0133–R-0144](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/MASTER-SPEC.md#revision-9--owner-approved-universal-web-game-creation-and-performance-2026-12-04) · [Execution index](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/EXECUTION-INDEX.json) · [Tool Lab](Tool-Lab) · [Asset Discovery](Asset-Discovery) · [Asset Library](Asset-Library) · [Release Doctor](Release-Doctor) · [INTA](https://github.com/Herbertofury/INTA) · [Engineering Atlas](https://github.com/Herbertofury/Engineering-Atlas)

### Roadmap (canonical checks live in MASTER-SPEC, not a second backlog)

| Requirement | Goal | Priority | Status |
|---|---|---|---|
| R-0133 | Universal web game product contract and first vertical slice | P0 | Open — 3 acceptance checks |
| R-0134 | Shared simulation, renderer adapters and seamless dimension switching | P0 | Open — 3 acceptance checks |
| R-0135 | Delightful embedded Creative Mode and precise Advanced Mode | P0 | Open — 3 acceptance checks |
| R-0136 | World building, terrain, prefabs and gameplay authoring | P1 | Open — 3 acceptance checks |
| R-0137 | Immutable Asset Factory and multi-representation exports | P0 | Open — 3 acceptance checks |
| R-0138 | Mandatory Rust Anything / Fast Anything / Shrink Anything optimization loop | P0 | Open — 3 acceptance checks |
| R-0139 | High-performance web runtime, physics and worker architecture | P1 | Open — 3 acceptance checks |
| R-0140 | Rendering, loading, build and runtime quality optimization | P1 | Open — 3 acceptance checks |
| R-0141 | Performance Center and quality-preserving adaptive modes | P1 | Open — 3 acceptance checks |
| R-0142 | Local-first projects, secure Workshop community and collaboration | P1 | Open — 3 acceptance checks |
| R-0143 | Agent skills, browser testing and AI-assisted creation | P1 | Open — 3 acceptance checks |
| R-0144 | Continuous Tool Lab, Engineering Atlas and release evidence | P0 | Open — 3 acceptance checks |

**First vertical slice:** baseline actual INTA Free Roam → pinned PixiJS 3D proof with fallback → one shared scene/save and 2D/3D switch → fun in-world drag/drop, transforms, undo, save/reload and playtest → browser traces and visual/behavior equivalence → extract reusable integration template. Keep all previously accepted native/modding work. P0s can proceed in parallel with existing authorized work where dependencies permit.

### Procedural prop pilot

[Sculta asset pilot (TOOL-543)](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/SCULTA-ASSET-PILOT.md): independently imported a repeatable static GLB with correct scale and UVs. Candidate authoring helper, not a runtime or Bethesda exporter.

### Technology research links

The canonical registry owns tool status, comparison plans and evidence; this is a readable source-link index for the web cohort, not a second machine-readable registry. All links were gathered from the prior research; a subset of primary pages was reopened today. Source confirmed means a page was observed, not that an implementation, exact latest version, license or benchmark has been qualified. Never invent a release or adopt an unverified repo automatically.

| Tool ID | Primary link | Layer | Priority | Compare / use | Evidence |
|---|---|---|---|---|---|
| TOOL-427 | [PixiJS 3D](https://pixijs.com/3d) | Rendering | P0 | Unified stage, View3D, batching, GPU culling, Sprite3D and camera APIs; November 12 open beta, pin package and test actual fallback | Primary source observed |
| TOOL-428 | [PixiJS](https://pixijs.com/) | Rendering | P0 | 2D renderer and shared 2D/3D asset/UI ecosystem | Lead; verify |
| TOOL-429 | [PixiJS 3D announcement](https://pixijs.com/blog/pixi-3d-open-beta) | Rendering | P0 | Primary dated beta announcement and comparison context | Primary source observed |
| TOOL-430 | [PixiJS 3D performance guide](https://pixijs.com/3d/guides/concepts/performance) | Rendering | P1 | Batching, shared geometry, shadow refresh and shader overhead | Lead; verify |
| TOOL-431 | [PixiJS versions](https://pixijs.com/versions) | Rendering | P1 | Resolve current stable and beta version and release pins | Lead; verify |
| TOOL-432 | [PixiJS 3D quick start](https://pixijs.com/3d/guides/getting-started/quick-start) | Rendering | P0 | Feature detection and runtime setup | Lead; verify |
| TOOL-433 | [PixiJS AssetPack](https://pixijs.io/assetpack/) | Assets | P1 | Build optimized sprites, textures and manifests | Lead; verify |
| TOOL-434 | [PixiJS DevTools](https://pixijs.io/devtools/) | Profiling | P1 | Inspect scene tree and render metrics | Lead; verify |
| TOOL-435 | [PixiJS skills](https://github.com/pixijs/pixijs-skills) | Agent skills | P0 | Official engine-specific authoring and optimization guidance; resolve exact source | Lead; verify |
| TOOL-436 | [PlayCanvas Editor](https://github.com/playcanvas/editor) | Editor | P0 | Compare asset gallery, scene management, inspector, collaboration and live edits | Lead; verify |
| TOOL-437 | [PlayCanvas Engine](https://github.com/playcanvas/engine) | Rendering | P1 | WebGPU performance and fallback challenger | Lead; verify |
| TOOL-438 | [PlayCanvas Editor MCP](https://developer.playcanvas.com/user-manual/editor/) | Agent skills | P1 | Scene control and editor API; verify actual MCP provider | Lead; verify |
| TOOL-439 | [Monster Mash terrain editor](https://github.com/07prajwal2000/terrain-editor) | Editor | P0 | Actual browser driving game/editor: terrain, roads, cities, nature, vehicles, export | Primary source observed |
| TOOL-440 | [Three.js](https://github.com/mrdoob/three.js) | Rendering | P0 | Existing-game compatibility and performance comparison | Lead; verify |
| TOOL-441 | [Three.js Editor](https://threejs.org/editor/) | Editor | P1 | Gizmos, scene serialization, inspector, editor commands | Lead; verify |
| TOOL-442 | [Three.js TransformControls](https://threejs.org/docs/#examples/en/controls/TransformControls) | Editor | P1 | Placement handles, transforms, snapping | Lead; verify |
| TOOL-443 | [3D Map Creator](https://github.com/danielsapps2/3dmap-creator) | Editor | P1 | Terrain, local GLB, scattering and gameplay markers | Lead; verify |
| TOOL-444 | [Vortex Studio](https://github.com/N7z/vortex-studio) | Editor | P1 | Investigate collaborative map editing and Rapier | Lead; verify |
| TOOL-445 | [Rumpus Engine](https://www.rumpusengine.com/) | Editor | P1 | Approachable creation, instant playtesting, sharing | Lead; verify |
| TOOL-446 | [Three Studio](https://github.com/three-studio/three-studio) | Editor | P2 | Scene/runtime behavior and standalone export prototype | Lead; verify |
| TOOL-447 | [Mortar Engine](https://www.ctx.gg/) | Editor | P2 | Resolve current engine identity and collaborative community map reference | Lead; verify |
| TOOL-448 | [LDtk](https://ldtk.io/) | Editor | P1 | Intelligent 2D entity/layer workflows | Lead; verify |
| TOOL-449 | [Tiled](https://www.mapeditor.org/) | Editor | P1 | Tile rules, terrain transitions and infinite maps | Lead; verify |
| TOOL-450 | [Phaser Editor](https://phaser.io/editor) | Editor | P1 | 2D scene authoring and agent workflows | Lead; verify |
| TOOL-451 | [Phaser](https://phaser.io/) | Rendering | P1 | 2D full-game runtime comparison | Lead; verify |
| TOOL-452 | [Needle Engine](https://github.com/needle-tools/needle-engine-support) | Assets | P1 | Blender/Unity-to-web workflow and optimized export | Lead; verify |
| TOOL-453 | [HTML5 Game Editor](https://github.com/andvolodko/html5-game-editor) | Editor | P2 | Multiple-game shared architecture reference | Lead; verify |
| TOOL-454 | [Babylon.js](https://github.com/BabylonJS/Babylon.js) | Rendering | P1 | Inspector, PBR, render graph, advanced renderer fallback | Lead; verify |
| TOOL-455 | [Awaken](https://docs.awaken3d.dev/) | Editor | P1 | Browser-native editor, playtesting and standalone exports | Lead; verify |
| TOOL-456 | [GameTools](https://www.eggametools.com/) | Editor | P2 | Sprite, tile, audio and shader tooling lead | Lead; verify |
| TOOL-457 | [PCUI](https://github.com/playcanvas/pcui) | Editor | P1 | Editor widgets and property panels | Lead; verify |
| TOOL-458 | [PlayCanvas Observer](https://github.com/playcanvas/observer) | Editor | P1 | Observable state and editing events | Lead; verify |
| TOOL-459 | [Dockview](https://github.com/dockview/dockview) | Editor | P1 | Dockable/resizable panels | Lead; verify |
| TOOL-460 | [dnd kit](https://dndkit.com/) | Editor | P1 | Accessible drag-drop library | Lead; verify |
| TOOL-461 | [Drei](https://github.com/pmndrs/drei) | Editor | P2 | Three/R3F helper reference, not Pixi dependency by default | Lead; verify |
| TOOL-462 | [Leva](https://github.com/pmndrs/leva) | Editor | P2 | Live inspector reference | Lead; verify |
| TOOL-463 | [Theatre.js](https://github.com/theatre-js/theatre) | Editor | P1 | Animation timeline and cinematic controls | Lead; verify |
| TOOL-464 | [three-mesh-bvh](https://github.com/gkjohnson/three-mesh-bvh) | Spatial | P1 | BVH raycasting/selection comparator | Lead; verify |
| TOOL-465 | [Manifold](https://github.com/elalish/manifold) | Geometry | P1 | Robust boolean geometry | Lead; verify |
| TOOL-466 | [three-bvh-csg](https://github.com/gkjohnson/three-bvh-csg) | Geometry | P2 | Experimental live CSG comparator | Lead; verify |
| TOOL-467 | [Recast Navigation JS](https://github.com/isaac-mason/recast-navigation-js) | Navigation | P1 | WASM tiled navmesh and crowd simulation | Lead; verify |
| TOOL-468 | [Navcat](https://github.com/isaac-mason/navcat) | Navigation | P1 | JS navigation generation and dynamic updates | Lead; verify |
| TOOL-469 | [Rerecast](https://github.com/janhohenheim/rerecast) | Navigation | P1 | Rust navigation mesh challenger | Lead; verify |
| TOOL-470 | [Yuka](https://github.com/Mugen87/yuka) | Simulation | P1 | AI steering and behavior | Lead; verify |
| TOOL-471 | [bitECS](https://github.com/NateTheGreatt/bitECS) | Simulation | P1 | Data-oriented entity storage | Lead; verify |
| TOOL-472 | [Koota](https://github.com/pmndrs/koota) | Simulation | P1 | ECS comparator | Lead; verify |
| TOOL-178 | [Bevy ECS](https://github.com/bevyengine/bevy) | Simulation | P1 | Rust ECS and native runtime research; reuse existing Bevy records | Lead; verify |
| TOOL-085 | [Rapier](https://github.com/dimforge/rapier) | Physics | P0 | Owner-selected Rust 2D/3D physics and current browser bindings | Primary source observed |
| TOOL-473 | [JoltPhysics.js](https://github.com/jrouwe/JoltPhysics.js) | Physics | P1 | WASM/SIMD 3D physics challenger | Lead; verify |
| TOOL-474 | [Box2D](https://github.com/erincatto/box2d/releases) | Physics | P1 | Native 2D engine and browser port qualification | Lead; verify |
| TOOL-475 | [Web Engine for Enhanced Dynamics](https://github.com/brotochola/Web-Engine-for-Enhanced-Dynamics) | Simulation | P1 | Worker architecture, typed arrays, ECS, spatial partitioning; reported benchmark not reproduced | Primary source observed |
| TOOL-476 | [Colyseus](https://docs.colyseus.io/) | Multiplayer | P1 | Authoritative rooms and synchronization; verify prediction/rollback architecture separately | Lead; verify |
| TOOL-477 | [Net Forge](https://github.com/netnetdev/net-forge) | Multiplayer | P2 | Shared simulation and bot playtesting reference | Lead; verify |
| TOOL-478 | [Yjs](https://github.com/yjs/yjs) | Collaboration | P1 | CRDT editing and offline changes | Lead; verify |
| TOOL-479 | [React Flow](https://reactflow.dev/) | Editor | P1 | Visual gameplay graphs | Lead; verify |
| TOOL-480 | [TanStack Virtual](https://tanstack.com/virtual/latest) | Editor | P1 | Large virtualized galleries | Lead; verify |
| TOOL-481 | [Zod](https://zod.dev/) | Validation | P1 | Versioned schema validation | Lead; verify |
| TOOL-482 | [fflate](https://github.com/101arrowz/fflate) | Storage | P1 | Compressed map bundles and streaming ZIP validation | Lead; verify |
| TOOL-483 | [Dexie.js](https://dexie.org/) | Storage | P1 | IndexedDB project metadata | Lead; verify |
| TOOL-484 | [OPFS](https://developer.mozilla.org/en-US/docs/Web/API/File_System_API/Origin_private_file_system) | Storage | P1 | Local-first asset storage and crash recovery | Lead; verify |
| TOOL-485 | [Rust Anything](https://github.com/erkamyaman/rust-anything) | Optimization | P0 | Owner-mandated incremental Rust migration and behavioral equivalence | Primary source observed |
| TOOL-486 | [Rust Anything bridge documentation](https://rustanything.ai/docs/concepts/bridge) | Optimization | P0 | Investigate WASM/wasm-bindgen bridge versus native bindings | Lead; verify |
| TOOL-487 | [Fast Anything](https://github.com/EL4CTEO/fast-anything) | Optimization | P0 | Owner-mandated profiling and selective acceleration | Primary source observed |
| TOOL-488 | [Shrink Anything](https://github.com/EL4CTEO/shrink-anything) | Optimization | P0 | Owner-mandated guarded size/dead-code reduction; no blind deletion | Primary source observed |
| TOOL-489 | [Anything Anything](https://github.com/EL4CTEO/anything-anything) | Optimization | P1 | Scaffold targeted optimization workflows in shared Performance Lab | Primary source observed |
| TOOL-490 | [wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen) | WASM | P0 | Rust-browser interop and bridge cost | Lead; verify |
| TOOL-491 | [wasm-pack](https://github.com/wasm-bindgen/wasm-pack) | WASM | P1 | Browser package builds | Lead; verify |
| TOOL-492 | [Binaryen](https://github.com/WebAssembly/binaryen) | WASM | P0 | WASM speed and size variants | Lead; verify |
| TOOL-493 | [Twiggy](https://github.com/rustwasm/twiggy) | WASM | P1 | Binary size attribution | Lead; verify |
| TOOL-494 | [wasm-tools](https://github.com/bytecodealliance/wasm-tools) | WASM | P1 | Binary validation and inspection | Lead; verify |
| TOOL-495 | [wasm-bindgen-rayon](https://github.com/RReverser/wasm-bindgen-rayon) | WASM | P1 | Browser Rust thread pool with isolation fallback | Lead; verify |
| TOOL-496 | [wasm-feature-detect](https://github.com/GoogleChromeLabs/wasm-feature-detect) | WASM | P1 | Detect actual supported WASM capabilities | Lead; verify |
| TOOL-497 | [Criterion.rs](https://github.com/bheisler/criterion.rs) | Testing | P1 | Repeatable Rust microbenchmarks | Lead; verify |
| TOOL-498 | [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) | Testing | P1 | Fuzz import, decode and serialization | Lead; verify |
| TOOL-499 | [Proptest](https://github.com/proptest-rs/proptest) | Testing | P1 | Rust property checks | Lead; verify |
| TOOL-500 | [cargo-bloat](https://github.com/RazrFalcon/cargo-bloat) | Optimization | P1 | Native binary size analysis | Lead; verify |
| TOOL-501 | [cargo-machete](https://github.com/bnjbvr/cargo-machete) | Optimization | P1 | Review unused Rust dependencies | Lead; verify |
| TOOL-502 | [sccache](https://github.com/mozilla/sccache) | Build | P1 | Bounded shared compilation cache | Lead; verify |
| TOOL-078 | [meshoptimizer](https://github.com/zeux/meshoptimizer) | Assets | P0 | Mesh optimization, meshopt codecs and gltfpack; qualify lossless vs lossy | Primary source observed |
| TOOL-503 | [glTF Transform](https://github.com/donmccurdy/glTF-Transform) | Assets | P0 | Automated glTF preparation preserving originals | Lead; verify |
| TOOL-504 | [Basis Universal](https://github.com/BinomialLLC/basis_universal) | Assets | P1 | GPU texture compression and format transcoding | Lead; verify |
| TOOL-505 | [KTX Software](https://github.com/KhronosGroup/KTX-Software) | Assets | P1 | Texture pipelines and KTX2 validation | Lead; verify |
| TOOL-506 | [glTF Validator](https://github.com/KhronosGroup/glTF-Validator) | Assets | P1 | Import and optimized asset validation | Lead; verify |
| TOOL-507 | [3D Tiles Renderer](https://github.com/NASA-AMMOS/3DTilesRendererJS) | Rendering | P1 | Stream very large worlds | Lead; verify |
| TOOL-073 | [Blender](https://www.blender.org/) | Assets | P0 | Headless asset transformations, rig, bake and sprite rendering; preserve master | Lead; verify |
| TOOL-508 | [Blender Agent Skills](https://github.com/EL4CTEO/blender-skills) | Agent skills | P0 | Upstream 28-skill workflow catalog; audit source and run actual Blender fixtures | Primary source observed |
| TOOL-509 | [OxiPNG](https://github.com/shssoichiro/oxipng) | Assets | P1 | Lossless PNG size reduction | Lead; verify |
| TOOL-510 | [Squoosh](https://github.com/GoogleChromeLabs/squoosh) | Assets | P2 | Image codec comparisons | Lead; verify |
| TOOL-511 | [Free Texture Packer](https://github.com/odrick/free-tex-packer) | Assets | P1 | Sprite atlas output | Lead; verify |
| TOOL-512 | [LibreSprite](https://github.com/LibreSprite/LibreSprite) | Assets | P1 | Pixel art and sprite animation | Lead; verify |
| TOOL-513 | [Krita](https://krita.org/) | Assets | P1 | Hand-authored textures and sprites | Lead; verify |
| TOOL-514 | [LibreTerrain](https://libreterrain.org/docs/) | Editor | P1 | Procedural terrain node graph; check implementation and license | Lead; verify |
| TOOL-515 | [SuperSplat](https://github.com/playcanvas/supersplat) | Assets | P1 | Gaussian splat authoring and photorealistic worlds | Lead; verify |
| TOOL-516 | [SplatTransform](https://github.com/playcanvas/splat-transform) | Assets | P1 | Splat processing and compression | Lead; verify |
| TOOL-517 | [Vite](https://vite.dev/) | Build | P0 | Target-runtime build pipeline; verify current release | Lead; verify |
| TOOL-518 | [Vite 8 announcement](https://vite.dev/blog/announcing-vite8) | Build | P1 | Dated Rolldown integration reference | Lead; verify |
| TOOL-519 | [Rolldown](https://github.com/rolldown/rolldown) | Build | P1 | Rust bundler and tree shaking | Lead; verify |
| TOOL-520 | [Oxc](https://github.com/oxc-project/oxc) | Build | P1 | Rust JS/TS tooling | Lead; verify |
| TOOL-521 | [Biome](https://github.com/biomejs/biome) | Build | P1 | Formatting and linting | Lead; verify |
| TOOL-522 | [Lightning CSS](https://github.com/parcel-bundler/lightningcss) | Build | P1 | CSS transforms and size | Lead; verify |
| TOOL-523 | [Knip](https://github.com/webpro-nl/knip) | Optimization | P1 | Dead dependency and code candidate review | Lead; verify |
| TOOL-308 | [Renovate](https://github.com/renovatebot/renovate) | Build | P1 | Candidate dependency updates, not blind merging | Lead; verify |
| TOOL-524 | [Playwright](https://github.com/microsoft/playwright) | Testing | P0 | Real browser replay, visual and interaction tests | Lead; verify |
| TOOL-525 | [fast-check](https://github.com/dubzzz/fast-check) | Testing | P1 | Property-based TS checks | Lead; verify |
| TOOL-526 | [Chrome DevTools MCP](https://github.com/chromeDevTools/chrome-devtools-mcp) | Profiling | P0 | Agent-visible real browser performance traces | Lead; verify |
| TOOL-527 | [WebGPU Inspector](https://chromewebstore.google.com/detail/webgpu-inspector/holcbbnljhkpkjkhgkagjkhhpeochfal) | Profiling | P1 | GPU frame capture and shader diagnostics | Lead; verify |
| TOOL-528 | [Spector.js](https://github.com/BabylonJS/Spector.js) | Profiling | P1 | WebGL capture | Lead; verify |
| TOOL-529 | [WebGPU news](https://developer.chrome.com/docs/web-platform/webgpu/news) | Rendering | P1 | Monitor new GPU capabilities and compatibility | Lead; verify |
| TOOL-530 | [Cross-origin isolation guide](https://developer.chrome.com/docs/modern-web-guidance/guides/security/security) | WASM | P1 | Host isolation and fallback qualification | Lead; verify |
| TOOL-531 | [WebGPU Engine Bench](https://endel.github.io/webgpu-webgl-benchmarks/) | Profiling | P1 | Synthetic workload comparison; rerun locally and do not generalize | Lead; verify |
| TOOL-532 | [WASM benchmark suite](https://bench.nickb.dev/build/) | Profiling | P2 | Compare SIMD and optimization variants | Lead; verify |
| TOOL-533 | [NVIDIA FLIP](https://github.com/NVlabs/flip) | Testing | P0 | Perceptual image comparison | Lead; verify |
| TOOL-534 | [Pixelmatch](https://github.com/mapbox/pixelmatch) | Testing | P1 | Exact and tolerance-based screenshot diffs | Lead; verify |
| TOOL-535 | [Awesome Gamedev Agent Skills](https://github.com/gamedev-skills/awesome-gamedev-agent-skills) | Agent skills | P1 | Cross-engine skills discovery and provenance | Lead; verify |
| TOOL-536 | [GameSkill](https://gameskill.dev/engines/web) | Agent skills | P1 | Web engine recipes; validate exact source | Lead; verify |
| TOOL-537 | [Phaser AE](https://phaser.io/) | Agent skills | P2 | Agent-oriented Phaser workflow, resolve product separately | Lead; verify |
| TOOL-538 | [Web Game Dev](https://www.webgamedev.com/) | Research | P2 | Web game development ecosystem | Lead; verify |
| TOOL-539 | [Free Game Dev Assets](https://github.com/TMHSDigital/Free-Game-Dev-Assets) | Asset discovery | P1 | Searchable catalog with source-dated license metadata, JSON/CSV and MCP; reconcile Asset Discovery | Primary source observed |
| TOOL-540 | [CC0 Asset Index](https://github.com/Jpalmer95/cc0-asset-index) | Asset discovery | P1 | Agent-searchable asset index; validate per asset | Lead; verify |
| TOOL-541 | [Asset Index dataset](https://huggingface.co/datasets/codepawl/asset-index) | Asset discovery | P2 | Search dataset provenance and license per source | Lead; verify |
| TOOL-542 | [Poly Haven API](https://polyhaven.com/our-api) | Asset discovery | P1 | Review current API terms and source IDs; use shared acquisition | Lead; verify |

### Asset discovery and design references

Use the existing Asset Discovery source directory and shared acquisition lanes. Search and reconcile sources rather than duplicating catalogs, download on demand and inspect per-item redistribution terms. Helpful sources: [Kenney](https://kenney.nl/assets), [Quaternius](https://quaternius.com/), [KayKit](https://kaylousberg.itch.io/), [Poly Pizza](https://poly.pizza/), [Poly Haven](https://polyhaven.com/), [ambientCG](https://ambientcg.com/), [OpenGameArt](https://opengameart.org/), [3D Valley](https://3dvalley.com/library), [itch.io](https://itch.io/game-assets/free), [Freesound](https://freesound.org/). Preserve original asset master and source/provenance; generate representation derivatives only as required. Verify current licensing even when an index claims CC0.

Editor UX inspiration: Halo Forge (in-world editing and snap), Fortnite Creative (approachability), Garry's Mod (physics play), Far Cry Map Editor (terrain), Trackmania (track building), Cities: Skylines (roads/zoning), Planet Coaster (splines/modular construction), Minecraft WorldEdit (brushes/selections), Roblox Studio (extensibility), Portal 2 Puzzle Maker (logical placement), Dreams and LittleBigPlanet (creative play), Tony Hawk Create-a-Park (fast modular editing), Super Mario Maker (2D levels), The Sims Build Mode (contextual tools), Terraria/TEdit (2D worlds), Steam Workshop (discover/share/remix). These are design comparisons, not rights to copy game content.

### Performance Lab operating cadence

Profile → research → propose → optimize → benchmark → verify visual, audio, feature, behavior, save and map fidelity → adopt/reject → share. Mandatory Rust Anything, Fast Anything and Shrink Anything review; use Anything Anything to scaffold bounded specialized checks, not duplicate repos. On builds check bundle/assets, on PRs test behavior and performance; daily active-development profile and shrink review, weekly frontier source refresh and benchmark, every release real-device verification. No background task or automatic update is deployed by this documentation change. Keep original assets and current full-quality baseline. Deliberate visual reductions only as opt-in settings. Proposed goals 60 FPS on specified desktop targets, 120+ where feasible, 16.67 ms frame budget, near-instant mode switch/placement and no unnecessary editor overhead; measure against actual hardware, never claim results from synthetic upstream tests.

Primary sources re-opened 2026-12-04 include PixiJS official announcement/site; Rust Anything, Fast Anything, Shrink Anything, Anything Anything, Rapier, meshoptimizer, Monster Mash, Web Engine for Enhanced Dynamics, Blender Agent Skills and Free Game Dev Assets upstream pages. All other entries remain research leads pending exact source/release and license validation.
