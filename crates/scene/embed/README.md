# Embedded game preview

The native foreground host is part of `mw-scene`. Build a complete standalone web package first. The following commands use a new empty authored overlay so the source game starts with its original layout.

```powershell
mw scene new workshop.json --name "Free Roam Workshop"
mw scene web workshop.json game
mw scene serve game --check
mw scene serve game --inta "PATH_TO_APPROVED_FREE_ROAM_RUNTIME" --check
mw scene serve game --inta "PATH_TO_APPROVED_FREE_ROAM_RUNTIME" --port 45817
```

Open the printed loopback URL. Start exploring, choose **2D**, **Iso** or **3D**, and drive using the original controls. **Original** returns to the source renderer. **Build** pauses that game and opens the shared map editor. Place a box, move it, change its physics, save locally or export the overlay JSON. **Test drive** resumes the same game and adds the authored bodies in memory. **End test** removes only objects owned by the adapter. Use a fixed port to keep the browser origin stable for local saves. Export a JSON copy before changing browser profile, host or port.

The server runs in the foreground until interrupted. It binds only IPv4 loopback. Without a port it chooses an ephemeral one. `--check` verifies the package and probes the HTTP entry point before exiting. No directory listing, background service or upload endpoint is created. Reviewed runtime files, authored asset pins and explicit dependencies are read into memory before listening. The native preview accepts at most 8,192 files, 128 MiB per file, 384 MiB total and 8 MiB per project JSON file. An installation can pin its runtime manifest with `MW_WEB_SHA256` at build time. Use only trusted packages.

## Integration contract

The Rust SDK exposes `mw_scene::host::Snapshot::open(package, pin)`, optional `with_free_roam(runtime)` and `bind(port)`. Call `Preview::check` for a one-shot probe, or print `Preview::url` and call `Preview::run`. The driver is available only for a specific reviewed manifest digest. A different revision requires requalification of the module exports, timing, coordinates and ownership behavior.

The host leaves the on-disk game and the standalone runtime unchanged. It adds an in-memory entry page and imports the existing game singleton in the iframe's module graph. The parent projects the vehicle and surrounding meshes using the packaged PixiJS renderer. The original game owns simulation, input and Rapier bodies. The editor owns only a separate WASM scene document. An overlay never becomes a replacement for the original save or map.

The parent consumes a small driver interface. `pose()` reads position, rotation, timing and owned object counts. `projectionTextures()` reads the verified palette and leaf masks, and `snapshot()` captures nearby geometry and terrain. `await apply(document, layout, inputs, sample)` creates a local test layer. `apply(null)` removes it. `movement()` returns dynamic overlay poses and `layout()` supplies the current keyed frame. `canProject()` yields to native menus and modal screens. A new game integration should supply these methods and an explicit pause/resume protocol, then run the equivalent checks for its own qualified manifest.

The alternate view samples nearby meshes as the player moves. It uses host UVs and palette colors where available, original leaf cards and alpha masks, and a map image on sampled terrain heights. The original view uses the game's own [Three.js glTF loader](https://threejs.org/docs/pages/GLTFLoader.html), lighting material and Rapier world. The [animation tracks](https://threejs.org/docs/pages/KeyframeTrack.html) support local transform and morph channels. An imported skinned model with a texture and joint animation was tested in both renderers. Texture-derived color, local geometry, animation and the original object remain distinct from local changes.

The alternate view is still experimental. Ground detail, moving foliage, transient objects, weather, wheel motion and game-specific shader effects can differ. Characters, dialogue and objective rules belong to the standalone map. The local drive tests physical props, models and lights. It limits the overlay to 2,048 nodes and does not support dynamic parents. The original game remains available throughout.

## Local qualification

Use an authorized local runtime as input and keep the private snapshot in ignored test storage. No game asset is committed or shipped with the integration. These tests require the isolated Playwright installation described in [the scene SDK](../../../docs/scene-sdk.md).

```powershell
cargo build --locked -p mw
node crates/scene/tests/inta-copy.mjs "PATH_TO_APPROVED_FREE_ROAM_RUNTIME"
target/debug/mw.exe scene new target/mw-scene-tests/free.json --name "Free Roam Workshop"
target/debug/mw.exe scene web target/mw-scene-tests/free.json target/mw-scene-tests/free
node crates/scene/tests/embedded-smoke.mjs target/debug/mw.exe
$env:MW_EMBED_WEBGL = "1"
node crates/scene/tests/embedded-smoke.mjs target/debug/mw.exe
```

The copy helper uses only hash-pinned manifest entries and refuses to replace a changed test file. The browser test uses an isolated, temporary profile and same-origin requests only. It checks driving, view changes, editor pause, placement, transforms, drag, undo and redo, local save and reload, test-drive body creation and removal, a local rigged model with an animated path, and native map access. Reports under `target/mw-scene-tests/output` contain local screenshots and browser animation-frame intervals. They are local test evidence and must stay out of distribution.
