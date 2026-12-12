# Editing an exported map

Open a map exported by the [scene CLI](../../../docs/scene-sdk.md) through the local preview host. Choose **Edit map** in the game. **Play** starts a new run from the current document. In the [private driving adapter](../embed/README.md), the equivalent controls are **Build** and **Test drive**.

## Place and arrange

Choose a primitive, a packaged asset or a local file. Drag a palette item onto the playfield to choose its position. **Snap drops and drags to surfaces** casts down through the snapped pivot to the highest visible terrain, box or asset proxy. It uses the actual orientation and declared box, sphere, capsule or cylinder, including decorative objects. Group drags exclude the moving branch and use its lowest visible solid child. The ground plane or zero elevation is the fallback when no object is hit. The tool samples one point and uses authored bounds. Detailed mesh contact, slope alignment and full support across a wide footprint still need inspection.

| Operation | Controls |
| --- | --- |
| Move, rotate or scale | Select the object and press W, E or R while editing. Drag a colored handle. Red is X, green is Y and blue is Z. |
| Precision | Enter metres and degrees in the inspector. Choose **Local** for translation along the object's axes. With Rotate, hold Alt while dragging for unsnapped angles. |
| Camera | Use the wheel or **Fit**, focus the current object, middle-drag to pan or right-drag to orbit in 3D. |
| Several objects | Shift-click objects. **Align** matches pivots to the last selection. **Distribute** spaces pivots evenly. **Equal gaps** spaces the authored bounds of differently sized objects. Select a branch or its children separately when aligning. |
| Reuse | Ctrl+C copies the current subtree. Ctrl+V pastes a prefab with fresh IDs. Ctrl+D duplicates. Cmd also works on macOS. |
| Hierarchy | The selection menu shows parents first, indentation and inherited locks or visibility. Use **Advanced** to parent a node, change physics or lock and hide a branch. **Group** keeps selected subtrees together. **Ungroup and keep children** dissolves plain groups while retaining child poses and animation. Keep generated terrain and animated groups intact. |
| History | Ctrl+Z undoes the last committed command. Ctrl+Y or Ctrl+Shift+Z redoes. A drag, grouped operation or terrain stroke commits once. |

### Native and embedded controls

The same commands work through `Editor::apply`, `mw scene apply` and the WASM `SceneEditor.apply` method. The scene schema stays at 1. The editor transaction commits only after validating every change. Older runtimes can read the saved scene data but need an update to understand these commands.

| Rust interface | Behavior |
| --- | --- |
| `Scene::layout()` | Returns parent-first rows with source indices, inherited flags, world centers and axis-aligned sizes. Use each index only with its originating snapshot. The equivalent browser method is `hierarchy()`. |
| `Scene::surface_at([x, z])` | Returns an optional surface ID, height and world normal. The implicit ground uses a null ID. |
| `Scene::placement_transform(placement)` | Previews the local transform without allocating an object ID. |
| `Editor::place_at(name, asset_id, sha256, placement)` | Places a pinned asset in world coordinates. The caller must obtain a verified receipt. `Placement::default()` uses a 0.25 m grid, surface support, unit scale and fixed physics. Set grid to zero for free placement. |
| `Editor::relocate(id, [x, z], grid, surface)` | Moves a branch and its authored path. With surface disabled, the old world elevation is retained. |
| `Editor::group(ids, name)` and `Editor::ungroup(id)` | Preserve world transforms and convert animation keys. Unrepresentable shears, locked branches and detachments from moving ancestors are rejected. |
| `Editor::arrange(ids, axis, operation)` | Align, distribute or equalize gaps across one world axis. Each operation is a single undo step. |

For example, moving an existing node before grouping it with a sibling is a single transaction when submitted as a batch.

```json
[
  {"op":"relocate","id":4,"xz":[5,3],"grid":0.25,"surface":true},
  {"op":"group","ids":[4,7],"name":"Courtyard"}
]
```

### Work with a model

For a portable project, import the model into the Unified Asset Library and place the authorized library item in the map before packaging. Export checks the receipt and pinned hash. The runtime verifies file identity and restricts model dependencies to the same declared bundle. Choose a self-contained GLB with standard web images when possible. Draco models need an offline conversion first. The player also accepts ordinary glTF bundles, compatible VRM geometry and PNG, JPEG or WebP assets. Unsupported features can appear as a labeled box. A VRM file is displayed as a glTF model. Avatar expressions and humanoid retargeting do not run automatically.

For a quick preview, drag a GLB, VRM or raster file directly onto the map, or use **Open local model or image**. The browser keeps up to 64 temporary sources and 96 MiB in this tab, with a 32 MiB limit per file. Local files use a temporary content digest. Saving JSON preserves references only. Reopen the matching file after a reload to reconnect it. A released package requires a proper library item with provenance and permission. Never distribute private previews as licensed assets.

**Surface and effects** offers tint, glow, opacity, roughness, metallic response, a particle emitter and collider shape. Changing one imported instance preserves its shared source and texture. A Light node exposes intensity and range. The first 128 emitters are previewed. Collision choices are box, sphere, cylinder and capsule. Their dimensions come from the enclosing transform. The fixed-step player uses its own upright capsule.

### Animation

