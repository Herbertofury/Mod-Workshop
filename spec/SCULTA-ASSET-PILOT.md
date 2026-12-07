# Sculta: repeatable hard-surface prop candidate
December 7, 2026 · Tool Lab **TOOL-543** · Asset Factory **R-0137**

The [shared lead](https://x.com/hsianghui/status/2130041103701447150) points to
[Sculta](https://github.com/wrong-nebula/sculta), a procedural Rust modeling
tool, not a game runtime. We built the [v0.4.6 source](https://github.com/wrong-nebula/sculta/tree/48d3a9879a6b3662c47b7647edee0e91d1ef3d6c)
from its lockfile offline on Linux. This tagged snapshot still calls the CLI
`forma`; don't mix flags, project names or assets from current main. No
installer, MCP server, WASM package, GPL code or third-party assets were added to
Workshop.

## What actually worked

- An original 310 × 170 × 12 mm mounting plate with two 32 mm through-holes.
  Strict mode reported a watertight mesh, zero non-manifold edges and two
  bores. The unwrapped export also retained those properties on GLB reimport.
- The first GLB imported but **had no UVs**. Adding the documented explicit
  [unwrap operation](https://github.com/wrong-nebula/sculta/blob/48d3a9879a6b3662c47b7647edee0e91d1ef3d6c/docs/reference/language-and-formats.md)
  fixed it without altering measured dimensions or triangle count.
- Blender 4.3.2 independently opened the final GLB with correct metre scale,
  284 triangles, a single UV layer and the named material. Two separate exports
  were byte-identical (SHA-256
  `372098e00eb551f417b2e4d65e5601408830d7ff1cbc1ef945a0c155477f49f7`).
  The [CPU preview](fixtures/sculta/mounting-plate-preview.png) was also produced.
  This is one fixture, not a speed comparison with Blender or proof of
  production mesh quality.
- The Workshop CLI imported the editable recipe as the original, attached the
  GLB to the standalone profile as a separate derivative, verified both hashes
  and restored the recipe byte-for-byte from a disposable vault.

## Where it fits

| Lane | Use |
| --- | --- |
| Mod Workshop Asset Library / Web Game Studio | Candidate external build-time generator for hard-surface props. Preserve the editable pipe script and record the exact tool revision, recipe, rights and hashes. GLB is a preview/interchange derivative, not the preservation master. |
| Bethesda Workshop | Preview and iterate original static props before a separate game-specific export and runtime test. No NIF, Havok collision, material conversion, archive packing, Creation Kit, or game runtime behavior was tested. |
| Sims 4 and GameSync/Next | Candidate for rigid props and set dressing; it does not replace character weighting, rigging, swatches, presets, animation or game packaging. |
| Athena Game Dev / INTA | Read the same evidence. A procedural prop can test rendering and asset pipeline behavior, not stand in for verified real-brand hardware geometry or an existing game's runtime. |

Keep it an optional developer CLI comparator pending license and target
acceptance. Upstream's [GPL-3.0-or-later declaration](https://github.com/wrong-nebula/sculta/blob/48d3a9879a6b3662c47b7647edee0e91d1ef3d6c/Cargo.toml)
is pinned; no license decision for bundling/linking or derivative dependencies is
implied. Imported geometry still needs its own rights. Before enabling a
production recipe, test multiple props in the actual runtime, including origin,
axes, UVs, normal/tangent quality, bounds, collision, measured import cost, and
rollback. The current workshop and game toolchains stay unchanged.

## Reproduce the safe fixture

Use a reviewed source build of the tag (`cargo build --locked --offline -p
forma-cli --release` after provisioning the pinned dependencies). From a
disposable output directory, run the original
[fixture](fixtures/sculta/mounting-plate.forma) through the CLI:

```sh
forma eval --strict --out plate.glb --render plate.png mounting-plate.forma
forma inspect plate.glb
blender --factory-startup --background --disable-autoexec --python-exit-code 22 --python verify_blender.py -- plate.glb
```

The [independent verifier](fixtures/sculta/verify_blender.py) asserts what was
checked. It does not load a game, execute .blend content, or generate a native
mod package.
