# Mod Workshop scene authoring

The native editor, CLI and browser target share one data model in `mw-scene`. A project records a versioned scene, stable node IDs, parent IDs, transforms, visibility, edit locks, per-node physics and color. Asset nodes carry a library receipt ID and an exact SHA-256. A scene has no machine-local paths, account data or edit history.

## Create and play

Use a fresh folder. The following PowerShell commands assume the deployed `mw.exe` is on your PATH. In a checkout use `target\debug\mw.exe` after `cargo build -p mw`.

```powershell
mw scene new harbor.json --name "Harbor Bells" --harbor
mw scene show harbor.json
mw scene validate harbor.json --play
mw scene play harbor.json --steps 90 --movement 1 0
mw scene web harbor.json HarborGame
node HarborGame/preview.mjs
```

Open the loopback URL printed by the optional preview script. Stop the preview with Ctrl+C. A static web host can serve the same folder with JavaScript and WebAssembly MIME types. Opening ES modules and fetching files directly over `file://` will generally fail in a browser.

Move with WASD or the arrow keys. Jump with Space before the raised platform to reach the third bell. R restarts, Escape pauses and F toggles full screen. Pause to save or replay a run on the same browser origin. Select 2D, Iso or 3D to change the camera without changing physics or progression. Edit map supports placement, dragging, transforms, snapping, parenting, visibility, locks, undo, redo, local saves and JSON export. A changed preview port creates a different browser origin, so export JSON to transfer a map.

## Use the library

```powershell
mw scene place harbor.json ASSET_ID --root "D:\Library" --at 0 0.5 1
mw scene add harbor.json group --name Props
mw scene set harbor.json 14 --parent 15 --keep-world --scale 0.7 0.7 0.7
mw scene duplicate harbor.json 14 --at 1 0 0
mw scene prefab harbor.json 15 Props.json
mw scene instantiate harbor.json Props.json --at 0 0 -2
mw scene undo harbor.json
mw scene redo harbor.json
mw scene validate harbor.json --play --assets --root "D:\Library"
mw scene plan harbor.json --root "D:\Library"
mw scene export harbor.json MapPackage --root "D:\Library"
mw scene export harbor.json PrivateProject --reference --root "D:\Library"
```

The node IDs in this example start immediately after the 13 template nodes. Follow `node_id` returned by each command in your own project. The CLI stores undo history in a digest-bound `.mw-history.json` sibling. Changes made by other editors invalidate that history. The map remains portable. A failed command batch leaves the scene unchanged. A `.mw-writing` sibling protects a save while it is in progress.

Both package and web export verify every referenced asset hash and apply redistribution checks to the complete selected set. The package contains `scene.json`, `assets.json`, scoped asset files, their declared dependencies and `CREDITS.txt`. Private references contain receipts and hashes only. Unsupported render formats can appear as box proxies. Imported GLB and raster assets use the corresponding PixiJS loaders where supported. Collision shapes include boxes, spheres, cylinders and capsules, with separate objective sensors and an upright player capsule. The default browser template provides its own procedural scenery.

See the [web editor guide](../crates/scene/web/README.md) for transform handles, authored clips and keyframes, terrain, NPC patrols, interactions, local drafts and recovery.

## Native and agent commands

`Scene::new`, `Scene::harbor` and `Scene::from_json` create authored documents. Use `Editor::new`, `Editor::apply_many`, `Editor::undo`, `Editor::redo` and `Editor::scene` to work on them. Pass one tagged command or a command array to `mw scene apply MAP COMMANDS.json`. A dash reads commands from stdin. For example, the following array becomes one undo step.

```json
[
  {"op":"add","kind":"box","name":"Marker","position":[2,1,0]},
  {"op":"body","id":1,"body":"fixed"},
  {"op":"color","id":1,"color":[80,166,132,255]}
]
```

That example assumes a newly created blank scene. Commands are defined in `crates/scene/src/edit.rs`. Positions use metres in a right-handed world with Y up. Rotations are XYZ Euler angles in degrees. Use `Scene::world_matrix` for hierarchies with shear and `Scene::world_transform` for representable translation, rotation and scale. Reparenting with world preservation fails if it would discard shear. The solver requires scale compatible with independent rigid bodies. Nested moving colliders report an error. Decorative children can follow moving bodies.

The first visible spawn by ID becomes the player. Each `Simulation::step` advances 1/60 s with a world-space X/Z input vector. A simulation is separate from the authored map. `snapshot` returns simulated local transforms. The browser uses a packed `Float32Array` with 28 values per record. Each record contains the scene-array index, effective visibility, local XYZ, XYZW quaternion, XYZ scale and a column-major 4×4 world matrix. Use the index to look up the full stable ID without reducing its precision. The initial layout includes every node. `motion` contains only moving branches and their visible descendants.

## Reproduce the checks

```powershell
cargo test -p mw-scene
cargo test -p mw scene::tests
.\crates\scene\web\build.ps1
$env:MW_WEB_SHA256=(Get-FileHash target/mw-scene-web/runtime.json -Algorithm SHA256).Hash
cargo build -p mw
target\debug\mw.exe scene new target/harbor.json --harbor --name "Harbor Bells"
target\debug\mw.exe scene web target/harbor.json target/HarborSite
node crates/scene/tests/web-smoke.mjs target/HarborSite
$env:MW_WEBGL='1'
node crates/scene/tests/web-smoke.mjs target/HarborSite
```

The build uses Node, npm, Rust 1.99.1 with the wasm32-unknown-unknown target, and wasm-bindgen 0.2.130. The Windows build script can obtain the pinned CLI archive from the [official wasm-bindgen release](https://github.com/wasm-bindgen/wasm-bindgen/releases/tag/0.2.130) and verify its SHA-256. The test launches isolated headless Chrome and accepts requests from the preview server only. Keep browser output under `target/mw-scene-tests`. Runtime notices are included in `THIRD-PARTY.txt`.

For distribution, deploy all 17 files in `target/mw-scene-web` in a sibling `mw-scene-web` directory next to the executable. An explicit `--runtime` takes precedence. The CLI verifies all 16 payload hashes against the version 2 manifest. A development build with no compile-time pin also understands version 1 packages. The optional build-time `MW_WEB_SHA256` pins the exact manifest. Recompute it deliberately after a runtime change.

[PixiJS 3D registration and supported package versions](https://pixijs.com/3d/guides/getting-started/installation) informed the pinned web target. [Rapier PhysicsWorld](https://docs.rs/rapier3d/0.36.1/rapier3d/pipeline/struct.PhysicsWorld.html) supplies native and WASM physics. The independent browser smoke exercised WebGPU and software WebGL through a win on tick 128, save/load, view changes, map editing and a portrait viewport. This covers one workstation. It does not certify real touch input, device loss, a clean-system install or cross-device performance.

For the authorized local INTA baseline only, `node crates/scene/tests/inta-baseline.mjs PATH_TO_FREE_ROAM_RUNTIME` reads the existing pinned runtime and validates requested files against its manifest before serving them in an isolated frame. The baseline checked startup, movement and the world map. The [local embedded host](../crates/scene/embed/README.md) connects a verified private test copy to the editor for live driving, scene inspection, placement and test drives. INTA's original Three.js game and vehicle simulation remain unchanged. The bridge has been tested locally on WebGPU and WebGL. Full rendering parity and production deployment remain unverified.