1. Select a model, open **Animation** and pick a source clip. Inspect the available material, image, rig and clip counts. Set playback rate, starting offset and repeat behavior. A negative rate plays backwards.
2. Scrub a frame or choose **Preview**. A second of simulation has 60 frames. Preview stops when you close the animation panel. **Return to base pose** leaves the authored keys intact.
3. To add an object path, choose frame 0 and **Set key**. Enable **Record transform changes**, select a later frame and change a position, angle or scale. The selected curve controls interpolation. Rotation follows the shortest quaternion arc.
4. Use **Play** to test the animation in 2D, isometric or 3D view. Imported clips move the source model or rig. Object paths move scene nodes, children and attached fixed colliders. A keyed object uses a kinematic body. Scale must remain constant on colliders. Select decorative physics to animate scale.

## Build a traversable area

Open **Terrain and tilemaps**. Choose Tiles, Terraces, Island or Maze, then set seed, size and relief before choosing **Build at view center**. A grid supports 1–31 rows and columns. Maze dimensions must be odd and at least five. Each generation is an editable group with the original recipe. Raise, lower or flatten a brush around any selected terrain cell. Locked cells retain their height. Start with an empty map to avoid covering an existing objective or spawn.

Place an **NPC** or **Enemy** at the scene root. Under **Patrol route**, choose the grid, first and last tile, speed and permitted step height. **Build patrol** triangulates the grid's walkable top faces, connects complete shared edges inside the step limit, finds a shortest path by cell count and saves a round trip as editable keys. The search considers complete, visible fixed tiles in an upright generated group. It excludes gaps and oversized height differences. Free-form geometry, moving obstacles and arbitrary imported meshes are outside this route solver. Rebuild the patrol after changing a route.

## Give an object behavior

**Interaction** connects one trigger to one action. Choose **Press E** for an explicit interaction or **Approach** for a radius crossing, then apply the link. A guide can show a message, open or toggle a fixed gate or complete a selected objective. An enemy defaults to returning the player to spawn. Toggle also changes collision. The editor rejects missing, self-referential and scripted targets. Group the source and target before duplicating a linked pair. A standalone run records interaction inputs alongside movement for local replay. The driving adapter retains its existing gameplay rules.

## Save and recover

Use **Save locally** for a named map snapshot and **Recover autosave** for the most recent draft. These are scoped to the browser, origin and map name. A new preview port creates a new origin. Export the JSON for a durable copy before clearing storage or moving to another machine. The pause menu's **Save run** is separate. Playback requires an exact matching authored map and supports up to 360,000 steps.

## Verification

From the workspace root, build the pinned web runtime and export a fresh Harbor Bells template as described in the [SDK guide](../../../docs/scene-sdk.md). Substitute its actual directory below.

```powershell
cargo test --locked -p mw-scene
cargo test --locked -p mw-scene --features serde_json/arbitrary_precision
node crates/scene/tests/web-smoke.mjs PATH_TO_HARBOR_PACKAGE
node crates/scene/tests/studio-smoke.mjs PATH_TO_HARBOR_PACKAGE
$env:MW_WEBGL = '1'
node crates/scene/tests/web-smoke.mjs PATH_TO_HARBOR_PACKAGE
node crates/scene/tests/studio-smoke.mjs PATH_TO_HARBOR_PACKAGE
```

The additional Rust test run covers decimal coordinates in desktop applications that enable arbitrary-precision JSON. The browser keeps its smaller WASM decoder.

For the library-to-player test, select a current CLI build and its matching runtime. Node is required. Set `MW_SCENE_TEST_PLAY=1` when the pinned Playwright dependencies and local Chrome are available. This extra check runs both WebGPU and WebGL. Leave the variable unset to exercise only the native export and local host checks.

```powershell
$env:MW_SCENE_TEST_CLI = (Get-Command mw -CommandType Application).Source
$env:MW_SCENE_TEST_RUNTIME = (Resolve-Path -LiteralPath target/mw-scene-web).Path
$env:MW_SCENE_TEST_PLAY = '1'
cargo test --locked --offline -p mw-library --test scene_cli -- --ignored --nocapture
```

The test creates a short-lived library under `target`, generates a textured animated GLB and records two synthetic receipts with different permissions. It verifies private reference export, refusal of the unreviewed package, one-step undo and redo, scoped release of the approved receipt and exact catalog bytes. It also packages a split glTF with a separate geometry buffer and PNG texture in different subfolders. The local host rejects a same-length edit to a copied companion.

The optional browser run places two instances, exports their receipt pins and plays each at its own animation offset. Both renderers fetch the self-contained GLB once. The split case reads its small glTF descriptor twice, once for validation and once for the model loader. Each companion is fetched once. A second instance reuses the loaded source.

For a repeatable alignment comparison, run `node crates/scene/tests/arrange-bench.mjs per-object PATH_TO_RUNTIME` and repeat with `batch`. Use trusted local bundles. The first path reproduces the former object-by-object sequence. The second calls the shared Rust command. Both check five alignments of 48 selected objects in a 128-object scene and verify the exact undo preimage. In the local pre-update and candidate runtime comparison, ten Hyperfine runs per command after two warmups had median process times of 80.89 ms and 59.33 ms, including Node startup. The measurements are specific to this workstation.

Both tests use a temporary headless browser profile and block external requests. The studio test constructs its own small rigged GLB with a checkerboard texture and a transform clip. It checks local source rejection, texture loading, animation sampling, material isolation, recovery, handles, group alignment, terrain, navigation, replayed interaction and stacked placement. These checks cover one desktop. Other browsers, physical touch and gamepad hardware, device loss and production rendering parity need separate qualification.
