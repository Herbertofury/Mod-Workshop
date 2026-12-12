# Tool Lab

Look up a source, inspect the pinned revision and see what a fair comparison requires. The current directory contains **638 source records**. Of these, 249 have primary source evidence, 389 still need confirmation and 103 are P0 for investigation. Several references can describe one product. No matched competitor comparison is marked proven.

```sh
mw tools status
mw tools list --priority P0
mw tools list --query "Skwir"
mw tools show TOOL-543
mw tools compare TOOL-545 TOOL-547 TOOL-548
mw tools compare TOOL-557 TOOL-558 TOOL-559
```

| Task | Starting points |
|---|---|
| Compare native application foundations | TOOL-545 GPUI, TOOL-547 GPUI Kit, TOOL-548 GPUI Fast and TOOL-549 GPUI Fusion |
| Explore asset workflows | TOOL-557 Skwir, TOOL-558 Spacedrive, TOOL-559 Curio, TOOL-539 Free Game Dev Assets and TOOL-540 CC0 Asset Index |
| Evaluate game editing | TOOL-564 OxideEngine, TOOL-565 Renzora, TOOL-178 Bevy and the [web game cohort](Game-Development) |
| Inspect integration boundaries | TOOL-584 Rust MCP SDK, TOOL-586 FastSH and [Noxviola](Noxviola-Browser) |
| Reproduce earlier work | [Sculta GLB fixture](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/SCULTA-ASSET-PILOT.md), [Minecraft migration](Minecraft-Vault-Consolidation) and [block-game research](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/BLOCK-GAME-RESEARCH.md) |

The [Windows component comparison](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/native-comparison.md) reproduced one synthetic catalog workload with GPUI Pre, official GPUI and GPUI Fast. The Fast component constructed rows faster and updated list state more slowly in the median paired round. The current released Kit pairing remains in use. The comparison does not establish rendered frame times.

The current review pins 123 public source revisions. A default branch observation and a published release have separate identities. License hints require confirmation against actual files, dependencies and the intended distribution. The prior Minecraft import retained 254 historical observations, including 73 attached to matched records. The web cohort retained 116 additions and five refreshed records. The offline view now includes the procedural Sculta pilot.

Use `mw app --help` for installed application control. Use `mw tools` for research. Promotion requires the actual application, matched inputs, equivalent output checks, measured resource use and rollback.

[Canonical registry](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/tool-registry.json) · [Offline comparison page](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/tool-lab.html) · [Project Compass](Project-Compass)
