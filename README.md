# Mod Workshop

**Create · Edit · Play · Publish**

Universal native Rust mod development studio, with game-specific workspaces for Bethesda games, The Sims 4 and original game development. One shared core instead of separate editors and duplicated asset pipelines.

| | Focus |
| --- | --- |
| **Bethesda Workshop** | Creation Kit / xEdit parity, plugin authoring, assets, live game testing |
| **Sims 4 Workshop** | DBPF, CAS/CC, tuning, meshes, script and patch-day authoring |
| **Minecraft Workshop** | Java and Bedrock mods, addons, models, world and server authoring (target) |
| **Hytale Workshop** | Official creator workflows, models, prefabs and server plugins (target) |
| **Asset Discovery** | Unified free/paid asset marketplace, agent acquisition and source browser (target); offline source directory is implemented |
| **App Studio** | Shared design assets, application authoring and supported modification (target) |
| **Asset Library** | Immutable full-quality masters, provenance, non-destructive target variants |
| **Game Studio** | Original game authoring using the shared scene/editor/runtime stack |

**Early development.** The first native Rust foundation is a content-addressed asset vault and CLI; the rest of the full studio is an implementation target, not a working release.

[Documentation](docs/wiki/Home.md) · [Live GitHub Wiki](https://github.com/Herbertofury/Mod-Workshop/wiki) · [Migration](docs/wiki/Migration.md) · [Asset Library](docs/wiki/Asset-Library.md) · [Full specification](spec/MASTER-SPEC.md)

```sh
cargo test --workspace
cargo run -p mw -- profiles
```

The historical reference implementations under `migration/oracles` are regression oracles only. They are not two parallel products, and they are not dependencies of the Rust application. The original repositories remain intact until equivalent behavior is proven. The finished game-native mods and original game exports must work without Mod Workshop installed.


## Browser technology

The [Noxviola integration](docs/wiki/Noxviola-Browser.md) is the sole browser path. The CLI's opt-in native host candidate pins shared source at `1839a90d42a20731469970e4b3de0bb4792db7b9`; use `cargo run -p mw -- browser status` to inspect it. Docked rendering and native compatibility remain open.

## Asset Discovery

[Discovery documentation](docs/wiki/Asset-Discovery.md) · [Public source registry](spec/asset-source-registry.json) · [Offline design prototype](docs/asset-discovery.html)

Run `cargo run -p mw -- catalog status` and `cargo run -p mw -- catalog sources --query "Poly Haven"`. The source directory contains research records, not live offers or qualified marketplace integrations. All actual acquisition will reuse Noxviola and the shared Athena provider/transfer lane.

## Project Compass & Tool Lab

[Start here: Project Compass](docs/wiki/Project-Compass.md) · [Tool Lab](docs/wiki/Tool-Lab.md) · [Release Doctor](docs/wiki/Release-Doctor.md) · [Source registry](spec/tool-registry.json) · [Offline interactive Tool Lab](docs/tool-lab.html)

543 research source records, 138 source-confirmed, 405 open verification; 79 P0 references (254 historical Vault observations, 181 added rows, 73 attached to existing records). Source observations are not verified installations or benchmark victories. One registry, one IIS, one evidence ledger. Query the Rust CLI with `cargo run -p mw -- tools status`, `cargo run -p mw -- tools list --priority P0`, `cargo run -p mw -- tools show TOOL-143` or `cargo run -p mw -- tools compare TOOL-143 TOOL-144`.

## Block-game development

[Block-game research](spec/BLOCK-GAME-RESEARCH.md) · [Minecraft & Hytale](docs/wiki/Block-Game-Studio.md) · [Enderloom provider crosswalk](spec/enderloom-provider-crosswalk.json). The 12 stable native profile identities include Minecraft Java, Bedrock and Hytale. Query all matching source records with `mw catalog sources --game minecraft-java`, `mw catalog sources --game hytale`, and `--kind "Models & animation"`. These are directory facets, not connected marketplaces or working game runtimes.

## Minecraft Mod Vault consolidation

[Consolidation status and ownership](spec/MMV-CONSOLIDATION.md) · [Migration Wiki](docs/wiki/Minecraft-Vault-Consolidation.md) · [Retirement inventory](spec/mmv-retirement-inventory.json) · [Complete r008 IIS](https://drive.google.com/file/d/1RpORog81kSIJ4IPv5pUhMhy9hLg-Pv32/view). No duplicate legacy application or vendor tree. Native artifact fingerprint/inspection, historical catalog/versions/repairs and first finite TestGrid runner are part of the existing Rust workspace. **Do not delete the old repository yet:** real workflow parity, independent mod projects and all source refs remain open.

```sh
mw asset fingerprint mod.jar
mw asset inspect mod.jar
mw catalog items --query shader
mw catalog versions --query 26.3
mw catalog repairs --query mixin
mw testgrid validate manifest.json
```

Active [Minecraft project collection](projects/minecraft/README.md) includes SLR Shared Mana with exact original source. `mw catalog packs --query Excalibur` searches 110 historical resource-pack observations; current compatibility is not qualified.

## Universal web game creation

[Web Game Studio roadmap and research](docs/wiki/Game-Development.md) · R-0133–R-0144 in [master specification](spec/MASTER-SPEC.md). Owner-selected immediate PixiJS 3D pilot in INTA Free Roam, seamless 2D/3D options, embedded fun map editing in every web game, lossless-first asset pipeline, and mandatory Rust Anything / Fast Anything / Shrink Anything performance loop. Native Rust host and one shared vault/Tool Lab remain canonical. All new runtime work is open; source observations are not implementation or benchmark results.
