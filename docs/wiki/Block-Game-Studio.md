# Minecraft & Hytale Workshop

One universal studio; game-specific toolchains and native exports.

| Workspace | Direct workflow |
|---|---|
| Minecraft Java | Fabric/NeoForge/Forge/Quilt, Paper and supported server/plugin platforms, version-pinned build, testing and packaging |
| Minecraft Bedrock | Resource/behavior packs, addons, worlds, explicit API/marketplace entitlements |
| Hytale | Official editor and supported asset/schema/server APIs, Blockbench bridge and authorized native testing |
| Asset Library | Immutable block models, rigs, animations, textures, maps, prefabs and game-specific derivatives |
| Docked tools | Blockbench, Blender, official editors and existing Enderloom tools; native docking/focus/IME/lifecycle proof required |

[Current block-game research](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/BLOCK-GAME-RESEARCH.md) · [Enderloom source crosswalk](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/enderloom-provider-crosswalk.json) · [Complete r007 IIS](https://drive.google.com/file/d/11wkNbN4mgwqNQmrI_h34QZ1lVPPln-dt/view)

Native identity and source filtering are first foundations. Run `mw profiles`, `mw catalog sources --game minecraft-java`, `mw catalog sources --game minecraft-bedrock`, `mw catalog sources --game hytale`. Source records are not live adapters. Current scope includes all prior profiles and 245 tool/265 provider records. No duplicated launcher, conversion engine, browser or shared scraper. The complete Enderloom feature contracts remain authoritative at their existing owner. Reuse its established interfaces and improve upstream. Qualify exact supported versions and real client/server/world/restart proof before native promotion. Finished exports do not need Mod Workshop.
