# Project Compass

**The independent asset library comes first.** Use the [implementation plan](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/EXECUTION-PLAN.json) to look up release, phase, dependencies, source paths, current evidence and verification by requirement. The [master](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/MASTER-SPEC.md) supplies the binding behavior. The [index](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/EXECUTION-INDEX.json) resolves the exact 417 checks under 167 stable requirements.

| Task | Go to |
|---|---|
| Verify what runs today | [Development Status](Development-Status) and [qualification evidence](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/qualification.md) |
| Find, inspect and preserve assets | [Asset Discovery](Asset-Discovery) and [Asset Library](Asset-Library) |
| Evaluate a tool or editor | [Tool Lab](Tool-Lab) and [Release Doctor](Release-Doctor) |
| Review app, game and live authoring | [Studio and Runtime](Studio-and-Runtime), [Game Development](Game-Development) and [Minecraft and Hytale](Block-Game-Studio) |
| Understand browser and migration ownership | [Noxviola](Noxviola-Browser), [Migration](Migration) and [Vault consolidation](Minecraft-Vault-Consolidation) |
| Recover an older decision | [Source history and branch dispositions](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/PROJECT-COMPASS.md) and [decision log](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/DECISIONS.md) |

Release 2 adds advanced processing. Release 3 completes all remaining historical and new studio requirements. [INTA vehicle authoring](https://github.com/Herbertofury/INTA/issues/132) maps to R-0162 and [pinball authoring](https://github.com/Herbertofury/INTA/issues/133) maps to R-0163. Preserve the running Free Roam fallback until the PixiJS comparison is qualified.

The previous [r006 CI](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46552299010) and [Wiki synchronization](https://github.com/Herbertofury/Mod-Workshop/actions/runs/46552298990) are historical evidence. Confirm each release against its actual build and published content. Use `cargo test -p mw --test spec_coverage` for local scope and directory checks.
