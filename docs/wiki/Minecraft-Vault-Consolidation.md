# Minecraft Mod Vault consolidation

**Not ready for deletion.** One native Rust studio, no duplicate Vault app, no archive landfill.

| Useful capability | Canonical home |
|---|---|
| OmniManager / fingerprinting | [Asset Library](Asset-Library), Enderloom/shared provider arbitration |
| Creator Vault | [Asset Discovery](Asset-Discovery), public creator observations + private opt-in import |
| Compatibility Brain / Mod Doctor | [Tool Lab](Tool-Lab), Release Doctor, version and repair knowledge |
| OmniBridge / WorldForge | [Minecraft & Hytale](Block-Game-Studio), shared conversion and World Studio |
| Porting Lab / Dev Kit | Enderloom Dev Kit; reuse existing compiler and runtime contract |
| TestGrid | Shared TestGrid v1 intake and finite-run proof, full live adapters pending |
| Independent mods / branches | Exact project ownership, source/rights/real verification |

[Exact consolidation reference](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/MMV-CONSOLIDATION.md) · [Retirement inventory](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/mmv-retirement-inventory.json) · [Complete r008 IIS](https://drive.google.com/file/d/1RpORog81kSIJ4IPv5pUhMhy9hLg-Pv32/view).

The legacy Linux release self-test passed three checks and captured exact evidence. The [original v1 fixtures](https://github.com/Herbertofury/Mod-Workshop/tree/main/crates/workshop-core/tests/fixtures/testgrid) now cover live readiness on the approved finite runner. The Windows self-test passed with captured evidence. The current Linux test still needs a Linux run. Outstanding work includes actual game/runtime, complete legacy UI, live protocols, all 191 branches and 23 open PRs, releases/issues/consumer links and local-data migration. Source snapshots are evidence, not current pin qualifications. The owner's private catalog stays outside public GitHub.

**Additional integration:** [SLR Shared Mana](https://github.com/Herbertofury/Mod-Workshop/tree/main/projects/minecraft/slr-shared-mana-forge-1.20.1) has all 27 source files relocated (exact Git blobs verified). `mw catalog packs --query Excalibur` queries 110 imported resource-pack observations. Fresh SLR native build/runtime and other project migrations remain open.
