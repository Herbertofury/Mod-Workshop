# Mod Workshop

**Create · Edit · Play · Publish**

Universal native Rust mod development studio, with game-specific workspaces for Bethesda games, The Sims 4 and original game development. One shared core instead of separate editors and duplicated asset pipelines.

| | Focus |
| --- | --- |
| **Bethesda Workshop** | Creation Kit / xEdit parity, plugin authoring, assets, live game testing |
| **Sims 4 Workshop** | DBPF, CAS/CC, tuning, meshes, script and patch-day authoring |
| **Minecraft Workshop** | Java and Bedrock mods, addons, models, world and server authoring (target) |
| **Hytale Workshop** | Official creator workflows, models, prefabs and server plugins (target) |
| **Asset Discovery** | Live public adapters, free-only search, scoped downloads, offline research directory |
| **App Studio** | Shared design assets, application authoring and supported modification (target) |
| **Asset Library** | Immutable full-quality masters, provenance, non-destructive target variants |
| **Game Studio** | Original game authoring using the shared scene/editor/runtime stack |

**Windows development preview** · Browse online and local files in one native GPUI application. Keep full-quality originals, create working copies for external editors and build project manifests from only the assets you chose. Broader game support remains in development.

## Run the preview

From a Windows checkout with Rustup, MSVC build tools and PowerShell 7, run these commands in the project root.

```powershell
./scripts/install-local.ps1 -DesktopShortcut -StartMenu
$mw = Join-Path $env:LOCALAPPDATA 'Programs/Mod Workshop/mw.exe'
& $mw library use (Join-Path $HOME 'Documents/Workshop Assets')
& $mw library search forest --online --free --commercial --limit 4
```

Open **Mod Workshop** from Start. **Discover** searches the configured library and public catalogs. Pick a result to inspect available files and rights, then download a single variant. **Library** searches local records without contacting a remote source. Choose a sort field and direction above the results. **Accounts** opens official site links, saved listings, private intake and read-only public sync for GitHub and Hugging Face. **Tools** connects an existing creative workstation. **Map** edits and playtests a scene.

The installer checks hashes and updates its own files. Re-run it to deploy a reviewed checkout. Use `-InstallDirectory` to choose another location and `-CliLinkDirectory` for an existing directory on PATH with symlink support. A custom library remains independent of the installation. The optional native host and standalone web export require separate local builds.

[Usage and installation](docs/getting-started.md) · [Release checks](docs/qualification.md) · [Local SDK](docs/library-sdk.md) · [Provider scope](docs/source-integrations.md) · [Accounts and saves](docs/account-sources.md) · [Scene SDK](docs/scene-sdk.md) · [Execution plan](spec/EXECUTION-PLAN.json)

[Documentation](docs/wiki/Home.md) · [Live GitHub Wiki](https://github.com/Herbertofury/Mod-Workshop/wiki) · [Migration](docs/wiki/Migration.md) · [Asset Library](docs/wiki/Asset-Library.md) · [Full specification](spec/MASTER-SPEC.md)

```sh
cargo test --workspace
cargo run -p mw -- profiles
```

The reference implementations under `migration/oracles` support regression testing. Keep the original repositories intact until equivalent behavior is proven. Finished game-native mods and original games must work independently of the editor.


## Browser technology

The [Noxviola integration](docs/wiki/Noxviola-Browser.md) is the sole browser path. The CLI's opt-in native host candidate pins shared source at `1839a90d42a20731469970e4b3de0bb4792db7b9`; use `cargo run -p mw -- browser status` to inspect it. Docked rendering and native compatibility remain open.

## Asset Discovery

[Discovery documentation](docs/wiki/Asset-Discovery.md) · [Public source registry](spec/asset-source-registry.json) · [Offline design prototype](docs/asset-discovery.html)

Run `cargo run -p mw -- catalog status` and `cargo run -p mw -- catalog sources --query "Poly Haven"`. The source directory contains research records. Use `mw library sources` for the current set of live public adapters. Programmatic acquisition requires a named file, provider evidence and specific permission. Broad marketplace and account integration remains open.

## Project Compass & Tool Lab

[Start here: Project Compass](docs/wiki/Project-Compass.md) · [Tool Lab](docs/wiki/Tool-Lab.md) · [Release Doctor](docs/wiki/Release-Doctor.md) · [Source registry](spec/tool-registry.json) · [Offline interactive Tool Lab](docs/tool-lab.html)

The tool registry preserves research, including historical Vault observations. See the [native comparison](docs/native-comparison.md) for scoped measurements. Query the Rust CLI with `cargo run -p mw -- tools status`, `cargo run -p mw -- tools list --priority P0`, `cargo run -p mw -- tools show TOOL-143` or `cargo run -p mw -- tools compare TOOL-143 TOOL-144`.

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

[Web Game Studio roadmap and research](docs/wiki/Game-Development.md) · R-0133–R-0144 in [master specification](spec/MASTER-SPEC.md). Owner-selected immediate PixiJS 3D pilot in INTA Free Roam, seamless 2D/3D options, embedded fun map editing in every web game, lossless-first asset pipeline, and mandatory Rust Anything / Fast Anything / Shrink Anything performance loop. Native Rust host and one shared vault/Tool Lab remain canonical. The portable scene pilot uses a Rust simulation, WebAssembly and a standalone PixiJS runtime. Direct integration into the live INTA game remains open.
