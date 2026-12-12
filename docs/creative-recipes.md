# Creative recipes

Use `mw app recipes MASTER_ID` to see available conversions for an original. The `installed` flag shows a native recipe or a configured tool. Workshop checks the registered executable's SHA-256 when running a vendor recipe. Use `mw app probe hullyeah` to check the local collision tool. See [workstation setup](getting-started.md#connect-an-existing-creative-workstation).

These examples use an explicit library and PowerShell. Replace the paths with files you have permission to modify. Omit `--link` if Workshop should keep a managed copy of the original.

```powershell
$root = "D:\Cache\Workshop"
$model = mw library --root $root import "D:\Art\arch.obj" --link | ConvertFrom-Json
mw app --root $root recipes $model.id
$mesh = mw app --root $root convert $model.id glb-static | ConvertFrom-Json
$hulls = mw app --root $root convert $model.id glb-collision | ConvertFrom-Json
$scene = mw app --root $root convert $model.id godot-collision | ConvertFrom-Json
Join-Path $root $scene.path
```

## Models and collision

| Target | Output | What to check |
| --- | --- | --- |
| `glb-static` | Workshop writes an unindexed triangle mesh with position, normal and RGB attributes from the verified local reader. | Inspect axes, scale, normals and shading. Materials, texture coordinates, texture files, animations, skinning and hierarchy are omitted. |
| `glb-collision` | Hullyeah produces a welded visual mesh with one to eight `UCX_mesh_*` convex proxies in one GLB. | Review gaps and concave surfaces. Some importers show proxy meshes as visible geometry. Check the target engine's importer and collision settings. |
| `godot-collision` | Workshop uses those hulls to build a script-free Godot 4 `StaticBody3D` scene with `CollisionShape3D` children. | Instance the scene alongside the visible model with matching transforms. Check shape alignment in the game. The scene only contains collision shapes. |

OBJ, FBX, STL, PLY and eligible VRM masters support all three targets. Static GLB and glTF masters can use the collision recipes in addition to their existing Blender and TextureCraft workflows. Use `mw app batch glb-static ID1 ID2` to convert multiple originals. Errors appear alongside successful entries and produce a nonzero exit status. The single-source targets also work through the existing SDK `Workstation::convert` and the broker's scoped `convert` method.

* OBJ and FBX polygons use fan triangulation. FBX stores points in local mesh coordinates. Object transforms and skinning are ignored, so separate parts can overlap or need realignment. OBJ material libraries and texture paths are ignored. Missing color data can produce a neutral preview color.
* VRM uses the reader's transformed rest frame. The avatar extension, permissions metadata, expressions and rig stay with the original. Conversion checks [VRM 1.0 modification metadata](https://github.com/vrm-c/vrm-specification/blob/master/specification/VRMC_vrm-1.0/schema/VRMC_vrm.meta.schema.json) and stops when permission is absent or prohibited. The [VRM 0.x metadata](https://github.com/vrm-c/vrm-specification/blob/master/specification/0.0/schema/vrm.meta.schema.json) check rejects both no-derivatives identifiers and requires separate recorded modification permission for ambiguous terms. Keep the original attribution and license evidence with the project.
* Each new recipe uses verified local data. Hullyeah receives only a reconstructed GLB in a temporary directory. The fixed recipe welds at 0.0001, combines parts and requests at most eight hulls of 32 vertices each at 0.08 concavity. The output must have finite, three-dimensional collision shapes. Flat or tiny geometry may fail. The limits are 900,000 input triangles for static GLB and 100,000 for collision, within the reader's model and dependency limits.
* Workshop rejects restricted, modification-denied and derivative inputs. Each result carries the original ID and SHA-256, recipe, tool version or executable digest and known quality changes. Repeating the exact recipe verifies a matching library result before returning it. A changed file or executable fails verification. Retain the original for future revisions.

## Sprite atlases

Pack up to 512 distinct, standalone PNG originals. The default maximum width is 2048 and padding is two pixels per edge. Use `--dry-run` to compute the size and hashes without writing the pair.

```powershell
$one = mw library --root $root import "D:\Art\step-01.png" --link | ConvertFrom-Json
$two = mw library --root $root import "D:\Art\step-02.png" --link | ConvertFrom-Json
mw app --root $root atlas --width 1024 --padding 2 --dry-run $one.id $two.id
$atlas = mw app --root $root atlas --width 1024 --padding 2 $one.id $two.id | ConvertFrom-Json
mw app --root $root verify-atlas $atlas.key
(Get-Content -Raw $atlas.manifest | ConvertFrom-Json).frames
```

