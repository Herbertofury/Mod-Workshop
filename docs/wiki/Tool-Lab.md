# Tool Lab

**183 source records · 81 source-confirmed · 102 unresolved · 26 P0.** 41 new and six refreshed observations, November 30, 2026. Source records may overlap by product; no competitor binaries or games were tested.

[Machine-readable source registry](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/tool-registry.json) · [Competitive research and proof plans](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/COMPETITIVE-RESEARCH.md) · [Offline interactive Tool Lab](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/tool-lab.html)

```sh
cargo run -p mw -- tools status
cargo run -p mw -- tools list --priority P0
cargo run -p mw -- tools list --query Papyrus
cargo run -p mw -- tools show TOOL-143
cargo run -p mw -- tools compare TOOL-143 TOOL-144
```

The Rust CLI reads the canonical source directory and returns full JSON, not native tool execution. Exact source pins, license review, matched fixture comparison, full correctness, runtime evidence and equivalent-work performance remain promotion gates. Prioritize the owner's [SkyrimModToolkit](https://www.nexusmods.com/skyrimspecialedition/mods/189554) reference (TOOL-143), [Fallout 4 Forge](https://github.com/SenjuWoo/Fallout4-Forge) (TOOL-144), runtime inspectors, package viewers, and current Sims/Starfield authoring tools. Do not create duplicate engines, catalogs or parallel acceptance backlogs.
