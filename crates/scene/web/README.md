# Editing an exported map

Open a map exported by the [scene CLI](../../../docs/scene-sdk.md) through the local preview host. Choose **Edit map** in the game. **Play** starts a new run from the current document. In the [private driving adapter](../embed/README.md), the equivalent controls are **Build** and **Test drive**.

## Place and arrange

Choose a primitive, a packaged asset or a local file. Drag a palette item onto the playfield to choose its position. **Place on top of nearby surfaces** uses the upper face of the bounding box of each placed terrain, box and asset. This is a placement aid. Collision follows the chosen physics shape, independent of detailed art.

| Operation | Controls |
| --- | --- |
| Move, rotate or scale | Select the object and press W, E or R while editing. Drag a colored handle. Red is X, green is Y and blue is Z. |
| Precision | Enter metres and degrees in the inspector. Choose **Local** for translation along the object's axes. With Rotate, hold Alt while dragging for unsnapped angles. |
| Camera | Use the wheel or **Fit**, focus the current object, middle-drag to pan or right-drag to orbit in 3D. |
| Several objects | Shift-click objects to group, align or distribute. The last selection supplies the alignment reference. |
| Reuse | Ctrl+C copies the current subtree. Ctrl+V pastes a prefab with fresh IDs. Ctrl+D duplicates. Cmd also works on macOS. |
| Hierarchy | Use **Advanced** to parent a node, change body type and velocity or lock and hide a branch. Unlock parents before editing children. |
| History | Ctrl+Z undoes the last committed command. Ctrl+Y or Ctrl+Shift+Z redoes. A drag, grouped operation or terrain stroke commits once. |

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
node crates/scene/tests/web-smoke.mjs PATH_TO_HARBOR_PACKAGE
node crates/scene/tests/studio-smoke.mjs PATH_TO_HARBOR_PACKAGE
$env:MW_WEBGL = '1'
node crates/scene/tests/web-smoke.mjs PATH_TO_HARBOR_PACKAGE
node crates/scene/tests/studio-smoke.mjs PATH_TO_HARBOR_PACKAGE
```

Both tests use a temporary headless browser profile and block external requests. The studio test constructs its own small rigged GLB with a checkerboard texture and a transform clip. It checks local source rejection, texture loading, animation sampling, material isolation, recovery, handles, group alignment, terrain, navigation, replayed interaction and stacked placement. These checks cover one desktop. Other browsers, physical touch and gamepad hardware, device loss and production rendering parity need separate qualification.