The output folder is `Atlases/<key>/` inside the library. It holds `atlas.png` and `atlas.json`. Keep both files together. Each frame refers to its individual master in the library. The folder uses a separate multi-input receipt and creates no additional original or single-master record. Check each master's rights before sharing these files.

* `frames` preserves selection order. Each `frame` has integer `x`, `y`, `w` and `h` with origin at the image's top left. `uv` gives normalized left, top, right and bottom edges. Both exclude padding. `source.id` and `source.sha256` identify the corresponding master without disclosing filesystem paths. Filenames are based on stable IDs. There is no automatic rotation, trimming, resampling or animation timing.
* `meta.size` stores the actual packed dimensions. `meta.options` keeps the requested width and padding. `meta.sha256` covers the encoded PNG. The key is the SHA-256 of the exact JSON file. New manifests sort object keys across desktop and CLI builds. `verify-atlas` checks the original key and regenerates every field and PNG byte from the recorded order and settings. Earlier schema 1 manifests with a different object key order remain readable. Edits, missing masters or extra files cause verification to fail. A rebuild leaves existing content intact. Keep any hand edits in a separate working copy.
* Workshop expands decoded samples into straight-alpha RGBA8. Edge pixels repeat through the padding, including the corners. Transparent RGB samples survive. Color profiles, ancillary metadata and higher bit depths are outside this recipe. Animated PNGs and 16-bit PNGs require explicit frame or precision choices first.
* Width is 1–8192, padding 0–32. Each selected PNG may be up to 32 MiB, with 256 MiB total. The cropped atlas is limited to 8192 per side and 16,777,216 pixels. Try a different width or split the selection if it exceeds these bounds.

## Verification

Run `cargo test --locked -p mw --test creative_recipes` and `cargo test --locked -p mw-sdk --test geometry_recipes --test atlas_recipes` with scratch directories inside the workspace. The CLI tests exercise source hashes, layout order, every original and padded pixel, refusal of changed data, recipe listings and partial batch failure. They can target an installed binary by setting `MW_TEST_RECIPE_CLI` to its absolute path. The SDK tests also verify simultaneous publication by four workers and restricted-input rejection. With a configured FFmpeg, `cargo test --locked -p mw-sdk --test atlas_recipes -- --ignored` checks rejection of a real two-frame animated PNG.

The optional installed-tool checks use `cargo test --locked -p mw-sdk --test geometry_recipes -- --ignored --nocapture` with `MW_BOX_FIXTURES` set to a directory containing generated Blender cube exports named `box.obj`, `box.fbx`, `box.stl` and `box.ply`. On Windows each produced a 1,920-byte, 12-triangle static GLB. Hullyeah 0.4.0 produced a 2,692-byte UCX GLB and a 334-byte Godot scene for each format and a generated GLB input. A second check with a generated 512-triangle arch produced four hulls in a 20,324-byte GLB and a 1,414-byte scene. Godot 4.8 loaded both single-hull and multi-hull scenes headlessly and exited successfully. A synthetic VRM extension exercised rest-frame translation and deny cases. Full avatar fidelity and engine-specific collision behavior still need project-specific checks.

The [workstation suite](qualification.md#reproduce) also passed all 19 selections with a generated 48-triangle crate, JPEG and Ogg. The three Blender detail levels contained 48, 24 and 12 triangles. No change to the original files was observed.

On one Windows workstation, Hyperfine 2.0.0 measured the development CLI through startup, verified reads, packing, PNG encoding and dry-run output. The identical input comprised 48 generated 192 × 192 sprites at width 2048 and padding 2. With two warmups and ten runs per version, median wall time was 625.31 ms for per-pixel copying and 598.58 ms for row copying. Means were 627.21 and 601.67 ms. The resulting 1960 × 980 PNG and manifest were byte-identical in both runs. This measures one local workload. Raw timing JSON is local under `target/creative-qa/atlas.json`. To recreate the corpus, set `MW_ATLAS_STAGE` to a fresh absolute path inside `target`, then run `cargo test --locked -p mw --test creative_recipes -- --ignored generate_atlas_measurement_set`. The `ids.txt` file gives the ordered arguments for `mw app --root LIBRARY atlas --width 2048 --padding 2 --dry-run`.
