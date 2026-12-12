# Minecraft & Hytale Workshop

Create and review original Java data packs and Bedrock behavior packs with the [local authoring guide](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/pack-authoring.md). Run `mw pack targets` for supported versions. `mw pack review PACK --project PROJECT --strict` compares a generated pack against the saved source without extraction or installation. File checks have passed on Windows. In-game behavior remains unqualified.

## Planned workspace coverage

| Workspace | Direct workflow |
|---|---|
| Minecraft Java | Fabric/NeoForge/Forge/Quilt, Paper and supported server/plugin platforms, version-pinned build, testing and packaging |
| Minecraft Bedrock | Resource/behavior packs, addons, worlds, explicit API/marketplace entitlements |
| Hytale | Official editor and supported asset/schema/server APIs, Blockbench bridge and authorized native testing |
| Asset Library | Immutable block models, rigs, animations, textures, maps, prefabs and game-specific derivatives |
| Docked tools | Blockbench, Blender, official editors and existing Enderloom tools; native docking/focus/IME/lifecycle proof required |

[Current block-game research](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/BLOCK-GAME-RESEARCH.md) · [Enderloom source crosswalk](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/enderloom-provider-crosswalk.json) · [Complete r007 IIS](https://drive.google.com/file/d/11wkNbN4mgwqNQmrI_h34QZ1lVPPln-dt/view)

The current CLI supports named profiles, catalog filters and the pack workflow above. Run `mw profiles`, `mw catalog sources --game minecraft-java`, `mw catalog sources --game minecraft-bedrock`, `mw catalog sources --game hytale`. Check each source’s actual operation list before acquisition. See [Tool Lab](Tool-Lab) and [Asset Discovery](Asset-Discovery) for current counts. The historical 245 tools and 265 providers remain represented. Use the existing launcher, conversion engine, browser and shared catalog services. The complete Enderloom feature contracts remain authoritative at their existing owner. Reuse its established interfaces and improve upstream. Qualify exact supported versions and real client/server/world/restart proof before native promotion. Finished exports do not need Mod Workshop.
