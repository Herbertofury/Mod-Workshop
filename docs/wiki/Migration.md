# Migration — no duplicated production engines

| Source | Frozen identity | Migration approach |
| --- | --- | --- |
| [Skyrim Mod Workbench](https://github.com/Herbertofury/Skyrim-Mod-Workbench/tree/4f66f69afcab358636dcbff668d0e1c748152468) | `4f66f69afcab358636dcbff668d0e1c748152468` | Preserve exact read-only audit, dependency, plugin-header, MO2, tool-identity and evidence behavior; differential Rust ports. |
| [Sims4Foundry staging](https://github.com/Herbertofury/Sims4Foundry/tree/4fc379d6466fe78a0d0b09c67eaea337aa1cd9fc) | `4fc379d6466fe78a0d0b09c67eaea337aa1cd9fc` | Main contains recovery files, not the complete authoring product. |
| Sims4Foundry recovered Alpha11 | `aa011d208d65dca1ad38bd83302fa05364e51800` | Verified full 248-file bundle; source/test oracles and native core reuse. |

Old repositories remain intact until complete migration and parity are proved. Historical reference code is never a default production dependency or alternative active application. Keep evidence, fixtures, provenance and every valuable workflow while replacing underlying implementations with shared Rust services. Do not transfer private user assets, personal logs, temporary recovery workflows or generated bundles into public source.
